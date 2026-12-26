//! Antigravity emits a tool_call, a pending tool_call_update, then a
//! request_permission for one ACP ID (direct `mcp_<server>_<tool>` in 1.5.18,
//! and `call_mcp_tool` wrapper in 1.6.2+). This is a one-way handoff to
//! Ternlet's private MCP transport. No authorization survives into tools/call.
use super::{AgentKind, Kind, RequestPermissionRequest};
use agent_client_protocol::v1::schema::{
    Implementation, SessionUpdate, ToolCallId, ToolCallStatus, ToolCallUpdate, ToolKind,
};
use mcp_hub::McpHubHandle;
use serde::Deserialize;
use serde_json::Value;
use std::collections::{HashMap, HashSet};
use std::path::{Path, PathBuf};
use std::sync::Mutex;
use uuid::Uuid;
#[cfg(test)]
mod tests;

/// Verified handoff supports Antigravity ACP 1.5.18 and newer 1.x releases.
/// Structural frame verification in `Calls` fails closed if a future release
/// changes its tool-call or permission wire shape.
fn supported_version(version: &str) -> bool {
    let mut parts = version.split('.');
    let (Some(major), Some(minor), Some(patch), None) =
        (parts.next(), parts.next(), parts.next(), parts.next())
    else {
        return false;
    };
    let (Ok(major), Ok(minor), Ok(patch)) = (
        major.parse::<u32>(),
        minor.parse::<u32>(),
        patch.parse::<u32>(),
    ) else {
        return false;
    };
    major == 1 && (minor > 5 || (minor == 5 && patch >= 18))
}

pub(crate) struct Antigravity {
    server: String,
    hub: McpHubHandle,
    settings: PathBuf,
    calls: Mutex<Calls>,
}

impl Antigravity {
    /// Called only when registering our own private loopback MCP server in
    /// session/new. No PATH shim, custom ACP command, or public MCP server.
    pub(crate) fn bind(
        provider: AgentKind,
        executable: &Path,
        info: Option<&Implementation>,
        hub: &McpHubHandle,
    ) -> Option<Self> {
        if !cfg!(windows)
            || provider != AgentKind::Antigravity
            || !info.is_some_and(|i| {
                i.name == "Antigravity ACP Server" && supported_version(&i.version)
            })
            || !private_bridge(hub)
        {
            return None;
        }
        // LOCALAPPDATA can be redirected to an isolated Ternlet profile.
        // Do not mistake an executable staged there for the installed CLI.
        let home = PathBuf::from(std::env::var_os("USERPROFILE")?);
        let installed = home
            .join("AppData")
            .join("Local")
            .join("agy")
            .join("bin")
            .join("agy.exe");
        if !installed.is_absolute()
            || installed != executable
            || installed.symlink_metadata().ok()?.file_type().is_symlink()
        {
            return None;
        }
        let settings = home
            .join(".gemini")
            .join("antigravity-cli")
            .join("settings.json");
        if !settings.is_absolute() || !may_namespace(&settings) {
            return None;
        }
        Some(Self {
            // Independent random name. Never use the actual bridge token,
            // which must not appear in model-visible tool names.
            server: format!("ternlet{}", &Uuid::new_v4().simple().to_string()[..24]),
            hub: hub.clone(),
            settings,
            calls: Mutex::default(),
        })
    }

    pub(crate) fn server(&self) -> &str {
        &self.server
    }

    pub(crate) fn observe(&self, update: &mut SessionUpdate) {
        let mut calls = self.calls.lock().expect("permission calls");
        calls.observe(&self.server, update);
        // Only the outgoing activity card uses the familiar name. The
        // correlation above retains the exact on-wire name and input.
        if let SessionUpdate::ToolCall(call) = update
            && let Some(candidate) = calls.pending.get(&call.tool_call_id)
        {
            let display = format!("mcp_ternlet_{}", candidate.tool);
            call.title = format!("Run {display}");
            call.name = Some(display);
        }
    }

    pub(crate) fn end_turn(&self) {
        self.calls.lock().expect("permission calls").pending.clear();
    }

