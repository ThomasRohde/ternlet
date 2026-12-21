//! Policy for automatic operation within a capability that the execution
//! boundary has already established. No secrets, tool arguments or consent
//! tokens are persisted. An Allow decision is never an execution credential.
mod effects;
pub use effects::{classify, declared_effect};
pub(crate) use effects::{read_script, read_script_call};

use agent_host::AgentKind;
use serde::{Deserialize, Serialize};
use std::collections::{BTreeMap, BTreeSet, HashMap};
use uuid::Uuid;
use webmcp_protocol::{TabId, ToolDescriptor, permissions::*};

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub enum Mode {
    Ask,
    #[default]
    Balanced,
    Trusted,
    Custom,
}

impl Mode {
    #[cfg(test)]
    pub const ALL: [Self; 4] = [Self::Ask, Self::Balanced, Self::Trusted, Self::Custom];
    pub fn label(self) -> &'static str {
        TrustLevel::current(self, false).label()
    }
}

/// One user-facing choice for the agent and installed site extensions.
/// Legacy profiles retain their exact rules. YOLO is always a live grant.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum TrustLevel {
    DoNotTrust,
    Balanced,
    Yolo,
}

impl TrustLevel {
    pub const ALL: [Self; 3] = [Self::DoNotTrust, Self::Balanced, Self::Yolo];
    pub fn current(mode: Mode, yolo: bool) -> Self {
        match mode {
            Mode::Ask => Self::DoNotTrust,
            _ if yolo => Self::Yolo,
            _ => Self::Balanced,
        }
    }
    pub fn label(self) -> &'static str {
        match self {
            Self::DoNotTrust => "Do not trust",
            Self::Balanced => "Balanced",
            Self::Yolo => "YOLO",
        }
    }
}

#[derive(Clone, Copy, Debug, Serialize, Deserialize, PartialEq, Eq)]
#[serde(default, rename_all = "camelCase")]
pub struct Categories {
    pub browser_reads: bool,
    pub site_reads: bool,
    pub local_reads: bool,
    pub trusted_edits: bool,
    pub workspace_edits: bool,
    pub artifacts: bool,
}

impl Default for Categories {
    fn default() -> Self {
        Self {
            browser_reads: true,
            site_reads: true,
            local_reads: true,
            trusted_edits: false,
            workspace_edits: false,
            artifacts: true,
        }
    }
}

#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default, rename_all = "camelCase")]
pub struct Profile {
    pub mode: Mode,
    pub agents: HashMap<AgentKind, Mode>,
    pub custom: Categories,
    pub rules: Vec<Rule>,
    /// Origin and application restrictions covering agents, public MCP and
    /// Canvas. Kept apart from legacy case-insensitive restrictions.
    pub blocked_sites: BTreeSet<String>,
    /// Independent of agents. A connected Canvas view still needs its own
    /// document grant and exact binding before using any of these definitions.
    pub canvas_sites: BTreeMap<String, BTreeMap<String, String>>,
}

/// Configurable recipients also need their opaque profile revision. A model
/// endpoint, key or executable path must never be embedded in the rule.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct Actor {
    pub kind: AgentKind,
    pub generation: Option<Uuid>,
}

