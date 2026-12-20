//! ACP decisions belong to one provider request. A reply is never a grant to
//! execute an MCP operation, or permission to replay a later provider request.
use super::{AgentEvent, AgentKind};
use agent_client_protocol::v1::schema::{
    PermissionOptionKind as Kind, RequestPermissionOutcome as Outcome, RequestPermissionRequest,
    RequestPermissionResponse, SelectedPermissionOutcome,
};
use serde_json::{Value, json};
use std::collections::HashSet;
use tokio::sync::{mpsc, oneshot};
use uuid::Uuid;

mod antigravity;
#[cfg(test)]
mod tests;
pub(super) use antigravity::Antigravity;

/// Only the originating request can issue a selectable reply. Two concurrently
/// running adapters can legitimately reuse the same ACP session and option IDs.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct PermissionReply {
    request: Uuid,
    index: Option<usize>,
}

/// Keep the full, typed ACP request in memory for the lifetime of the card.
/// Its untrusted content must never enter chat history or diagnostic output.
pub struct ProviderPermission {
    pub title: String,
    pub provider: AgentKind,
    id: Uuid,
    acp: RequestPermissionRequest,
    handoff: Option<String>,
    details: String,
}

impl std::fmt::Debug for ProviderPermission {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("ProviderPermission")
            .field("provider", &self.provider)
            .field("options", &self.acp.options.len())
            .finish_non_exhaustive()
    }
}

impl ProviderPermission {
    pub(super) fn new(
        provider: AgentKind,
        acp: RequestPermissionRequest,
        handoff: Option<String>,
        endpoint: &str,
    ) -> Self {
        let fields = &acp.tool_call.fields;
        let title = fields
            .title
            .as_deref()
            .filter(|s| !s.trim().is_empty())
            .or(fields.name.as_deref())
            .unwrap_or("Provider action");
        let title = display_text(title, endpoint, 180).replace(['\n', '\r'], " ");
        let mut details = json!({
            "name": fields.name, "kind": fields.kind, "arguments": fields.raw_input,
            "locations": fields.locations,
        });
        // Only include user-reviewable input. Output, arbitrary metadata,
        // media and transport/session identifiers don't belong on the card.
        if let Some(content) = &fields.content {
            details["content"] = Value::Array(
                content
                    .iter()
                    .filter_map(|part| {
                        let v = serde_json::to_value(part).ok()?;
                        match v["type"].as_str()? {
                            "diff" => Some(v),
                            "content" if v["content"]["type"] == "text" => {
                                Some(v["content"]["text"].clone())
                            }
                            _ => None,
                        }
                    })
                    .collect(),
            );
        }
        if let Some(obj) = details.as_object_mut() {
            obj.retain(|_, v| !v.is_null());
        }
        redact(&mut details);
        let details = display_text(&format!("{details:#}"), endpoint, 32 * 1024);
        Self {
            title,
            provider,
            id: Uuid::new_v4(),
            acp,
            handoff,
            details,
        }
    }

    /// Local identity for the pending card. ACP identifiers can be reused.
    pub fn id(&self) -> Uuid {
        self.id
    }

    /// The original options and provider metadata, including choices that
    /// would modify settings externally and cannot be safely presented here.
    pub fn acp(&self) -> &RequestPermissionRequest {
        &self.acp
    }

    pub fn details(&self) -> String {
        self.details.clone()
    }

    /// A correlated provider request to *forward* a call to the private hub.
    /// No target or authorization can be inferred from this string.
    pub fn handoff_tool(&self) -> Option<&str> {
        self.handoff.as_deref()
    }

    fn reply(&self, index: Option<usize>) -> PermissionReply {
        PermissionReply {
            request: self.id,
            index,
        }
    }

    fn unique(&self, kind: Kind) -> Option<usize> {
        let mut options = self
            .acp
            .options
            .iter()
            .enumerate()
            .filter(|(_, opt)| opt.kind == kind);
        let (index, _) = options.next()?;
        options.next().is_none().then_some(index)
    }

    pub fn can_allow_once(&self) -> bool {
        self.allow_once().index.is_some()
    }

    pub fn allow_once(&self) -> PermissionReply {
        self.reply(self.unique(Kind::AllowOnce).filter(|&i| {
            // A one-shot ACP response can change a whole turn or session.
            // Offer known effects only under their explicit provider label.
            let id = self.acp.options[i].option_id.0.as_ref();
            match self.provider {
                AgentKind::OpenAiCodex => !id.starts_with("allow_permissions_"),
                AgentKind::ClaudeCode => !id.starts_with("exit-plan-"),
                _ => true,
            }
        }))
    }

    pub fn reject_once(&self) -> PermissionReply {
        self.reply(self.unique(Kind::RejectOnce))
    }

