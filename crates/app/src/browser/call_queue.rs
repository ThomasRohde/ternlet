//! Page tools that wait for the running tool in their tab. A page runs one
//! tool at a time, so a second call can't replace the first call's in-page
//! confirmation or stop its script. Every check runs again before a call starts.
use super::*;

/// Bound the work that one turn can leave behind on a slow page.
const MAX_WAITING: usize = 32;
/// How long waiting calls give a stopped custom tool to settle.
const SETTLE_WAIT: std::time::Duration = std::time::Duration::from_secs(5);

const CHANGED: &str = "The page, its tools or your access changed while this call waited for another tool, so it did not run. Refresh browser_get_page_info before trying again.";
const NEEDS_REVIEW: &str = "Permissions changed while this call waited for another tool, so it did not run. Call the tool again to ask the user.";

/// Calls in arrival order. Tabs are independent of each other.
#[derive(Default)]
pub(super) struct CallQueue(Vec<PendingApproval>);

impl CallQueue {
    /// Returns the call when its tab already has too many waiting.
    fn push(&mut self, call: PendingApproval) -> Result<(), Box<PendingApproval>> {
        if self.0.iter().filter(|c| c.tab_id == call.tab_id).count() >= MAX_WAITING {
            return Err(Box::new(call));
        }
        self.0.push(call);
        Ok(())
    }

    pub fn waits_on(&self, tab_id: TabId) -> bool {
        self.0.iter().any(|c| c.tab_id == tab_id)
    }

    /// Remove the matching calls and tell each caller why.
    fn reject(&mut self, reason: &str, matches: impl Fn(&PendingApproval) -> bool) -> Vec<String> {
        self.0
            .extract_if(.., |c| matches(c))
            .map(|call| {
                call.action
                    .reject(format!("{reason} ('{}' did not run)", call.tool_name));
                call.call_id
            })
            .collect()
    }

    pub fn clear(&mut self) {
        self.0.clear();
    }

    /// Approved Favorites changes describe the list the user saw.
    pub fn cancel_stale_favorites(&mut self) {
        cancel_stale_favorites_previews(&mut self.0);
    }
}

impl BrowserApp {
    fn tab_runs_tool(&self, tab_id: TabId) -> bool {
        PendingToolCall::busy_on(
            self.pending_bridge_calls
                .values()
                .chain(self.pending_custom_execs.values()),
            tab_id,
        )
    }

    /// Run an allowed page tool now, or after the calls ahead of it.
    /// `decision` is set only when the user approved this very call.
    pub(super) fn submit_tool_call(&mut self, call: PendingApproval, cx: &mut Context<Self>) {
        let tab_id = call.tab_id;
        if !self.tab_runs_tool(tab_id) && !self.queued_calls.waits_on(tab_id) {
            self.start_tool_call(call, cx);
            return;
        }
        let owner = call.turn.and_then(|stamp| self.agents.owner(stamp));
        let call_id = call.call_id.clone();
        let summary = format!("'{}' waits for the running tool", call.tool_name);
        if let Err(call) = self.queued_calls.push(call) {
            call.action.reject(format!(
                "{MAX_WAITING} calls already wait in tab {tab_id}, so '{}' did not run. Wait for their results first.",
                call.tool_name
            ));
            return;
        }
        // Stop and navigation find the turn's calls here, waiting or running.
        if let Some(task) = owner.and_then(|id| self.agents[id].task.as_mut()) {
            task.calls.insert(call_id);
        }
        self.push_trace(tab_id, TraceKind::WaitForTools, summary, None);
        // Nothing may be running if the calls ahead belong to a parked turn.
        self.schedule_queued_calls(cx);
    }

    fn start_tool_call(&mut self, call: PendingApproval, cx: &mut Context<Self>) {
        let PendingApprovalAction::WebMcp { response_tx, .. } = call.action else {
            return;
        };
        self.dispatch_mcp_tool_call(
            call.turn,
            call.call_id,
            call.tab_id,
            call.tool_name,
            call.arguments,
            response_tx,
            cx,
        );
    }

    /// Start waiting calls once the current update ends. Stop and navigation
    /// retire several calls in one update, and none of them may start between.
    pub(super) fn schedule_queued_calls(&self, cx: &mut Context<Self>) {
        if self.queued_calls.0.is_empty() {
            return;
        }
        let app = cx.weak_entity();
        cx.defer(move |cx| {
            let _ = app.update(cx, |app, cx| app.start_queued_calls(cx));
        });
    }

