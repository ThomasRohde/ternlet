//! Ask Ternlet belongs to the Help document that submitted the question.
//! Nothing in this module appends to chats or captures browser state.
use super::*;
use agent_host::help::{Provider, Reply};
use serde_json::{Value, json};

struct Running {
    generation: Uuid,
    task: tokio::task::JoinHandle<()>,
}

impl Drop for Running {
    fn drop(&mut self) {
        self.task.abort();
    }
}

#[derive(Default)]
pub(super) struct State(HashMap<TabId, Running>);

// Expose the recipient and a change marker. Never serialize the actual
// configuration, which may contain a private path, token or environment.
fn provider_info(settings: &AppSettings, kind: AgentKind, direct_model: &str) -> Value {
    let (label, recipient) = match kind {
        AgentKind::DirectApi => {
            let config = &settings.direct_api;
            let origin = reqwest::Url::parse(config.base_url.trim())
                .ok()
                .filter(|url| matches!(url.scheme(), "http" | "https"))
                .map(|url| url.origin().ascii_serialization())
                .unwrap_or_else(|| "Direct API".into());
            let model = direct_model.trim();
            let label = if model.is_empty() {
                "Direct API"
            } else {
                model
            };
            (
                format!("{label} · {origin}"),
                format!("direct:{}:{model}", settings.direct_generation),
            )
        }
        AgentKind::CustomAcp => (
            format!("Custom ACP · {}", settings.custom_agent.name),
            format!("custom:{}", settings.custom_generation),
        ),
        _ => (
            kind.display_name().to_owned(),
            kind.short_label().to_owned(),
        ),
    };
    json!({"provider":label, "recipient":recipient})
}

impl BrowserApp {
    pub(super) fn help_provider(&self, id: TabId, cx: &Context<Self>) -> Value {
        // Model selection is restored per tab. The saved URL and credential
        // remain a pair even while the user is editing another profile.
        if let Some(session) = self.agents.sessions.get(&id) {
            let model = session.direct_model.read(cx).value();
            provider_info(&self.settings, session.kind, model.as_ref())
        } else {
            provider_info(
                &self.settings,
                self.settings.selected_agent,
                &self.settings.direct_api.model,
            )
        }
    }

    pub(super) fn cancel_help(&mut self, id: TabId) {
        self.help_ask.0.remove(&id);
    }

    /// Called only from the verified Help document on explicit submission.
    pub(super) fn ask_help(
        &mut self,
        id: TabId,
        request: String,
        question: String,
        recipient: String,
        cx: &mut Context<Self>,
    ) {
        if self.shutdown || id != self.active_tab_id || request.is_empty() || request.len() > 128 {
            return;
        }
        let Some(session) = self.agents.sessions.get(&id) else {
            return;
        };
        let kind = session.kind;
        if self.help_provider(id, cx)["recipient"].as_str() != Some(recipient.as_str()) {
            self.post_help(id, json!({
                "type":"ask","request":request,"status":"error",
                "text":"The provider changed. Reopen Ask Ternlet and check the recipient before sending."
            }));
            return;
        }
        if self.help_ask.0.contains_key(&id) {
            self.post_help(
                id,
                json!({
                    "type":"ask","request":request,"status":"error",
                    "text":"Wait for this answer or stop it before asking another question."
                }),
            );
            return;
        }
        let mut claude = self.settings.claude_cli.clone();
        if kind.uses_claude_cli() {
            for option in &session.selectors {
                claude.apply(&option.config_id, &option.current_id);
            }
        }
        let provider = Provider {
            kind,
            direct: (kind == AgentKind::DirectApi).then(|| agent_host::DirectApiConfig {
                model: session.direct_model.read(cx).value().to_string(),
                ..self.settings.direct_api.clone()
            }),
            custom: (kind == AgentKind::CustomAcp).then(|| self.settings.custom_agent.clone()),
            model_tools: (kind == AgentKind::DirectApi)
                .then(|| session.local.groups(&self.settings, kind).model_tools)
                .flatten(),
            claude,
            preferences: if kind == AgentKind::CustomAcp && !session.remember_pickers {
                AgentPreferences::default()
            } else {
                AgentPreferences::from_selectors(&session.selectors)
            },
        };
        let (tx, mut replies) = mpsc::channel(16);
        let generation = Uuid::new_v4();
        let task = self
            .runtime
            .spawn(provider.ask(self.mcp_hub.clone(), question, tx));
        self.help_ask.0.insert(id, Running { generation, task });
        cx.spawn(async move |this, cx| {
            loop {
                let reply = replies.recv().await.unwrap_or_else(|| {
                    Reply::Error("The provider stopped. Try again or search offline.".into())
                });
                let keep = this.update(cx, |app, _| {
                    // A queued delta or error from a cancelled request may
                    // arrive after a new document starts in the same tab.
                    if !app.help_ask.0.get(&id).is_some_and(|job| job.generation == generation) {
                        return false;
                    }
                    let more = matches!(reply, Reply::Delta(_));
                    let data = match reply {
                        Reply::Delta(text) => json!({"type":"ask","request":request,"status":"delta","text":text}),
                        Reply::Done { text, sources } => json!({"type":"ask","request":request,"status":"done","text":text,"sources":sources}),
                        Reply::Error(text) => json!({"type":"ask","request":request,"status":"error","text":text}),
                    };
                    if !more {
                        app.cancel_help(id);
                    }
                    app.post_help(id, data);
                    more
                });
                if !matches!(keep, Ok(true)) {
                    break;
                }
            }
        }).detach();
    }
}

#[cfg(test)]
mod tests {
    use super::{AgentKind, AppSettings, provider_info};

    #[test]
    fn recipients_exclude_configuration_and_change_when_provider_changes() {
        let mut settings = AppSettings::default();
        let mut direct = settings.direct_api.clone();
        direct.base_url = "https://provider.test/v1?private=example".into();
        direct.api_key = "private key".into();
        settings.set_direct_api(direct.clone());
        let before = provider_info(&settings, AgentKind::DirectApi, "restored-model");
        assert!(
            before["provider"]
                .as_str()
                .unwrap()
                .starts_with("restored-model")
        );
        assert_ne!(
            before["recipient"],
            provider_info(&settings, AgentKind::DirectApi, "another-model")["recipient"]
        );
        assert!(before.to_string().contains("https://provider.test"));
        assert!(!before.to_string().contains("private"));
        direct.base_url = "https://second.test/".into();
        settings.set_direct_api(direct);
        assert_ne!(
            before["recipient"],
            provider_info(&settings, AgentKind::DirectApi, "restored-model")["recipient"]
        );
        settings.custom_agent.env_lines = "PRIVATE=example".into();
        let custom = provider_info(&settings, AgentKind::CustomAcp, "");
        assert!(!custom.to_string().contains("PRIVATE"));
    }
}
