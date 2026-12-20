//! Trusted application capabilities exist on one embedded channel. The public
//! endpoint has no way to populate them, even with an identical tab snapshot.
use super::*;

pub type RichReply = (String, Option<(String, Vec<u8>)>);

#[derive(Clone, Debug, PartialEq)]
pub struct AgentTools {
    pub browser: bool,
    pub websites: bool,
    pub local: Vec<EffectiveToolSpec>,
}

impl Default for AgentTools {
    fn default() -> Self {
        Self {
            browser: true,
            websites: true,
            local: Vec::new(),
        }
    }
}

pub(super) fn reserved(mut name: &str) -> bool {
    // An active tool may itself be named like another tab's alias. Check
    // through every prefix in both list and call paths.
    while let Some((_, inner)) = parse_namespaced_tool(name) {
        name = inner;
    }
    name.starts_with("ternlet_local_")
}

#[test]
fn reserve_explicit_and_nested_tab_aliases() {
    assert!(reserved("tab2__ternlet_local_files_read"));
    assert!(reserved("tab3__tab2__ternlet_local_files_read"));
    assert!(!reserved("tab2__get_local_time"));
}

impl AgentChannel {
    pub fn configure_tools(&self, policy: AgentTools) {
        let hub = self.hub();
        let mut current = hub.shared.tool_policy.write().expect("agent tools");
        if *current != policy {
            *current = policy;
            drop(current);
            hub.notify_tool_list_changed();
        }
    }
}

impl SharedHubState {
    pub(super) fn browser_enabled(&self) -> bool {
        self.tool_policy.read().expect("agent tools").browser
    }

    pub(super) fn websites_enabled(&self) -> bool {
        self.tool_policy.read().expect("agent tools").websites
    }

    pub(super) fn exposed_tools(&self, snap: &BrowserSnapshot) -> Vec<Tool> {
        let embedded = self.agent.is_some();
        let policy = self.tool_policy.read().expect("agent tools");
        let mut tools = collect_exposed_rmcp_tools(snap, embedded);
        // Page registrations can never impersonate a private capability.
        tools.retain(|t| !reserved(&t.name));
        if !embedded {
            return tools;
        }
        let builtin = builtin_browser_tools();
        tools.retain(|t| {
            if builtin.iter().any(|b| b.name == t.name) {
                policy.browser
            } else {
                policy.websites
            }
        });
        if let Some(shot) = tools
            .iter_mut()
            .find(|t| t.name == "browser_capture_screenshot")
        {
            shot.description = Some(Cow::Borrowed(
                "Capture a tab viewport as a PNG image. For Canvas use canvas_capture. No local file is saved.",
            ));
        }
        tools.extend(
            policy
                .local
                .iter()
                .filter(|s| s.name.starts_with("ternlet_local_"))
                .map(|spec| {
                    let mut tool = Tool::default();
                    tool.name = Cow::Owned(spec.name.clone());
                    tool.description = Some(Cow::Owned(spec.description.clone()));
                    tool.input_schema = Arc::new(value_to_json_object(spec.parameters.clone()));
                    tool
                }),
        );
        tools
    }
}

pub(super) async fn execute(
    shared: &turn::Call<'_>,
    name: &str,
    args: Value,
) -> Result<ToolOutput, String> {
    if shared.agent.is_none()
        || !shared
            .tool_policy
            .read()
            .expect("agent tools")
            .local
            .iter()
            .any(|s| s.name == name)
    {
        return Err("This tool is unavailable on this connection.".into());
    }
    let (response_tx, rx) = oneshot::channel();
    shared
        .send(McpCommand::LocalTool {
            name: name.into(),
            args,
            response_tx,
        })
        .await?;
    let result = await_with_approval_timeout(shared, rx)
        .await
        .map_err(|wait| format!("Local request expired ({wait})."))?
        .map_err(|_| "Local access was withdrawn or this request was cancelled.")??;
    shared.ensure_current()?;
    Ok(ToolOutput::rich(result))
}
