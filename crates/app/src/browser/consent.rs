//! Native authorization coordinator. The turn gate, scheduler, and resource
//! implementations own capabilities. Nothing in this module creates one.
use super::*;
mod badge;
mod cards;
mod manager;
use crate::permissions::{
    Access, Actor, Area, Caller, Decision, Effect, Lease, Lifetime, Mode, Policy, Request, Rule,
    Site, TrustLevel, yolo_tool,
};
use std::collections::VecDeque;
use webmcp_protocol::permissions::{application_scope, origin_scope};

#[derive(Default)]
pub(super) struct Centre {
    pub badge: badge::Cache,
    pub leases: Vec<Lease>,
    pub expanded: HashSet<String>,
    pub preview_pages: HashMap<String, usize>,
    pub manager: Option<manager::Panel>,
    pub trigger: Option<FocusHandle>,
    pub review_entry: Option<FocusHandle>,
}

#[derive(Default)]
pub(super) struct Conversation {
    pub id: Uuid,
    pub mode: Option<Mode>,
    pub log: Decisions,
}

impl Conversation {
    pub fn fresh() -> Self {
        Self {
            id: Uuid::new_v4(),
            ..Default::default()
        }
    }
}

/// A short, memory-only explanation of the latest task. Never include a path,
/// URL, argument, prompt, provider title, tool summary or result in this list.
#[derive(Default)]
pub(super) struct Decisions {
    task: Option<Uuid>,
    pub calls: usize,
    pub automatic: usize,
    pub cards: usize,
    pub blocked: usize,
    pub providers: usize,
    pub handoffs: usize,
    pub recent: VecDeque<Explanation>,
}

pub(super) struct Explanation {
    key: Option<Uuid>,
    label: String,
    decision: Decision,
    answer: Option<&'static str>,
}

impl Decisions {
    pub(super) fn start(&mut self, turn: Uuid) {
        *self = Self {
            task: Some(turn),
            ..Self::default()
        };
    }

    pub(super) fn expire(&mut self, id: Uuid) {
        if self
            .recent
            .iter()
            .any(|e| e.key == Some(id) && !e.decision.blocked())
        {
            self.retire(id, "Provider approval timed out");
        }
    }

    fn record(
        &mut self,
        task: Option<Uuid>,
        area: Area,
        decision: Decision,
        key: Option<Uuid>,
        name: Option<&str>,
    ) {
        if self.task != task {
            *self = Self {
                task,
                ..Self::default()
            };
        }
        let label = match area {
            Area::Website => "Website",
            Area::Canvas => "Canvas",
            Area::Browser => "Browser",
            Area::Navigation => "Navigation",
            Area::Workspace => "Workspace",
            Area::Clipboard => "Clipboard",
            Area::Document => "Document",
            Area::Artifact => "Generated file",
            Area::Privileged => "Browser settings",
            Area::Provider => "Provider",
        };
        if area == Area::Provider {
            self.providers += 1;
            self.handoffs += decision.automatic() as usize;
            // A private handoff is transport, not a second operation. Count
            // these separately instead of duplicating every line of activity.
            if decision.automatic() {
                return;
            }
        } else {
            self.calls += 1;
            self.automatic += decision.automatic() as usize;
        }
        self.cards += (!decision.automatic() && !decision.blocked()) as usize;
        self.blocked += decision.blocked() as usize;
        let label = match name.filter(|s| {
            !s.is_empty()
                && s.len() <= 60
                && s.bytes()
                    .all(|b| b.is_ascii_alphanumeric() || matches!(b, b'_' | b'.' | b'-'))
        }) {
            Some(name) => format!("{label} · {name}"),
            None => label.into(),
        };
        self.recent.push_front(Explanation {
            key,
            label,
            decision,
            answer: None,
        });
        self.recent.truncate(20);
    }

    pub(super) fn answer(&mut self, key: Uuid, label: &'static str) {
        if let Some(item) = self.recent.iter_mut().find(|row| row.key == Some(key)) {
            item.answer = Some(label);
        }
    }