    fn start_queued_calls(&mut self, cx: &mut Context<Self>) {
        while let Some(ix) = self.queued_calls.0.iter().position(|c| self.can_start(c)) {
            let mut call = self.queued_calls.0.remove(ix);
            let problem = if call.action.is_abandoned() {
                Some("The caller stopped waiting")
            } else {
                self.recheck_queued_call(&mut call).err()
            };
            if let Some(reason) = problem {
                self.forget_agent_call(&call.call_id);
                self.retire_decision(&call, "Access or registration changed");
                call.action.reject(reason.into());
            } else {
                self.start_tool_call(call, cx);
            }
            cx.notify();
        }
    }

    /// A turn without a permit keeps its place until it can continue.
    fn can_start(&self, call: &PendingApproval) -> bool {
        if call.action.is_abandoned() {
            return true;
        }
        if self.tab_runs_tool(call.tab_id) || self.custom_tool_settling(call) {
            return false;
        }
        let Some(stamp) = call.turn else { return true };
        self.agents.owner(stamp).is_none_or(|owner| {
            self.agents.scheduler.executing(owner)
                && self.agents[owner]
                    .channel
                    .as_ref()
                    .is_none_or(|ch| !ch.is_parked())
        })
    }

    fn custom_tool_settling(&self, call: &PendingApproval) -> bool {
        matches!(&call.action, PendingApprovalAction::WebMcp { registration, .. }
            if registration.source.is_custom())
            && self
                .expired_custom_execs
                .values()
                .any(|t| *t == call.tab_id)
    }

