//! Metadata reads use the same UI decision path as browser actions.
//! Keep each approval bound to the exact visible inventory it was offered for.
use super::*;
use std::collections::HashMap;
use std::sync::Mutex;
use tokio::sync::watch;

const AGGREGATE: TabId = TabId(0);
const CHANGED: &str = "Browser information changed during review. Retry with the current tabs.";

/// Each sender denotes one uninterrupted revision of a tab's metadata.
/// Dropping it invalidates every pending reader of that revision, even if a
/// tab changes and immediately returns to its former URL or registration.
#[derive(Default)]
pub(super) struct Reviews(Mutex<Option<HashMap<TabId, watch::Sender<()>>>>);

impl McpHubHandle {
    /// Opt in before serving application calls. Standalone hub users that
    /// don't implement ReviewRead retain their existing command protocol.
    pub fn enable_permission_reviews(&self) {
        self.shared
            .read_reviews
            .0
            .lock()
            .unwrap()
            .get_or_insert_default();
    }
}

impl Reviews {
    fn enabled(&self) -> bool {
        self.0.lock().unwrap().is_some()
    }

    /// Pin while holding the snapshot read lock, never while awaiting a UI response.
    pub(super) fn pin(&self, tab: TabId) -> Option<Pin> {
        let mut state = self.0.lock().unwrap();
        let listeners = state.as_mut()?;
        let revision = listeners.entry(tab).or_insert_with(|| watch::channel(()).0);
        Some(Pin {
            tab,
            validity: revision.subscribe(),
        })
    }

    pub(super) fn update(&self, before: &BrowserSnapshot, after: &BrowserSnapshot) {
        if let Some(listeners) = self.0.lock().unwrap().as_mut() {
            listeners.retain(|&tab, revision| {
                revision.receiver_count() > 0 && unchanged(before, after, tab)
            });
        }
    }

    pub(super) fn invalidate(&self, removed: Option<TabId>) {
        if let Some(listeners) = self.0.lock().unwrap().as_mut() {
            if let Some(tab) = removed {
                listeners.remove(&tab);
                listeners.remove(&AGGREGATE);
            } else {
                listeners.clear();
            }
        }
    }
}

fn unchanged(before: &BrowserSnapshot, after: &BrowserSnapshot, tab: TabId) -> bool {
    if tab == AGGREGATE {
        return before == after;
    }
    if before.exposure_policy != after.exposure_policy
        || (before.active_tab == tab) != (after.active_tab == tab)
    {
        return false;
    }
    if before.active_tab == tab
        && (before.active_url != after.active_url
            || before.active_title != after.active_title
            || before.active_origin != after.active_origin
            || before.active_site_scope != after.active_site_scope
            || before.active_has_site_skill != after.active_has_site_skill
            || before.discovery != after.discovery
            || before.active_tools != after.active_tools)
    {
        return false;
    }
    before.tabs.iter().find(|t| t.id == tab) == after.tabs.iter().find(|t| t.id == tab)
        && before.all_tab_tools.iter().find(|t| t.id == tab)
            == after.all_tab_tools.iter().find(|t| t.id == tab)
}

pub(super) struct Pin {
    tab: TabId,
    validity: watch::Receiver<()>,
}

impl Pin {
    pub(super) async fn approve(
        self,
        call: &turn::Call<'_>,
        tool_name: &str,
        arguments: &Value,
    ) -> Result<(), String> {
        call.bind_read(self.validity)?;
        if !call.browser_enabled() {
            return Err("Browser tools are off for this chat.".into());
        }
        let (response_tx, rx) = oneshot::channel();
        call.send(McpCommand::ReviewRead {
            tab_id: self.tab,
            tool_name: tool_name.to_owned(),
            arguments: arguments.clone(),
            response_tx,
        })
        .await?;
        response(call, tool_name, rx).await?;
        call.ensure_current()
    }
}

