//! One derived display value for the active composer. Never consulted by
//! review(), registration, execution or the trust/revocation actions.
use super::*;
use crate::{permissions::Profile, settings::ToolGroups};
use std::cell::RefCell;
use std::collections::BTreeSet;

#[derive(Clone, Default)]
pub(super) struct Badge {
    pub app: Option<(String, Uuid, String, bool)>,
    pub trusted: bool,
    pub yolo: Option<Uuid>,
    pub available_yolo: bool,
}

#[derive(Clone, Copy, PartialEq, Eq)]
struct Inputs {
    caller: Caller,
    mode: Mode,
    groups: ToolGroups,
    local: Uuid,
    sensitive: bool,
    load_failed: bool,
}

struct Display {
    inputs: Inputs,
    binding: Uuid,
    document: Uuid,
    current: String,
    committed: Option<String>,
    needs_access: bool,
    workspaces: Vec<String>,
    profile: Profile,
    leases: Vec<Lease>,
    denied: BTreeSet<String>,
    badge: Badge,
}

#[derive(Default)]
pub(in crate::browser) struct Cache(RefCell<Option<Box<Display>>>);

impl Cache {
    pub(in crate::browser) fn clear(&self) {
        self.0.take();
    }

    fn get<'a>(
        &self,
        inputs: Inputs,
        tab: &TabState,
        policy: &Policy<'_>,
        workspaces: impl Iterator<Item = &'a str> + Clone,
        build: impl FnOnce() -> Badge,
    ) -> Badge {
        // The binding changes when tools are replaced or withdrawn, including
        // new definitions with identical names. Compare live rules and leases
        // by value so in-place edits, expiration and revocation also invalidate.
        if let Some(old) = self.0.borrow().as_deref()
            && old.inputs == inputs
            && old.binding == tab.binding_epoch
            && old.document == tab.document_epoch
            && old.current == tab.url
            && old.committed == tab.committed_url
            && old.needs_access == tab.needs_site_access()
            && old
                .workspaces
                .iter()
                .map(String::as_str)
                .eq(workspaces.clone())
            && &old.profile == policy.profile
            && old.leases == policy.leases
            && &old.denied == policy.denied
        {
            return old.badge.clone();
        }
        let badge = build();
        self.0.replace(Some(Box::new(Display {
            inputs,
            binding: tab.binding_epoch,
            document: tab.document_epoch,
            current: tab.url.clone(),
            committed: tab.committed_url.clone(),
            needs_access: tab.needs_site_access(),
            workspaces: workspaces.map(str::to_owned).collect(),
            profile: policy.profile.clone(),
            leases: policy.leases.to_vec(),
            denied: policy.denied.clone(),
            badge: badge.clone(),
        })));
        badge
    }
}