    fn retire(&mut self, key: Uuid, why: &'static str) {
        self.blocked += 1;
        if let Some(item) = self.recent.iter_mut().find(|row| row.key == Some(key)) {
            item.decision = Decision::Deny(why);
            item.answer = None;
        }
    }
}

#[derive(Clone, Copy, PartialEq, Eq)]
pub(super) enum Choice {
    Deny,
    Once,
    Remember {
        access: Access,
        lifetime: Lifetime,
        one_tool: bool,
    },
}
impl Choice {
    pub fn approved(self) -> bool {
        !matches!(
            self,
            Self::Deny
                | Self::Remember {
                    access: Access::Block,
                    ..
                }
        )
    }
}

/// The call itself, including its validated arguments, stays on PendingApproval.
/// Decision callbacks can only select a disposition for that immutable object.
#[derive(Clone, Copy)]
pub(super) struct Review {
    pub caller: Option<Caller>,
    pub binding: Option<Uuid>,
    pub area: Area,
    pub effect: Effect,
    pub decision: Decision,
    pub sensitive: bool,
}

impl Review {
    pub fn reusable(self) -> bool {
        self.area == Area::Website
            && !self.sensitive
            && self.caller.is_some()
            && matches!(self.effect, Effect::Read | Effect::Edit)
            && matches!(self.decision, Decision::Ask(_))
    }
    #[cfg(test)]
    pub fn fixture() -> Self {
        Self {
            caller: None,
            binding: None,
            area: Area::Website,
            effect: Effect::Destructive,
            decision: Decision::Confirm("Test"),
            sensitive: false,
        }
    }
}

impl TabState {
    pub(super) fn permission_site(&self) -> Site<'_> {
        Site {
            current: &self.url,
            committed: self.committed_url.as_deref(),
        }
    }
}

impl BrowserApp {
    pub(super) fn caller(&self, owner: TabId) -> Caller {
        let session = &self.agents[owner];
        let generation = match session.kind {
            AgentKind::DirectApi => Some(self.settings.direct_generation),
            AgentKind::CustomAcp => Some(self.settings.custom_generation),
            _ => None,
        };
        let actor = Actor {
            kind: session.kind,
            generation: if session.task.is_some() {
                session.provider_generation
            } else {
                generation
            },
        };
        Caller {
            actor,
            owner,
            conversation: session.consent.id,
            task: session.task.as_ref().map(|t| t.turn),
        }
    }