    /// The running tool, the page or the user may have changed anything.
    fn recheck_queued_call(&self, call: &mut PendingApproval) -> Result<(), &'static str> {
        let tab = self
            .tabs
            .iter()
            .find(|t| t.id == call.tab_id)
            .ok_or(CHANGED)?;
        // The user approved a call on one exact document state. An automatic call
        // may follow a new query or hash, as a call sent now would. Both still
        // need the exact registration, which `still_authorized` checks.
        let approved = call.decision.is_some();
        if !approved {
            call.review.binding = Some(tab.binding_epoch);
        }
        let live = tab.agent_visible()
            && !tab.loading
            && storage::url_matches_approval_scope(&tab.url, &tab.origin, &call.origin)
            && call
                .turn
                .is_none_or(|stamp| self.accepts_command(stamp, call.tab_id));
        if !live || !self.still_authorized(call) {
            return Err(CHANGED);
        }
        if !approved && !self.automatic_now(call) {
            return Err(NEEDS_REVIEW);
        }
        Ok(())
    }

    fn automatic_now(&self, call: &PendingApproval) -> bool {
        let PendingApprovalAction::WebMcp { registration, .. } = &call.action else {
            return false;
        };
        let owner = call.turn.and_then(|stamp| self.agents.owner(stamp));
        self.review(
            owner,
            call.tab_id,
            call.review.area,
            call.review.effect,
            Some(registration),
        )
        .decision
        .automatic()
    }

    fn forget_agent_call(&mut self, call_id: &str) {
        if let Some(owner) = self.agents.call_owner(call_id)
            && let Some(task) = &mut self.agents[owner].task
        {
            task.calls.remove(call_id);
        }
    }

    fn reject_queued_calls(
        &mut self,
        reason: &str,
        matches: impl Fn(&PendingApproval) -> bool,
    ) -> usize {
        let ids = self.queued_calls.reject(reason, matches);
        for id in &ids {
            self.forget_agent_call(id);
        }
        ids.len()
    }

    /// Returns whether this call was still waiting.
    pub(super) fn cancel_queued_call(&mut self, call_id: &str, reason: &str) -> bool {
        self.reject_queued_calls(reason, |c| c.call_id == call_id) > 0
    }

    pub(super) fn cancel_queued_calls_for_tab(&mut self, tab_id: TabId, reason: &str) -> usize {
        self.reject_queued_calls(reason, |c| c.tab_id == tab_id)
    }

    pub(super) fn prune_queued_calls(&mut self) {
        self.reject_queued_calls("The caller stopped waiting", |c| c.action.is_abandoned());
    }

    /// Waiting calls can't start beside the leftovers of a stopped custom tool.
    pub(super) fn limit_settle_wait(&self, tab_id: TabId, request: String, cx: &mut Context<Self>) {
        cx.spawn(async move |this, cx| {
            cx.background_executor().timer(SETTLE_WAIT).await;
            let _ = this.update(cx, |app, cx| {
                if app.expired_custom_execs.contains_key(&request) {
                    app.cancel_queued_calls_for_tab(
                        tab_id,
                        "An earlier custom tool on this tab was stopped but still has pending work. Reload the tab before trying again.",
                    );
                    cx.notify();
                }
            });
        })
        .detach();
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    type Reply = oneshot::Receiver<Result<ToolInvocationResult, String>>;

    fn call(id: &str, tab: u64) -> (PendingApproval, Reply) {
        let (response_tx, rx) = oneshot::channel();
        let registration = serde_json::from_value(serde_json::json!({
            "name":"edit", "description":"test", "source":"imperativeDocument",
            "inputSchema":{"type":"object"}
        }))
        .unwrap();
        let call = PendingApproval {
            revision: 0,
            review: consent::Review::fixture(),
            decision: None,
            turn: None,
            call_id: id.into(),
            tab_id: TabId(tab),
            tool_name: "edit".into(),
            origin: "https://example.test".into(),
            arguments: serde_json::json!({}),
            favorites_preview: None,
            action: PendingApprovalAction::WebMcp {
                registration,
                response_tx,
            },
        };
        (call, rx)
    }

    fn ids(queue: &CallQueue) -> Vec<&str> {
        queue.0.iter().map(|c| c.call_id.as_str()).collect()
    }

    #[::core::prelude::v1::test]
    fn waiting_calls_keep_their_order_and_each_tab_has_its_own_limit() {
        let mut queue = CallQueue::default();
        let mut replies = Vec::new();
        for n in 0..MAX_WAITING {
            let (call, rx) = call(&format!("a{n}"), 1);
            assert!(queue.push(call).is_ok());
            replies.push(rx);
        }
        let (extra, _rx) = call("extra", 1);
        assert_eq!(queue.push(extra).err().unwrap().call_id, "extra");
        let (other, _rx) = call("other", 2);
        assert!(queue.push(other).is_ok());
        assert!(queue.waits_on(TabId(1)) && queue.waits_on(TabId(2)));
        assert!(!queue.waits_on(TabId(3)));
        let expected: Vec<_> = (0..MAX_WAITING)
            .map(|n| format!("a{n}"))
            .chain(["other".into()])
            .collect();
        assert_eq!(ids(&queue), expected);
    }

    #[::core::prelude::v1::test]
    fn navigation_and_cancel_answer_only_the_retired_calls() {
        let mut queue = CallQueue::default();
        let mut replies = Vec::new();
        for (id, tab) in [("one", 1), ("two", 1), ("other", 2), ("last", 2)] {
            let (call, rx) = call(id, tab);
            assert!(queue.push(call).is_ok());
            replies.push(rx);
        }
        assert_eq!(
            queue.reject("navigated", |c| c.tab_id == TabId(1)),
            ["one", "two"]
        );
        for rx in &mut replies[..2] {
            let error = rx.try_recv().unwrap().unwrap_err();
            assert!(error.contains("navigated") && error.contains("did not run"));
        }
        assert_eq!(ids(&queue), ["other", "last"]);
        assert!(replies[2].try_recv().is_err());
        assert_eq!(
            queue.reject("cancelled", |c| c.call_id == "other"),
            ["other"]
        );
        // A caller that timed out must not run its call later.
        drop(replies.pop());
        assert_eq!(queue.reject("gone", |c| c.action.is_abandoned()), ["last"]);
        assert!(queue.0.is_empty());
    }

    #[::core::prelude::v1::test]
    fn a_changed_favorites_list_withdraws_an_approved_waiting_change() {
        let mut queue = CallQueue::default();
        let (mut first, mut result) = call("first", 1);
        first.favorites_preview = Some("Delete 2 favorites".into());
        let (second, _rx) = call("second", 1);
        assert!(queue.push(first).is_ok() && queue.push(second).is_ok());
        queue.cancel_stale_favorites();
        assert!(result.try_recv().unwrap().is_err());
        assert_eq!(ids(&queue), ["second"]);
    }
}