impl BrowserApp {
    pub(super) fn composer_badge(&self, who: Caller, policy: &Policy<'_>) -> Badge {
        let Some(tab) = self
            .active_tab()
            .filter(|t| t.agent_visible() && !t.loading)
        else {
            self.centre.badge.clear();
            return Badge::default();
        };
        let local = &self.agent().local;
        let inputs = Inputs {
            caller: who,
            mode: policy.mode,
            groups: local.groups(&self.settings, who.actor.kind),
            local: local.output_key,
            sensitive: local.sensitive,
            load_failed: self.settings.load_failed,
        };
        let workspaces = local.folders.iter().chain(&local.managed).map(|w| w.id());
        self.centre.badge.get(inputs, tab, policy, workspaces, || {
            let app = tab.permission_site().key().map(|key| {
                (
                    key,
                    tab.binding_epoch,
                    self.app_status(tab),
                    !self.application_blocked(tab) && !tab.tools.is_empty(),
                )
            });
            let trusted = policy.mode == Mode::Trusted
                && inputs.groups.websites
                && !tab.needs_site_access()
                && policy.rules(who, Some(tab.binding_epoch)).any(|(r, _)| {
                    r.access == Access::Trust
                        && r.targets(who.actor, tab.permission_site(), None)
                        && tab
                            .tools
                            .iter()
                            .any(|d| r.covers(d) && self.preview_tool(tab, d).decision.automatic())
                });
            Badge {
                app,
                trusted,
                yolo: self.yolo_rule(who, tab),
                available_yolo: inputs.groups.websites
                    && !tab.needs_site_access()
                    && self.can_automate(who, tab),
            }
        })
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::cell::Cell;

    #[::core::prelude::v1::test]
    fn unchanged_draws_do_no_policy_work_and_every_live_input_replaces_the_badge() {
        let cache = Cache::default();
        let calls = Cell::new(0);
        let mut tab = TabState::new(TabId(1), "https://example.test/a/".into());
        let mut profile = Profile::default();
        let mut denied = BTreeSet::new();
        let mut leases = Vec::new();
        let mut workspaces: Vec<&str> = vec![];
        let mut inputs = Inputs {
            caller: Caller {
                actor: Actor {
                    kind: AgentKind::Antigravity,
                    generation: None,
                },
                owner: tab.id,
                conversation: Uuid::new_v4(),
                task: None,
            },
            mode: Mode::Balanced,
            groups: ToolGroups::default(),
            local: Uuid::new_v4(),
            sensitive: false,
            load_failed: false,
        };
        macro_rules! draw {
            () => {
                cache.get(
                    inputs,
                    &tab,
                    &Policy {
                        mode: inputs.mode,
                        profile: &profile,
                        leases: &leases,
                        denied: &denied,
                    },
                    workspaces.iter().copied(),
                    || {
                        calls.set(calls.get() + 1);
                        Badge {
                            trusted: inputs.mode == Mode::Trusted && !leases.is_empty(),
                            ..Badge::default()
                        }
                    },
                )
            };
        }
        macro_rules! changed {
            ($change:expr) => {{
                let before = calls.get();
                $change;
                let b = draw!();
                for _ in 0..10 {
                    assert_eq!(draw!().trusted, b.trusted);
                }
                assert_eq!(calls.get(), before + 1);
                b
            }};
        }
        for _ in 0..100 {
            assert!(!draw!().trusted);
        }
        assert_eq!(calls.get(), 1);
        changed!(inputs.caller.actor.kind = AgentKind::ClaudeCode);
        changed!(inputs.caller.actor.generation = Some(Uuid::new_v4()));
        changed!(inputs.caller.owner = TabId(2));
        changed!(inputs.caller.conversation = Uuid::new_v4());
        changed!(inputs.caller.task = Some(Uuid::new_v4()));
        changed!(inputs.mode = Mode::Trusted);
        let lease = Lease {
            rule: Rule {
                id: Uuid::new_v4(),
                actor: inputs.caller.actor,
                scope: tab.url.clone(),
                tool: None,
                access: Access::Trust,
                definitions: Default::default(),
            },
            owner: inputs.caller,
            lifetime: Lifetime::Task,
            binding: Some(tab.binding_epoch),
        };
        assert!(changed!(leases.push(lease)).trusted);
        assert!(!changed!(leases.clear()).trusted);
        changed!(inputs.caller.task = None);
        changed!(tab.binding_epoch = Uuid::new_v4());
        changed!(tab.document_epoch = Uuid::new_v4());
        changed!(tab.url.push('b'));
        changed!(tab.committed_url = Some(tab.url.clone()));
        tab.loading = false;
        changed!(tab.has_site_tools_control = true);
        changed!(inputs.groups.websites = false);
        changed!(inputs.sensitive = true);
        changed!(workspaces.push("workspace"));
        changed!(inputs.load_failed = true);
        changed!(profile.blocked_sites.insert(tab.url.clone()));
        changed!(denied.insert(tab.url.clone()));
        changed!(cache.clear());
    }
}