    pub(super) fn permission_policy(&self, owner: Option<TabId>) -> Policy<'_> {
        let profile = &self.settings.permissions;
        let mode = owner
            .and_then(|id| self.agents.sessions.get(&id))
            .and_then(|s| {
                s.consent
                    .mode
                    .or_else(|| profile.agents.get(&s.kind).copied())
            })
            .unwrap_or(profile.mode);
        Policy {
            mode,
            profile,
            leases: &self.centre.leases,
            denied: &self.settings.denied_origins,
        }
    }

    /// Applying a block to targeted calls must also remove that page from
    /// aggregate discovery, attached-page context and connected views.
    pub(super) fn metadata_visible(&self, owner: Option<TabId>, tab: &TabState) -> bool {
        !self.settings.load_failed
            && self.permission_policy(owner).metadata_visible(
                owner.map(|o| self.caller(o)),
                tab.permission_site(),
                tab.binding_epoch,
            )
    }

    pub(super) fn record_decision(&mut self, owner: Option<TabId>, area: Area, decision: Decision) {
        self.record_operation(owner, area, decision, None, None);
    }

    pub(super) fn record_operation(
        &mut self,
        owner: Option<TabId>,
        area: Area,
        decision: Decision,
        key: Option<Uuid>,
        tool: Option<&str>,
    ) {
        if let Some(session) = owner.and_then(|id| self.agents.sessions.get_mut(&id)) {
            let turn = session.task.as_ref().map(|t| t.turn);
            let name = tool.filter(|_| {
                !session.local.sensitive && matches!(area, Area::Website | Area::Browser)
            });
            session.consent.log.record(turn, area, decision, key, name);
        }
    }

    fn review_history(&mut self, req: &PendingApproval) -> Option<(&mut Decisions, Uuid)> {
        let caller = req.review.caller?;
        let s = self.agents.sessions.get_mut(&caller.owner)?;
        if caller.conversation != s.consent.id || caller.task != s.consent.log.task {
            return None;
        }
        Some((&mut s.consent.log, req.call_id.parse().ok()?))
    }

    pub(super) fn retire_decision(&mut self, req: &PendingApproval, why: &'static str) {
        if let Some((log, key)) = self.review_history(req) {
            log.retire(key, why);
        }
    }

    pub(super) fn record_choice(&mut self, req: &PendingApproval, choice: Choice) {
        if let Some((log, key)) = self.review_history(req) {
            let label = match choice {
                Choice::Deny => "Declined",
                Choice::Once => "Allowed once",
                Choice::Remember {
                    access: Access::Yolo,
                    ..
                } => "YOLO for this app and chat",
                Choice::Remember {
                    access: Access::Block,
                    ..
                } => "Blocked by you",
                Choice::Remember {
                    lifetime: Lifetime::Task,
                    ..
                } => "Allowed for task",
                Choice::Remember {
                    lifetime: Lifetime::Conversation,
                    ..
                } => "Allowed for chat",
                Choice::Remember {
                    lifetime: Lifetime::Session,
                    ..
                } => "Allowed for session",
                Choice::Remember {
                    lifetime: Lifetime::Profile,
                    ..
                } => "Saved by you",
            };
            log.answer(key, label);
        }
    }

    /// Keep a deliberately narrower custom pack scope when possible. A broad
    /// legacy pack cannot make a different hosted project the same task.
    pub(super) fn agent_site_scope(&self, tab: &TabState) -> String {
        let scope = self.tab_site_scope(tab);
        if let Some(app) = application_scope(&tab.url)
            && !webmcp_protocol::permissions::scope_matches(&app, &scope)
        {
            return app;
        }
        scope
    }

    pub(super) fn review(
        &self,
        owner: Option<TabId>,
        tab_id: TabId,
        area: Area,
        effect: Effect,
        tool: Option<&ToolDescriptor>,
    ) -> Review {
        let target = self.tabs.iter().find(|t| t.id == tab_id);
        let caller = owner.map(|o| self.caller(o));
        let mut r = Request::new(caller, area, effect);
        r.site = target.map(TabState::permission_site);
        r.binding = target.map(|t| t.binding_epoch);
        r.registration = tool;
        r.sensitive = owner.is_some_and(|o| self.agents[o].local.sensitive);
        if self.settings.load_failed {
            // The profile may contain explicit blocks. Do not lose their
            // protection by silently falling back to default read access.
            r.restriction = Some(Decision::Unavailable(
                "Profile permissions could not be loaded",
            ));
        } else if tab_id != TabId(0) && target.is_none_or(|t| !t.agent_visible() || t.loading) {
            r.restriction = Some(Decision::Unavailable("Tab access changed"));
        } else if area == Area::Website
            && target.is_some_and(|tab| {
                self.is_favorites_tab(tab) || webview_host::canvas::is_canvas(&tab.url)
            })
            && effect != Effect::Read
        {
            r.restriction = Some(Decision::Confirm("Built-in application change"));
        }
        let decision = self.permission_policy(owner).decide(r);
        Review {
            caller,
            binding: target.map(|t| t.binding_epoch),
            area,
            effect,
            decision,
            sensitive: r.sensitive,
        }
    }

    /// A handoff answers one provider request. It cannot consume, create or
    /// defer a website grant. The hub will evaluate the actual MCP payload.
    pub(super) fn provider_review(
        &mut self,
        owner: TabId,
        request: Box<agent_host::ProviderPermission>,
        reply: oneshot::Sender<agent_host::PermissionReply>,
    ) {
        let s = &self.agents[owner];
        if !s.task.as_ref().is_some_and(|t| t.paused.is_none())
            || reply.is_closed()
            || s.kind != request.provider
        {
            return;
        }
        let verified = request.handoff_tool().is_some_and(|name| {
            s.kind == AgentKind::Antigravity
                && request.can_allow_once()
                && s.channel.as_ref().is_some_and(|ch| {
                    ch.hub()
                        .list_effective_tools()
                        .iter()
                        .filter(|t| t.name == name)
                        .count()
                        == 1
                })
        });
        if verified {
            if reply.send(request.allow_once()).is_ok() {
                self.record_decision(
                    Some(owner),
                    Area::Provider,
                    Decision::Allow("Forwarded to private Ternlet tools"),
                );
            }
            return;
        }
        let r = Request::new(
            Some(self.caller(owner)),
            Area::Provider,
            Effect::Mandatory("Independent provider permission"),
        );
        let decision = self.permission_policy(Some(owner)).decide(r);
        let id = request.id();
        self.record_operation(Some(owner), Area::Provider, decision, Some(id), None);
        self.agents[owner].permissions.push(sessions::Permission {
            id,
            answer: None,
            decision,
            area: Area::Provider,
            title: request.title.clone(),
            reply: sessions::Reply::Provider { request, reply },
        });
        self.request_attention(owner);
    }

    pub(super) fn permission_save_warning(&mut self, temporary: bool, cx: &mut Context<Self>) {
        self.set_status_toast(
            if temporary {
                "Could not save this restriction. It applies only until you restart Ternlet."
            } else {
                "Could not save the permission. Access has not changed."
            },
            true,
            cx,
        );
    }

    fn store_rule(
        &mut self,
        rule: Rule,
        owner: Caller,
        lifetime: Lifetime,
        binding: Option<Uuid>,
    ) -> bool {
        if rule.access.live_only() && (lifetime != Lifetime::Conversation || binding.is_none()) {
            return false;
        }
        let same = |other: &Rule| {
            rule.actor == other.actor
                && rule.scope == other.scope
                && rule.tool == other.tool
                && rule.access == other.access
        };
        match lifetime {
            Lifetime::Profile => {
                let blocking = rule.access == Access::Block;
                let previous = self.settings.permissions.rules.clone();
                self.settings.permissions.rules.retain(|other| !same(other));
                self.settings.permissions.rules.push(rule);
                if !self.save_settings() {
                    if !blocking {
                        self.settings.permissions.rules = previous;
                    }
                    return false;
                }
            }
            _ => {
                self.centre.leases.retain(|l| {
                    !(same(&l.rule) && lifetime == l.lifetime && l.applies_to(owner, binding))
                });
                self.centre.leases.push(Lease {
                    owner,
                    lifetime,
                    rule,
                    binding: if lifetime == Lifetime::Session {
                        None
                    } else {
                        binding
                    },
                });
            }
        }
        true
    }

    fn can_automate(&self, who: Caller, tab: &TabState) -> bool {
        who.actor.identified()
            && !self.is_favorites_tab(tab)
            && !webview_host::canvas::is_canvas(&tab.url)
            && tab.permission_site().key().is_some()
            && tab.tools.iter().any(yolo_tool)
    }

    fn live_choice_available(&self, req: &PendingApproval, tab: &TabState) -> bool {
        req.review.area == Area::Website
            && !matches!(req.review.effect, Effect::Mandatory(_))
            && req
                .review
                .caller
                .is_some_and(|who| self.can_automate(who, tab))
            && matches!(&req.action, PendingApprovalAction::WebMcp { registration, .. } if yolo_tool(registration))
    }

    pub(super) fn remember_choice(
        &mut self,
        req: &PendingApproval,
        choice: Choice,
        cx: &mut Context<Self>,
    ) -> bool {
        let Choice::Remember {
            access,
            lifetime,
            one_tool,
        } = choice
        else {
            return true;
        };
        let Some(who) = req.review.caller else {
            return false;
        };
        let Some(tab) = self.tabs.iter().find(|t| t.id == req.tab_id) else {
            return false;
        };
        let PendingApprovalAction::WebMcp { registration, .. } = &req.action else {
            return false;
        };
        let eligible = match access {
            Access::Block => true,
            Access::Yolo => !one_tool && self.live_choice_available(req, tab),
            Access::Share(effect) => {
                one_tool
                    && self.permission_policy(Some(who.owner)).mode != Mode::Ask
                    && req.review.sensitive
                    && effect == req.review.effect
                    && effect.can_share()
                    && self.live_choice_available(req, tab)
            }
            _ => req.review.reusable() && self.permission_policy(Some(who.owner)).mode != Mode::Ask,
        };
        if !eligible
            || !tab.tools.contains(registration)
            || self.caller(who.owner) != who
            || tab.binding_epoch != req.review.binding.unwrap_or_default()
            || tab.loading
        {
            return false;
        }
        let site = tab.permission_site();
        let Some(scope) = site.key() else {
            return false;
        };
        let Some(rule) = Rule::capture(
            who.actor,
            site,
            &scope,
            access,
            one_tool.then_some(&req.tool_name),
            &tab.tools,
        ) else {
            return false;
        };
        if self.store_rule(rule, who, lifetime, req.review.binding) {
            if access == Access::Yolo && self.permission_policy(Some(who.owner)).mode == Mode::Ask {
                self.agents[who.owner].consent.mode = Some(Mode::Balanced);
            }
            return true;
        }
        self.permission_save_warning(access == Access::Block, cx);
        // A failed write never creates a grant. A block still has immediate
        // effect, including on any other pending requests for this scope.
        access == Access::Block
    }
}