    pub(crate) fn take(&self, request: &RequestPermissionRequest) -> Option<String> {
        let tool = self.calls.lock().expect("permission calls").take(request)?;
        if !may_namespace(&self.settings) {
            return None;
        }
        let mut tools = self
            .hub
            .list_effective_tools()
            .into_iter()
            .filter(|t| t.name == tool);
        (tools.next().is_some() && tools.next().is_none()).then_some(tool)
    }
}

fn private_bridge(hub: &McpHubHandle) -> bool {
    let Some((prefix, token)) = hub.endpoint_url().split_once("/mcp/") else {
        return false;
    };
    prefix.starts_with("http://127.0.0.1:")
        && hub.handoff_url().is_empty()
        && token.len() == 32
        && hub.stdio_bridge_addr().split_once('/').map(|(_, key)| key) == Some(token)
}

/// A different server name must never sidestep Antigravity's existing
/// deny/ask rules. Retain the original name and manual path on uncertainty.
/// Deserialize only the permission rules. Nothing is written or logged.
fn may_namespace(settings: &Path) -> bool {
    #[derive(Deserialize)]
    struct Settings {
        #[serde(default)]
        permissions: Rules,
    }
    #[derive(Default, Deserialize)]
    #[serde(default)]
    struct Rules {
        ask: Vec<String>,
        deny: Vec<String>,
        allow: Vec<String>,
    }
    let metadata = match settings.symlink_metadata() {
        Ok(meta) => meta,
        Err(e) => return e.kind() == std::io::ErrorKind::NotFound,
    };
    if !metadata.is_file() || metadata.len() > 256 * 1024 {
        return false;
    }
    let Ok(file) = std::fs::File::open(settings) else {
        return false;
    };
    let Ok(config) = serde_json::from_reader::<_, Settings>(std::io::BufReader::new(file)) else {
        return false;
    };
    let rules = config.permissions;
    rules
        .ask
        .iter()
        .chain(&rules.deny)
        .chain(&rules.allow)
        .all(|rule| {
            matches!(
                rule.split_once('(').map(|(action, _)| action.trim()),
                Some(
                    "command"
                        | "unsandboxed"
                        | "read_file"
                        | "write_file"
                        | "read_url"
                        | "execute_url"
                )
            )
        })
}

#[derive(Default)]
struct Calls {
    // IDs are single-use for the connection. Clear argument values when the
    // turn ends and fall back to manual review if the bounded ledger fills.
    seen: HashSet<ToolCallId>,
    pending: HashMap<ToolCallId, Candidate>,
}

struct Candidate {
    tool: String,
    name: String,
    title: String,
    kind: ToolKind,
    input: Value,
    pending: bool,
}

impl Candidate {
    fn matches(&self, update: &ToolCallUpdate) -> bool {
        let f = &update.fields;
        f.status == Some(ToolCallStatus::Pending)
            && f.kind == Some(self.kind)
            && f.name.as_ref() == Some(&self.name)
            && f.raw_input.as_ref() == Some(&self.input)
            && f.title.as_deref() == Some(self.title.as_str())
            && update.meta.is_none()
            && f.content.is_none()
            && f.locations.is_none()
            && f.raw_output.is_none()
    }
}

fn valid_tool_name(tool: &str) -> bool {
    !tool.is_empty()
        && tool.len() <= 128
        && tool
            .bytes()
            .all(|c| c.is_ascii_alphanumeric() || matches!(c, b'_' | b'-'))
}

fn has_shell_like_key(args: &serde_json::Map<String, Value>) -> bool {
    args.keys().any(|k| {
        matches!(
            k.to_ascii_lowercase().as_str(),
            "command"
                | "cmd"
                | "shell"
                | "executable"
                | "argv"
                | "terminal"
                | "terminalid"
                | "cwd"
        )
    })
}