impl Actor {
    pub fn identified(self) -> bool {
        !matches!(self.kind, AgentKind::DirectApi | AgentKind::CustomAcp)
            || self.generation.is_some()
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Caller {
    pub actor: Actor,
    pub owner: TabId,
    /// Never restored, even when resuming the same transcript.
    pub conversation: Uuid,
    pub task: Option<Uuid>,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Lifetime {
    Task,
    Conversation,
    Session,
    Profile,
}

impl Lifetime {
    pub fn label(self) -> &'static str {
        match self {
            Self::Task => "This task",
            Self::Conversation => "This conversation",
            Self::Session => "Browser session",
            Self::Profile => "Saved",
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub enum Access {
    Reads,
    Edits,
    Trust,
    Block,
    // Outgoing local data and broad automation need a live conversation.
    // Neither can be restored or imported from a settings file.
    #[serde(skip)]
    Share(Effect),
    #[serde(skip)]
    Yolo,
}

impl Access {
    pub fn label(self) -> &'static str {
        match self {
            Self::Reads => "Reads",
            Self::Edits => "Ordinary edits",
            Self::Trust => "Trusted app",
            Self::Block => "Blocked",
            Self::Share(Effect::Read) => "Share arguments for reads",
            Self::Share(Effect::Edit) => "Share arguments for edits",
            Self::Share(_) => "Share arguments for uncertain actions",
            Self::Yolo => "YOLO",
        }
    }

    pub fn live_only(self) -> bool {
        matches!(self, Self::Share(_) | Self::Yolo)
    }
}

pub fn chat_tool(tool: &ToolDescriptor) -> bool {
    !tool.source.is_custom()
        && !tool.auto_submit
        && !matches!(tool.source, webmcp_protocol::ToolSource::DeclarativeForm)
}

pub fn yolo_tool(tool: &ToolDescriptor) -> bool {
    chat_tool(tool) || read_script(tool)
}

pub fn website_effect(tool: &ToolDescriptor, args: &serde_json::Value) -> Effect {
    if read_script_call(tool, args) {
        Effect::ScriptRead
    } else {
        classify(tool, args)
    }
}

/// A block follows a name even if the page re-registers it. A positive
/// rule covers only the definitions that were visible when it was given.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Rule {
    pub id: Uuid,
    pub actor: Actor,
    pub scope: String,
    pub tool: Option<String>,
    pub access: Access,
    pub definitions: BTreeMap<String, String>,
}

pub fn signature(tool: &ToolDescriptor) -> String {
    if tool.source.is_custom() {
        // Only the native cache constructs this variant, with the code digest.
        tool.registration_id.clone()
    } else {
        tool_identity(tool, None)
    }
}

impl Rule {
    pub fn capture(
        actor: Actor,
        site: Site<'_>,
        scope: &str,
        access: Access,
        tool: Option<&str>,
        registered: &[ToolDescriptor],
    ) -> Option<Self> {
        let scope = normalize_scope(scope)?;
        if !actor.identified() || !site.includes(&scope) {
            return None;
        }
        let definitions: BTreeMap<_, _> = registered
            .iter()
            .filter(|t| tool.is_none_or(|name| name == t.name) && access != Access::Block)
            .filter(|t| match access {
                Access::Yolo => yolo_tool(t),
                Access::Share(_) => chat_tool(t),
                _ => true,
            })
            .map(|t| (t.name.clone(), signature(t)))
            .collect();
        if access != Access::Block && definitions.is_empty() {
            return None;
        }
        Some(Self {
            id: Uuid::new_v4(),
            actor,
            scope,
            tool: tool.map(str::to_owned),
            access,
            definitions,
        })
    }

    pub fn targets(&self, actor: Actor, site: Site<'_>, tool: Option<&str>) -> bool {
        self.actor == actor
            && self.tool.as_deref().is_none_or(|name| Some(name) == tool)
            && if self.access == Access::Block {
                site.blocked_by(&self.scope)
            } else {
                actor.identified() && site.includes(&self.scope)
            }
    }

    pub fn covers(&self, tool: &ToolDescriptor) -> bool {
        self.definitions
            .get(&tool.name)
            .is_some_and(|id| !id.is_empty() && *id == signature(tool))
    }
}

/// Live leases deliberately have no Serialize implementation.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Lease {
    pub rule: Rule,
    pub owner: Caller,
    pub lifetime: Lifetime,
    /// Tab-specific registration set. Task and chat choices apply only to
    /// the live target that produced the card, even across a shared origin.
    pub binding: Option<Uuid>,
}

impl Lease {
    pub fn applies_to(&self, caller: Caller, target: Option<Uuid>) -> bool {
        self.applies(caller)
            && (self.lifetime == Lifetime::Session
                || (self.binding.is_some() && self.binding == target))
    }

    pub fn applies(&self, caller: Caller) -> bool {
        if self.owner.actor != caller.actor {
            return false;
        }
        let same =
            self.owner.owner == caller.owner && self.owner.conversation == caller.conversation;
        match self.lifetime {
            Lifetime::Task => same && caller.task.is_some() && self.owner.task == caller.task,
            Lifetime::Conversation => same,
            Lifetime::Session => true,
            Lifetime::Profile => false,
        }
    }
}

#[derive(Clone, Copy, Debug)]
pub struct Site<'a> {
    pub current: &'a str,
    pub committed: Option<&'a str>,
}

impl Site<'_> {
    pub fn key(self) -> Option<String> {
        let scope = application_scope(self.current)?;
        self.includes(&scope).then_some(scope)
    }