impl PendingApprovalAction {
    pub(super) fn reject(self, error: String) {
        match self {
            Self::Browser(cmd) => match *cmd {
                McpCommand::ReviewRead { response_tx, .. } => {
                    let _ = response_tx.send(Err(error));
                }
                McpCommand::Navigate { response_tx, .. }
                | McpCommand::SwitchTab { response_tx, .. } => {
                    let _ = response_tx.send(Err(error));
                }
                _ => {}
            },
            Self::WebMcp { response_tx, .. } => {
                let _ = response_tx.send(Err(error));
            }
            Self::Cdp { response_tx, .. }
            | Self::SaveCustomTools { response_tx, .. }
            | Self::DeleteCustomTools { response_tx, .. }
            | Self::SkillUpdate { response_tx, .. } => {
                let _ = response_tx.send(Err(error));
            }
        }
    }
}

impl BrowserApp {
    pub(super) fn navigation_review(
        &self,
        owner: Option<TabId>,
        tab_id: TabId,
        url: &str,
    ) -> Review {
        let mut review = self.review(owner, tab_id, Area::Navigation, Effect::Edit, None);
        if !review.decision.blocked() {
            if origin_scope(url).is_none() {
                review.decision =
                    Decision::Deny("Only HTTP and HTTPS destinations are available to agents");
            } else {
                let mut r = Request::new(review.caller, Area::Navigation, Effect::Edit);
                r.site = Some(Site {
                    current: url,
                    committed: Some(url),
                });
                r.sensitive = review.sensitive;
                review.decision = self.permission_policy(owner).decide(r);
            }
        }
        review
    }