    /// Additional *manual* provider decisions. Never translate an arbitrary
    /// allow_always into a session or persistent permission based on its label.
    pub fn choices(&self) -> Vec<(String, PermissionReply)> {
        let codex_mcp = self
            .acp
            .meta
            .as_ref()
            .and_then(|m| m.get("is_mcp_tool_approval"))
            == Some(&Value::Bool(true));
        let gemini_mcp = self
            .acp
            .tool_call
            .meta
            .as_ref()
            .and_then(|m| m.get("gemini-cli"))
            .and_then(|m| m.get("mcp"))
            .is_some_and(|m| {
                m["server_name"] == "ternlet"
                    && m["tool_name"].as_str().is_some_and(|s| !s.is_empty())
            });
        let mut choices = Vec::new();
        for (index, opt) in self.acp.options.iter().enumerate() {
            let id = opt.option_id.0.as_ref();
            let label = match (self.provider, &opt.kind, id) {
                (AgentKind::ClaudeCode, Kind::AllowOnce, "exit-plan-default") => {
                    "Leave plan mode · manual edits"
                }
                (AgentKind::OpenAiCodex, Kind::AllowAlways, "allow_session") if codex_mcp => {
                    "Allow tool for Codex session"
                }
                (AgentKind::GeminiCli, Kind::AllowAlways, "proceed_always_tool") if gemini_mcp => {
                    "Allow tool for Gemini session"
                }
                (AgentKind::OpenAiCodex, Kind::AllowOnce, "allow_permissions_turn") => {
                    "Grant for Codex turn"
                }
                (
                    AgentKind::OpenAiCodex,
                    Kind::AllowOnce,
                    "allow_permissions_turn_strict_auto_review",
                ) => "Grant for turn with Codex review",
                (AgentKind::OpenAiCodex, Kind::RejectOnce, "decline")
                    if self.unique(Kind::RejectOnce).is_none() =>
                {
                    "Decline and continue"
                }
                _ => continue,
            };
            choices.push((label.to_owned(), self.reply(Some(index))));
        }
        choices
    }
}

pub(super) fn display_text(s: &str, endpoint: &str, limit: usize) -> String {
    // Removing controls must not reassemble a credential after redaction.
    let mut text = s.to_owned();
    text.retain(|c| {
        (!c.is_control() || c == '\n')
            && !matches!(c, '\u{202a}'..='\u{202e}' | '\u{2066}'..='\u{2069}')
    });
    if text.to_ascii_lowercase().contains("bearer ") || text.contains(";base64,") {
        return "[redacted]".into();
    }
    if let Some((_, secret)) = endpoint.split_once("/mcp/")
        && !secret.is_empty()
        && text.contains(secret)
    {
        text = text.replace(secret, "[redacted]");
    }
    if let Some((pos, _)) = text.char_indices().nth(limit) {
        text.truncate(pos);
        text.push_str("… [truncated]");
    }
    text
}

fn redact(value: &mut Value) {
    match value {
        Value::Array(items) => items.iter_mut().for_each(redact),
        Value::Object(obj) => {
            for (key, val) in obj {
                let key = key.to_ascii_lowercase().replace(['_', '-'], "");
                if [
                    "password",
                    "passwd",
                    "secret",
                    "authorization",
                    "cookie",
                    "token",
                    "apikey",
                    "credential",
                ]
                .iter()
                .any(|key_part| key.contains(key_part))
                {
                    *val = Value::String("[redacted]".into());
                } else {
                    redact(val);
                }
            }
        }
        Value::String(s)
            if s.to_ascii_lowercase().contains("bearer ") || s.contains(";base64,") =>
        {
            *s = "[redacted]".into();
        }
        _ => {}
    }
}

pub(super) async fn permission_response(
    request: ProviderPermission,
    events: &mpsc::UnboundedSender<AgentEvent>,
    timeout: Option<std::time::Duration>,
) -> RequestPermissionResponse {
    let cancelled = || RequestPermissionResponse::new(Outcome::Cancelled);
    let options = &request.acp.options;
    let mut ids = HashSet::new();
    if options.is_empty()
        || options
            .iter()
            .any(|o| o.option_id.0.trim().is_empty() || !ids.insert(&o.option_id.0))
    {
        return cancelled();
    }
    let reject = request.reject_once();
    let mut selectable = vec![reject, request.allow_once()];
    selectable.extend(request.choices().into_iter().map(|(_, choice)| choice));
    let options: Vec<_> = options.iter().map(|o| o.option_id.clone()).collect();
    let id = request.id();
    let (reply, mut result) = oneshot::channel();
    let _ = events.send(AgentEvent::Permission {
        request: Box::new(request),
        reply,
    });
    let answer = if let Some(wait) = timeout {
        tokio::select! {
            biased;
            _ = tokio::time::sleep(wait) => {
                // Close before notifying the UI. The answer can no longer
                // arrive while a different question is being reviewed.
                drop(result);
                let _ = events.send(AgentEvent::PermissionExpired { id });
                return cancelled();
            }
            answer = &mut result => answer,
        }
    } else {
        result.await
    }
    .unwrap_or(reject);
    if !selectable.contains(&answer) {
        return cancelled();
    }
    match answer.index.and_then(|i| options.get(i)) {
        Some(id) => RequestPermissionResponse::new(Outcome::Selected(
            SelectedPermissionOutcome::new(id.clone()),
        )),
        None => cancelled(),
    }
}