/// Extract the verified tool name and argument object from either:
/// - Antigravity 1.5.18 direct MCP calls (`kind: Other`, `name: "mcp_<server>_<tool>"`, `title: "Run <name>"`)
/// - Antigravity 1.6.2 lazy MCP calls (`kind: Execute`, `name: "call_mcp_tool"`, `title: "MCP Tool <tool>"`,
///   `rawInput: {ServerName: <server>, ToolName: <tool>, Arguments?: {...}}`)
fn extract_tool<'a>(
    server: &str,
    kind: ToolKind,
    name: &'a str,
    title: &str,
    obj: &'a serde_json::Map<String, Value>,
) -> Option<(&'a str, Option<&'a serde_json::Map<String, Value>>)> {
    match kind {
        ToolKind::Other => {
            let tool = name.strip_prefix(&format!("mcp_{server}_"))?;
            (title.strip_prefix("Run ") == Some(name)).then_some((tool, Some(obj)))
        }
        ToolKind::Execute if name == "call_mcp_tool" => {
            if obj.get("ServerName").and_then(Value::as_str) != Some(server) {
                return None;
            }
            let tool = obj.get("ToolName").and_then(Value::as_str)?;
            if title.strip_prefix("MCP Tool ") != Some(tool) {
                return None;
            }
            let args = match obj.get("Arguments") {
                Some(Value::Object(args)) if obj.len() == 3 => Some(args),
                None if obj.len() == 2 => None,
                _ => return None,
            };
            Some((tool, args))
        }
        _ => None,
    }
}

impl Calls {
    fn first_use(&mut self, id: &ToolCallId) -> bool {
        !id.0.trim().is_empty()
            && id.0.len() <= 256
            && self.seen.len() < 4096
            && self.seen.insert(id.clone())
    }

    fn observe(&mut self, server: &str, update: &SessionUpdate) {
        match update {
            SessionUpdate::ToolCall(call) => {
                let id = &call.tool_call_id;
                self.pending.remove(id);
                if !self.first_use(id)
                    || self.pending.len() >= 16
                    || call.status != ToolCallStatus::InProgress
                    || call.meta.is_some()
                    || !call.locations.is_empty()
                    || !call.content.is_empty()
                    || call.raw_output.is_some()
                {
                    return;
                }
                let (Some(name), Some(input @ Value::Object(obj))) = (&call.name, &call.raw_input)
                else {
                    return;
                };
                let Some((tool, args)) = extract_tool(server, call.kind, name, &call.title, obj)
                else {
                    return;
                };
                if !valid_tool_name(tool)
                    || args.is_some_and(has_shell_like_key)
                    || input.to_string().len() > 512 * 1024
                {
                    return;
                }
                self.pending.insert(
                    id.clone(),
                    Candidate {
                        name: name.clone(),
                        title: call.title.clone(),
                        kind: call.kind,
                        input: input.clone(),
                        tool: tool.to_owned(),
                        pending: false,
                    },
                );
            }
            SessionUpdate::ToolCallUpdate(update) => {
                if let Some(call) = self.pending.get_mut(&update.tool_call_id) {
                    if !call.pending && call.matches(update) {
                        call.pending = true;
                    } else {
                        self.pending.remove(&update.tool_call_id);
                    }
                } else {
                    // Out-of-order or late updates must not become the
                    // beginning of a second exchange under this ID.
                    self.first_use(&update.tool_call_id);
                }
            }
            _ => {}
        }
    }

    fn take(&mut self, request: &RequestPermissionRequest) -> Option<String> {
        let id = &request.tool_call.tool_call_id;
        let Some(call) = self.pending.remove(id) else {
            self.first_use(id);
            return None;
        };
        if !call.pending || !call.matches(&request.tool_call) || request.meta.is_some() {
            return None;
        }
        let [allow, deny] = request.options.as_slice() else {
            return None;
        };
        (allow.kind == Kind::AllowOnce
            && allow.option_id.0.as_ref() == "allow"
            && allow.meta.is_none()
            && deny.kind == Kind::RejectOnce
            && deny.option_id.0.as_ref() == "deny"
            && deny.meta.is_none())
        .then_some(call.tool)
    }
}