    pub(super) fn review_browser(
        &mut self,
        turn: Option<mcp_hub::TurnStamp>,
        review: Review,
        tab_id: TabId,
        tool_name: String,
        cmd: McpCommand,
        cx: &mut Context<Self>,
    ) {
        let arguments = match &cmd {
            McpCommand::Navigate { url, .. } => serde_json::json!({"destination":url}),
            McpCommand::ReviewRead { arguments, .. } => arguments.clone(),
            _ => serde_json::json!({}),
        };
        let origin = self
            .tabs
            .iter()
            .find(|t| t.id == tab_id)
            .map_or_else(String::new, |t| t.origin.clone());
        self.queue_review(
            PendingApproval {
                review,
                turn,
                decision: None,
                revision: self.tool_versions.revision(),
                call_id: Uuid::new_v4().to_string(),
                tab_id,
                tool_name,
                origin,
                arguments,
                favorites_preview: None,
                action: PendingApprovalAction::Browser(Box::new(cmd)),
            },
            cx,
        );
    }

    pub(super) fn queue_review(&mut self, req: PendingApproval, cx: &mut Context<Self>) {
        if req.action.is_abandoned() {
            return;
        }
        let owner = req.review.caller.map(|c| c.owner);
        let decision = req.review.decision;
        self.record_operation(
            owner,
            req.review.area,
            decision,
            req.call_id.parse().ok(),
            Some(&req.tool_name),
        );
        self.push_trace(
            req.tab_id,
            TraceKind::UserInteraction,
            format!("{} · {}", decision.label(), decision.reason()),
            None,
        );
        if decision.blocked() {
            req.action.reject(decision.reason().into());
        } else {
            let attention = owner.unwrap_or(if req.tab_id == TabId(0) {
                self.active_tab_id
            } else {
                req.tab_id
            });
            self.pending_approvals.push(req);
            self.request_attention(attention);
        }
        cx.notify();
    }

