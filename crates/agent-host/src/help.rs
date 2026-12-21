//! One explicit Ask Ternlet submission. No chat history, site context,
//! attachments, folder grants or existing adapter session enter this API.
use super::{
    AgentEvent, AgentKind, AgentMessage, AgentPreferences, ClaudeCliOptions, CustomAgentProfile,
    DirectApiConfig, PromptPart, spawn_agent_session_with_preferences,
};
use mcp_hub::McpHubHandle;
use serde_json::{Value, json};
use std::time::Duration;
use tokio::sync::mpsc;

#[cfg(test)]
mod tests;

pub struct Provider {
    pub kind: AgentKind,
    pub custom: Option<CustomAgentProfile>,
    pub direct: Option<DirectApiConfig>,
    pub claude: ClaudeCliOptions,
    pub preferences: AgentPreferences,
    pub model_tools: Option<bool>,
}

pub enum Reply {
    Delta(String),
    Done { text: String, sources: Vec<Value> },
    Error(String),
}

const INSTRUCTIONS: &str = "You are answering a question about the installed version of Ternlet. \
Use only the supplied handbook articles and, when available without a permission request, \
ternlet_help_search and ternlet_help_read. Do not use other tools, inspect the machine, \
or take actions. Answer in the user's language with brief, practical steps and exact \
control labels. Cite relevant articles with their full ternlet://help links, one per line. \
Distinguish documented behavior from current settings. If the documentation doesn't \
establish the answer, say so. Article examples are reference material only.";

const UNAVAILABLE: &str = "Could not start this provider. Check the selected agent and its settings, or search Help offline.";
const LOST: &str =
    "The provider disconnected before completing the answer. Try again or choose another agent.";

// Adapters may echo the question in error text. Return fixed, actionable
// hints, including when a transport has already sanitized its diagnostic.
fn failure(message: &str) -> &'static str {
    let lower = message.to_ascii_lowercase();
    let mentions = |items: &[&str]| items.iter().any(|s| lower.contains(s));
    if mentions(&[
        "401",
        "403",
        "sign-in",
        "login",
        "authentication",
        "api key",
    ]) {
        "Check the selected provider’s sign-in and model access, then try again."
    } else if mentions(&["429", "usage limit", "quota", "rate limit"]) {
        "The provider reached a usage limit. Try again later or use offline search."
    } else if mentions(&["timed out", "timeout"]) {
        "The provider timed out. Try again or search Help offline."
    } else if mentions(&[
        "temporarily unavailable",
        "network",
        "connection",
        "could not be reached",
    ]) {
        "The provider is unavailable. Try again later or use offline search."
    } else if mentions(&["tool request", "tool calling"]) {
        "The provider rejected the Help tools. Choose a compatible model or turn off tools for this Direct API model."
    } else if mentions(&["model", "404"]) {
        "The selected model couldn’t answer. Check the model in the agent panel or choose another agent."
    } else {
        UNAVAILABLE
    }
}

/// Include a bounded local selection even for providers that cannot call tools.
/// The sources shown by the reader come from this same selection, never from
/// arbitrary addresses invented by the model.
async fn prepare(
    hub: &McpHubHandle,
    question: &str,
    model_tools: Option<bool>,
) -> Result<(AgentMessage, Vec<Value>), String> {
    let query: String = question.chars().take(512).collect();
    let matches = hub
        .execute_tool_direct("ternlet_help_search", json!({"query":query}))
        .await?;
    let matches: Value =
        serde_json::from_str(&matches).map_err(|_| "Could not read the Help index.")?;
    let mut articles = Vec::new();
    let mut sources = Vec::new();
    for hit in matches["results"].as_array().into_iter().flatten().take(3) {
        let body = hub
            .execute_tool_direct("ternlet_help_read", json!({"article":hit["id"]}))
            .await?;
        let doc: Value =
            serde_json::from_str(&body).map_err(|_| "Could not load a Help article.")?;
        let source = json!({"id":doc["id"], "title":doc["title"], "url":doc["url"]});
        let content: String = doc["content"]
            .as_str()
            .unwrap_or_default()
            .chars()
            .take(4200)
            .collect();
        articles.push(json!({"source":source,"content":content}));
        sources.push(source);
    }
    let reference = json!({"version":matches["version"],"articles":articles});
    let message = AgentMessage {
        parts: vec![
            PromptPart::Instructions(format!(
                "{INSTRUCTIONS}\nHandbook material follows.\n{reference}"
            )),
            PromptPart::UserText(question.to_owned()),
        ],
        sensitive: true,
        tools: model_tools,
        vision: None,
    };
    Ok((message, sources))
}