pub(super) async fn response<T>(
    call: &turn::Call<'_>,
    name: &str,
    rx: oneshot::Receiver<Result<T, String>>,
) -> Result<T, String> {
    // Keep watching during a follow-up Describe or skill lookup as well as
    // during the decision. A configured infinite deadline is not a lease.
    let wait = await_with_approval_timeout(call, rx);
    let reply = if let Some(mut pin) = call.read_revision() {
        let result = tokio::select! {
            biased;
            _ = pin.changed() => None,
            result = wait => Some(result),
        };
        let Some(reply) = result else {
            let _ = call.cmd_tx.send(McpCommand::PruneAbandonedApprovals);
            return Err(CHANGED.into());
        };
        reply
    } else {
        wait.await
    };
    reply
        .map_err(|wait| format!("Timed out waiting for {name} approval ({wait})."))?
        .map_err(|_| format!("{name} was cancelled."))?
}

pub(super) async fn list_tabs(call: &turn::Call<'_>) -> Result<String, String> {
    let (tabs, pin) = {
        let snap = call.snapshot.read().expect("snapshot lock poisoned");
        (snap.tabs.clone(), call.read_reviews.pin(AGGREGATE))
    };
    if let Some(pin) = pin {
        pin.approve(call, "browser_list_tabs", &serde_json::json!({}))
            .await?;
    }
    serde_json::to_string_pretty(&tabs).map_err(|e| e.to_string())
}

/// A tab filter cannot change the scope of a profile-wide request. Settings,
/// overview and agent discovery remain aggregate reads even with a tabId.
pub(super) fn describe_target(args: &Value) -> TabId {
    match args.get("topic").and_then(Value::as_str) {
        Some("workspace" | "tasks" | "tools" | "canvas") => args
            .get("tabId")
            .and_then(Value::as_u64)
            .map(TabId)
            .unwrap_or(AGGREGATE),
        _ => AGGREGATE,
    }
}

pub(super) async fn describe(call: &turn::Call<'_>, args: Value) -> Result<String, String> {
    let pin = if call.read_reviews.enabled() {
        let topic = match args.get("topic") {
            None => "overview",
            Some(topic) => topic.as_str().ok_or("Invalid discovery topic.")?,
        };
        if !matches!(
            topic,
            "overview" | "settings" | "agents" | "workspace" | "tasks" | "tools" | "canvas"
        ) || args
            .get("preview")
            .is_some_and(|p| topic != "settings" || !p.is_object())
        {
            return Err("Invalid discovery topic or preview.".into());
        }
        let snap = call.snapshot.read().expect("snapshot lock poisoned");
        if args.get("tabId").is_some() {
            resolve_in_snapshot(&snap, call.agent.is_some(), &args)?;
        }
        call.read_reviews.pin(describe_target(&args))
    } else {
        None
    };
    if let Some(pin) = pin {
        pin.approve(call, "ternlet_describe", &args).await?;
    }
    let (response_tx, rx) = oneshot::channel();
    call.send(McpCommand::Describe { args, response_tx })
        .await?;
    response(call, "ternlet_describe", rx).await
}

pub(super) async fn skill(
    call: &turn::Call<'_>,
    name: &str,
    args: &Value,
) -> Result<String, String> {
    let authoring = name == "browser_get_authoring_skill";
    let (tab_id, pin) = {
        let snap = call.snapshot.read().expect("snapshot lock poisoned");
        let target = resolve_in_snapshot(&snap, call.agent.is_some(), args);
        // Only the external global playbook may be read without a visible tab.
        let tab_id = if authoring && call.agent.is_none() && args.get("tabId").is_none() {
            target.ok()
        } else {
            Some(target?)
        };
        (tab_id, call.read_reviews.pin(tab_id.unwrap_or(AGGREGATE)))
    };
    if let Some(pin) = pin {
        pin.approve(call, name, args).await?;
    }
    let (response_tx, rx) = oneshot::channel();
    call.send(if authoring {
        McpCommand::GetAuthoringSkill {
            tab_id,
            response_tx,
        }
    } else {
        McpCommand::GetSiteSkill {
            tab_id: tab_id.ok_or("Site skill requires an available tab.")?,
            response_tx,
        }
    })
    .await?;
    response(call, name, rx).await
}