    pub(super) fn still_authorized(&self, req: &PendingApproval) -> bool {
        let owner = req.turn.and_then(|stamp| self.agents.owner(stamp));
        if req.review.caller != owner.map(|o| self.caller(o))
            || req.review.binding
                != self
                    .tabs
                    .iter()
                    .find(|t| t.id == req.tab_id)
                    .map(|t| t.binding_epoch)
        {
            return false;
        }
        let review = match &req.action {
            PendingApprovalAction::Browser(cmd) if matches!(**cmd, McpCommand::Navigate { .. }) => {
                self.navigation_review(
                    owner,
                    req.tab_id,
                    req.arguments["destination"].as_str().unwrap_or(""),
                )
            }
            PendingApprovalAction::WebMcp { registration, .. } => {
                if !self
                    .tabs
                    .iter()
                    .any(|t| t.id == req.tab_id && t.tools.contains(registration))
                {
                    return false;
                }
                self.review(
                    owner,
                    req.tab_id,
                    req.review.area,
                    req.review.effect,
                    Some(registration),
                )
            }
            _ => self.review(owner, req.tab_id, req.review.area, req.review.effect, None),
        };
        if review.sensitive
            && matches!(req.action, PendingApprovalAction::Cdp { .. })
            && mcp_hub::page_observes_arguments(&req.tool_name, &req.arguments)
        {
            return false;
        }
        !review.decision.blocked()
            && (req.review.sensitive
                || !review.sensitive
                || !matches!(review.area, Area::Website | Area::Navigation))
    }
}

impl BrowserApp {
    /// Called on revocation and new blocks, including already-answered cards
    /// that are still waiting for a scheduler slot.
    pub(super) fn invalidate_reviews(&mut self) {
        let mut keep = Vec::new();
        for r in std::mem::take(&mut self.pending_approvals) {
            if self.still_authorized(&r) {
                keep.push(r);
            } else {
                self.retire_decision(&r, "Permission changed before execution");
                r.action.reject("Access changed before approval.".into());
            }
        }
        self.pending_approvals = keep;
        self.sync_taskbar_attention(false);
        self.sync_mcp_hub();
    }
}

#[cfg(test)]
mod tests {
    use super::{Area, Decision, Decisions, Uuid};

    #[test]
    fn activity_belongs_to_one_turn_and_only_the_expired_question_is_retired() {
        let turn = Uuid::new_v4();
        let card = Uuid::new_v4();
        let other = Uuid::new_v4();
        let mut log = Decisions::default();
        log.start(turn);
        log.record(
            Some(turn),
            Area::Website,
            Decision::Allow("Read"),
            None,
            Some("https://example.test/secret?oauth=secret"),
        );
        log.record(
            Some(turn),
            Area::Provider,
            Decision::Allow("Forwarded"),
            None,
            None,
        );
        for id in [card, other] {
            log.record(
                Some(turn),
                Area::Provider,
                Decision::Confirm("Provider permission"),
                Some(id),
                None,
            );
        }
        assert_eq!(
            (
                log.calls,
                log.automatic,
                log.providers,
                log.handoffs,
                log.cards
            ),
            (1, 1, 3, 1, 2)
        );
        log.expire(card);
        log.expire(card);
        assert_eq!(log.blocked, 1);
        assert!(log.recent[1].decision.blocked());
        assert!(!log.recent[0].decision.blocked());
        assert!(!log.recent.iter().any(|e| e.label.contains("secret")));
        log.start(Uuid::new_v4());
        log.expire(other);
        assert!(log.recent.is_empty());
        assert_eq!(
            (log.calls, log.providers, log.blocked, log.cards),
            (0, 0, 0, 0)
        );
    }
}