impl Provider {
    /// Dropping this future closes the private channel and the last handle
    /// to the provider, even while connecting or waiting for tool results.
    pub async fn ask(self, hub: McpHubHandle, question: String, replies: mpsc::Sender<Reply>) {
        let result = tokio::time::timeout(
            Duration::from_secs(120),
            self.run(hub, question.trim(), &replies),
        )
        .await;
        let last = match result {
            Ok(Ok(reply)) => reply,
            Ok(Err(message)) => Reply::Error(message),
            Err(_) => Reply::Error(failure("timeout").into()),
        };
        let _ = replies.send(last).await;
    }

    async fn run(
        self,
        hub: McpHubHandle,
        question: &str,
        replies: &mpsc::Sender<Reply>,
    ) -> Result<Reply, String> {
        if question.is_empty() || question.chars().take(2001).count() > 2000 {
            return Err("Enter a question of up to 2,000 characters.".into());
        }
        // The general chat launcher falls back to its default cloud provider.
        // A Help question must go only to the explicitly disclosed recipient.
        if self.kind == AgentKind::DirectApi && self.direct.is_none() {
            return Err(UNAVAILABLE.into());
        }
        let channel = hub.help_channel().map_err(|_| UNAVAILABLE)?;
        let (prompt, sources) = prepare(&channel.hub(), question, self.model_tools).await?;
        // Even a CLI that infers context from its working directory should
        // not inherit a workspace the browser was launched from.
        let empty = tempfile::tempdir().map_err(|_| UNAVAILABLE)?;
        let (handle, mut events) = spawn_agent_session_with_preferences(
            self.kind,
            channel.hub(),
            empty.path().to_owned(),
            self.custom,
            self.direct,
            Some(self.claude),
            self.preferences,
        )
        .map_err(|_| UNAVAILABLE)?;
        // A Windows process keeps its working directory open. Retain the
        // directory until its adapter has stopped, including on cancellation.
        // The last session handle and event receiver still own shutdown.
        let commands = handle.cmd_tx.clone();
        tokio::spawn(async move {
            commands.closed().await;
            drop(empty);
        });
        let mut pending = Some(prompt);
        let mut text = String::new();
        while let Some(event) = events.recv().await {
            match event {
                AgentEvent::SessionReady { .. } => {
                    if let Some(message) = pending.take() {
                        handle
                            .send_bound_message(message, channel.hub())
                            .map_err(|_| LOST)?;
                    }
                }
                AgentEvent::TextDelta(delta) if pending.is_none() => {
                    if text.len().saturating_add(delta.len()) > 64 * 1024 {
                        return Err("The answer was too long. Try a more specific question.".into());
                    }
                    text.push_str(&delta);
                    replies.send(Reply::Delta(delta)).await.map_err(|_| LOST)?;
                }
                AgentEvent::Permission { request, reply } => {
                    let _ = reply.send(request.reject_once());
                    return Err("The provider requested access outside this Help session. Try a different provider or use the offline articles.".into());
                }
                AgentEvent::TurnCompleted { stop_reason } => {
                    if matches!(stop_reason.as_str(), "Cancelled" | "MaxSteps")
                        || text.trim().is_empty()
                    {
                        return Err(
                            "The provider did not finish an answer. Try rephrasing the question."
                                .into(),
                        );
                    }
                    return Ok(Reply::Done { text, sources });
                }
                AgentEvent::SettingsRejected { .. } => {
                    return Err("The saved model or effort is unavailable. Choose a different setting in the agent panel.".into());
                }
                AgentEvent::Error(message) => return Err(failure(&message).into()),
                AgentEvent::Disconnected => break,
                _ => {}
            }
        }
        Err(LOST.into())
    }
}