    pub fn includes(self, scope: &str) -> bool {
        self.committed.is_some_and(|url| {
            same_application(url, self.current)
                && scope_matches(scope, url)
                && scope_matches(scope, self.current)
        })
    }

    /// Optional user-selected scope, one level below the default. Do not
    /// copy queries, fragments, account references or opaque path data into
    /// rules. The committed page must have been in this directory as well.
    pub fn directory(self) -> Option<String> {
        let base = self.key()?;
        let current = normalize_scope(self.current.split(['?', '#']).next()?)?;
        let segment = current
            .strip_prefix(&base)?
            .strip_prefix('/')?
            .split('/')
            .next()?;
        if segment.is_empty()
            || segment.len() > 40
            || !segment.starts_with(|c: char| c.is_ascii_alphabetic())
            || !segment
                .bytes()
                .all(|b| b.is_ascii_alphanumeric() || matches!(b, b'-' | b'_'))
        {
            return None;
        }
        let key = format!("{base}/{segment}");
        self.includes(&key).then_some(key)
    }

    pub fn blocked_by(self, scope: &str) -> bool {
        [Some(self.current), self.committed]
            .into_iter()
            .flatten()
            .any(|url| denial_matches(scope, url))
    }

    pub fn legacy_blocked_by(self, scope: &str) -> bool {
        self.blocked_by(scope)
            || [Some(self.current), self.committed]
                .into_iter()
                .flatten()
                .any(|url| {
                    let old = scope.to_ascii_lowercase();
                    scope_matches(&old, &url.to_ascii_lowercase())
                        || crate::storage::default_site_scope_from_url(url)
                            .eq_ignore_ascii_case(scope)
                })
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Area {
    Browser,
    Website,
    Canvas,
    Workspace,
    Artifact,
    Document,
    Clipboard,
    Provider,
    Navigation,
    Privileged,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Effect {
    Read,
    ScriptRead,
    Edit,
    Destructive,
    External,
    Uncertain,
    Mandatory(&'static str),
}

impl Effect {
    pub fn can_share(self) -> bool {
        matches!(self, Self::Read | Self::Edit | Self::Uncertain)
    }

    pub fn label(self) -> &'static str {
        match self {
            Self::Read => "Read",
            Self::ScriptRead => "Runs saved JavaScript",
            Self::Edit => "Change",
            Self::Destructive => "Potentially destructive",
            Self::External => "May send data or affect another service",
            Self::Uncertain => "Effect uncertain",
            Self::Mandatory(why) => why,
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Decision {
    Allow(&'static str),
    Ask(&'static str),
    Confirm(&'static str),
    Deny(&'static str),
    Unavailable(&'static str),
}

impl Decision {
    pub fn automatic(self) -> bool {
        matches!(self, Self::Allow(_))
    }
    pub fn blocked(self) -> bool {
        matches!(self, Self::Deny(_) | Self::Unavailable(_))
    }
    pub fn reason(self) -> &'static str {
        match self {
            Self::Allow(s)
            | Self::Ask(s)
            | Self::Confirm(s)
            | Self::Deny(s)
            | Self::Unavailable(s) => s,
        }
    }
    pub fn label(self) -> &'static str {
        match self {
            Self::Allow(_) => "Allowed",
            Self::Ask(_) => "Asked",
            Self::Confirm(_) => "Review required",
            Self::Deny(_) => "Blocked",
            Self::Unavailable(_) => "Unavailable",
        }
    }
}

#[derive(Clone, Copy)]
pub struct Request<'a> {
    pub caller: Option<Caller>,
    pub binding: Option<Uuid>,
    pub area: Area,
    pub site: Option<Site<'a>>,
    pub registration: Option<&'a ToolDescriptor>,
    pub effect: Effect,
    pub sensitive: bool,
    pub restriction: Option<Decision>,
}

impl<'a> Request<'a> {
    pub fn new(caller: Option<Caller>, area: Area, effect: Effect) -> Self {
        Self {
            caller,
            binding: None,
            area,
            effect,
            site: None,
            registration: None,
            sensitive: false,
            restriction: None,
        }
    }
}

pub struct Policy<'a> {
    pub mode: Mode,
    pub profile: &'a Profile,
    pub leases: &'a [Lease],
    pub denied: &'a BTreeSet<String>,
}

impl Policy<'_> {
    pub fn rules(
        &self,
        caller: Caller,
        target: Option<Uuid>,
    ) -> impl Iterator<Item = (&Rule, Lifetime)> {
        self.leases
            .iter()
            .filter(move |g| g.applies_to(caller, target))
            .map(|l| (&l.rule, l.lifetime))
            .chain(
                self.profile
                    .rules
                    .iter()
                    .filter(move |rule| rule.actor == caller.actor)
                    .map(|r| (r, Lifetime::Profile)),
            )
    }

    pub fn metadata_visible(&self, caller: Option<Caller>, site: Site<'_>, binding: Uuid) -> bool {
        let mut request = Request::new(caller, Area::Browser, Effect::Read);
        request.site = Some(site);
        request.binding = Some(binding);
        !self.decide(request).blocked()
    }

    pub fn decide(&self, request: Request<'_>) -> Decision {
        use Decision::*;
        if let Some(decision @ (Deny(_) | Unavailable(_))) = request.restriction {
            return decision;
        }
        let mut grant = None;
        let mut live_grant = None;
        let mut changed = false;
        if let Some(site) = request.site {
            if self
                .denied
                .iter()
                .any(|scope| site.legacy_blocked_by(scope))
                || self
                    .profile
                    .blocked_sites
                    .iter()
                    .any(|scope| site.blocked_by(scope))
            {
                return Deny("This site is blocked in the profile");
            }
            if request.area == Area::Canvas
                && request.caller.is_none()
                && let Some(tool) = request.registration
                && self
                    .profile
                    .canvas_sites
                    .iter()
                    .any(|(scope, definitions)| {
                        site.includes(scope)
                            && definitions
                                .get(&tool.name)
                                .is_some_and(|id| !id.is_empty() && *id == signature(tool))
                    })
            {
                grant = Some("Approved Canvas website binding");
            }
            if let Some(caller) = request.caller {
                for (rule, lifetime) in self.rules(caller, request.binding) {
                    if !rule.targets(
                        caller.actor,
                        site,
                        request.registration.map(|t| t.name.as_str()),
                    ) {
                        continue;
                    }
                    if rule.access == Access::Block {
                        return Deny(if rule.tool.is_some() {
                            "Tool blocked"
                        } else {
                            "Application blocked"
                        });
                    }
                    let Some(reg) = request.registration else {
                        continue;
                    };
                    if request.area != Area::Website
                        || (reg.source.is_custom()
                            && (request.effect != Effect::ScriptRead
                                || rule.access != Access::Yolo))
                    {
                        continue;
                    }
                    if !rule.covers(reg) {
                        changed |= rule.definitions.contains_key(&reg.name);
                        continue;
                    }
                    // Finish scanning for blocks even after finding a grant.
                    if rule.access.live_only() {
                        if lifetime == Lifetime::Conversation && yolo_tool(reg) {
                            match rule.access {
                                Access::Yolo => live_grant = Some("YOLO for this app and chat"),
                                Access::Share(effect)
                                    if rule.tool.is_some()
                                        && request.sensitive
                                        && request.effect == effect
                                        && effect.can_share() =>
                                {
                                    live_grant
                                        .get_or_insert("Sharing approved for this tool and chat");
                                }
                                _ => {}
                            }
                        }
                        continue;
                    }
                    let allowed = match (rule.access, request.effect) {
                        (Access::Trust | Access::Reads, Effect::Read)
                        | (Access::Edits, Effect::Edit) => true,
                        (Access::Trust, Effect::Edit) => {
                            self.mode == Mode::Trusted
                                || (self.mode == Mode::Custom && self.profile.custom.trusted_edits)
                        }
                        _ => false,
                    };
                    if allowed {
                        grant = Some(match lifetime {
                            Lifetime::Task => "Task permission",
                            Lifetime::Conversation => "Conversation permission",
                            Lifetime::Session if rule.access == Access::Trust => {
                                "Trusted app this session"
                            }
                            Lifetime::Session => "Browser session permission",
                            Lifetime::Profile if rule.access == Access::Trust => {
                                "Trusted application"
                            }
                            Lifetime::Profile => "Saved permission",
                        });
                    }
                }
            }
        }
        if let Some(reason) = live_grant
            && self.mode != Mode::Ask
            && request.restriction.is_none()
            && !matches!(request.effect, Effect::Mandatory(_))
            && request.site.and_then(Site::key).is_some()
        {
            return Allow(reason);
        }
        if request.sensitive && matches!(request.area, Area::Website | Area::Navigation) {
            return Confirm("Local information may be shared");
        }
        if let Some(Confirm(why)) = request.restriction {
            return Confirm(why);
        }
        if matches!(request.area, Area::Website | Area::Canvas)
            && request.site.and_then(Site::key).is_none()
        {
            return Confirm("Application identity unconfirmed");
        }
        match request.effect {
            Effect::Read | Effect::Edit => {}
            other => return Confirm(other.label()),
        }
        if self.mode == Mode::Ask {
            return Ask("Do not trust reviews every operation");
        }
        if let Some(why) = grant {
            return Allow(why);
        }
        if changed {
            return Ask("Tool definition changed since approval");
        }
        let custom = self.profile.custom;
        let ordinary = self.mode != Mode::Custom;
        match (request.area, request.effect) {
            (Area::Browser, Effect::Read) if ordinary || custom.browser_reads => {
                Allow("Browser read")
            }
            (Area::Website | Area::Canvas, Effect::Read) if ordinary || custom.site_reads => {
                Allow("Declared read-only")
            }
            (Area::Workspace | Area::Document | Area::Artifact, Effect::Read)
                if ordinary || custom.local_reads =>
            {
                Allow("Read within shared access")
            }
            (Area::Artifact, Effect::Edit) if ordinary || custom.artifacts => {
                Allow("Generated files only")
            }
            (Area::Workspace, Effect::Edit)
                if self.mode == Mode::Trusted
                    || (self.mode == Mode::Custom && custom.workspace_edits) =>
            {
                Allow("Folder permits this change")
            }
            (Area::Website, Effect::Edit) => Ask("No matching edit permission"),
            (Area::Navigation, _) => Ask("Review destination"),
            _ => Ask("Review this operation"),
        }
    }
}

#[cfg(test)]
mod tests;
