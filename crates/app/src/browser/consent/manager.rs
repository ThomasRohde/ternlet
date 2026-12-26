//! Permissions live inside the agent dock. No native WebView overlay, and no
//! second set of controls that can enable a tool or grant a folder.
use super::*;

#[derive(Clone, Copy, PartialEq, Eq)]
enum Section {
    Access,
    Rules,
    Activity,
}
#[derive(Clone, Copy, PartialEq, Eq)]
enum Filter {
    All,
    Application,
    Agent,
    Blocked,
}

pub(in crate::browser) struct Panel {
    owner: TabId,
    conversation: Uuid,
    section: Section,
    filter: Filter,
    directory: Option<Uuid>,
    close: FocusHandle,
}

impl BrowserApp {
    pub(in crate::browser) fn permission_manager_open(&self) -> bool {
        self.centre.manager.as_ref().is_some_and(|p| {
            p.owner == self.active_tab_id
                && self
                    .agents
                    .sessions
                    .get(&p.owner)
                    .is_some_and(|s| s.consent.id == p.conversation)
        })
    }

    pub(in crate::browser) fn permission_guide(&self) -> &'static str {
        match self.centre.manager.as_ref().map(|panel| panel.section) {
            Some(Section::Rules) => "agents/trust",
            Some(Section::Activity) => "agents/reviews",
            Some(Section::Access) | None => "agents/permissions",
        }
    }

    pub(in crate::browser) fn open_permission_manager(
        &mut self,
        win: &mut Window,
        cx: &mut Context<Self>,
    ) {
        self.show_agent_panel();
        let owner = self.active_tab_id;
        self.agents[owner].local.view = local::View::Composer;
        let close = cx.focus_handle();
        close.focus(win, cx);
        self.centre.manager = Some(Panel {
            owner,
            conversation: self.caller(owner).conversation,
            section: Section::Access,
            filter: Filter::All,
            directory: None,
            close,
        });
        cx.notify();
    }

    pub(in crate::browser) fn close_permission_manager(
        &mut self,
        win: &mut Window,
        cx: &mut Context<Self>,
    ) {
        self.centre.manager = None;
        if let Some(trigger) = &self.centre.trigger {
            trigger.focus(win, cx);
        }
        cx.notify();
    }

    fn set_chat_mode(&mut self, who: Caller, mode: Option<Mode>, cx: &mut Context<Self>) {
        if self.active_tab_id != who.owner || self.caller(who.owner) != who {
            return;
        }
        self.agents[who.owner].consent.mode = mode;
        self.centre
            .leases
            .retain(|l| l.rule.access != Access::Yolo || !l.applies(who));
        cx.notify();
    }

    fn selected_scope(&self, tab: &TabState) -> Option<String> {
        let site = tab.permission_site();
        if self.permission_manager_open()
            && self.centre.manager.as_ref().is_some_and(|p| {
                p.section == Section::Access && p.directory == Some(tab.binding_epoch)
            })
        {
            site.directory()
        } else {
            site.key()
        }
    }

    fn trust_current(
        &mut self,
        who: Caller,
        epoch: Uuid,
        lifetime: Lifetime,
        access: Access,
        tool: Option<&str>,
        cx: &mut Context<Self>,
    ) {
        if self.active_tab_id != who.owner || self.caller(who.owner) != who {
            return;
        }
        let Some(tab) = self
            .active_tab()
            .filter(|t| t.binding_epoch == epoch && t.agent_visible() && !t.loading)
        else {
            self.set_status_toast("This page changed. Review the current tools.", true, cx);
            return;
        };
        let site = tab.permission_site();
        if access == Access::Yolo && !self.can_automate(who, tab) {
            return;
        }
        let Some(scope) = self.selected_scope(tab) else {
            return;
        };
        let mut r = Request::new(Some(who), Area::Website, Effect::Read);
        r.site = Some(site);
        r.registration = tool.and_then(|name| tab.tools.iter().find(|t| t.name == name));
        if self.permission_policy(Some(who.owner)).decide(r).blocked() && access != Access::Block {
            self.set_status_toast("Remove the matching block first.", true, cx);
            return;
        }
        let Some(rule) = Rule::capture(who.actor, site, &scope, access, tool, &tab.tools) else {
            return;
        };
        if !self.store_rule(rule, who, lifetime, Some(epoch)) {
            self.invalidate_reviews();
            self.permission_save_warning(access == Access::Block, cx);
            return;
        }
        if access == Access::Yolo && self.permission_policy(Some(who.owner)).mode == Mode::Ask {
            self.agents[who.owner].consent.mode = Some(Mode::Balanced);
        }
        self.invalidate_reviews();
        self.set_status_toast(
            format!("{} · {} · {}", access.label(), lifetime.label(), scope),
            false,
            cx,
        );
    }

    pub(super) fn application_blocked(&self, tab: &TabState) -> bool {
        self.review(
            Some(self.active_tab_id),
            tab.id,
            Area::Website,
            Effect::Read,
            None,
        )
        .decision
        .blocked()
    }

    pub(super) fn preview_tool(&self, tab: &TabState, tool: &ToolDescriptor) -> Review {
        self.review(
            Some(self.active_tab_id),
            tab.id,
            Area::Website,
            crate::permissions::declared_effect(tool),
            Some(tool),
        )
    }

    pub(in crate::browser) fn app_status(&self, tab: &TabState) -> String {
        if tab.is_inprivate {
            return "Unavailable in InPrivate".into();
        }
        let owner = self.active_tab_id;
        let who = self.caller(owner);
        let policy = self.permission_policy(Some(owner));
        let site = tab.permission_site();
        if self.settings.load_failed {
            return "Profile permissions could not be loaded".into();
        }
        if self.application_blocked(tab) {
            return "Blocked for this application".into();
        }
        if tab.needs_site_access() {
            return "Enable site tools on the page".into();
        }
        if tab.tools.is_empty() {
            return "No tools reported".into();
        }
        if !self
            .agent()
            .local
            .groups(&self.settings, who.actor.kind)
            .websites
        {
            return "Website tools are off".into();
        }
        if policy.mode == Mode::Ask {
            return "Ask before every operation".into();
        }
        if self.yolo_rule(who, tab).is_some() {
            return "YOLO · May share local data".into();
        }
        if self.agent().local.sensitive {
            return if policy
                .rules(who, Some(tab.binding_epoch))
                .any(|(r, _)| matches!(r.access, Access::Share(_)) && site.includes(&r.scope))
            {
                "Sharing allowed for selected tools"
            } else {
                "Review outgoing data"
            }
            .into();
        }
        if site.key().is_none() {
            return "Review every call until the site is verified".into();
        }
        let mut reads = 0;
        let mut edits = 0;
        let mut blocked = 0;
        for t in &tab.tools {
            let review = self.preview_tool(tab, t);
            if review.decision.blocked() {
                blocked += 1;
            } else if review.decision.automatic() {
                if review.effect == Effect::Read {
                    reads += 1;
                } else {
                    edits += 1;
                }
            }
        }
        let normal = match (reads > 0, edits > 0) {
            (true, true) => "Ordinary reads and permitted edits",
            (true, false) => "Ordinary reads only",
            (false, true) => "Permitted edits only",
            (false, false) => "Review each call",
        };
        if blocked > 0 {
            format!("{normal} · {blocked} blocked")
        } else {
            normal.into()
        }
    }

    pub(in crate::browser) fn yolo_rule(&self, who: Caller, tab: &TabState) -> Option<&Rule> {
        self.centre
            .leases
            .iter()
            .find(|l| {
                l.rule.access == Access::Yolo
                    && l.applies_to(who, Some(tab.binding_epoch))
                    && l.rule.targets(who.actor, tab.permission_site(), None)
            })
            .map(|l| &l.rule)
    }

    pub(in crate::browser) fn trust_level(&self) -> TrustLevel {
        let who = self.caller(self.active_tab_id);
        let mode = self.permission_policy(Some(who.owner)).mode;
        let yolo = self
            .active_tab()
            .is_some_and(|tab| self.yolo_rule(who, tab).is_some());
        TrustLevel::current(mode, yolo)
    }

    fn select_trust(
        &mut self,
        who: Caller,
        epoch: Uuid,
        level: TrustLevel,
        cx: &mut Context<Self>,
    ) {
        if self.active_tab_id != who.owner
            || self.caller(who.owner) != who
            || self.active_tab().is_none_or(|t| t.binding_epoch != epoch)
        {
            return;
        }
        match level {
            TrustLevel::DoNotTrust => self.set_chat_mode(who, Some(Mode::Ask), cx),
            TrustLevel::Balanced => self.set_chat_mode(who, Some(Mode::Balanced), cx),
            TrustLevel::Yolo => {
                self.trust_current(who, epoch, Lifetime::Conversation, Access::Yolo, None, cx)
            }
        }
        cx.notify();
    }

    /// The extension and the agent use the same live choice. Selecting a
    /// level on a review never answers an unrelated request.
    pub(in crate::browser) fn trust_choices(
        &self,
        pending: Option<(u64, u64)>,
        cx: &mut Context<Self>,
    ) -> Div {
        let who = self.caller(self.active_tab_id);
        let Some(tab) = self.active_tab() else {
            return div();
        };
        let epoch = tab.binding_epoch;
        let current = self.trust_level();
        let available = self.can_automate(who, tab) && !self.application_blocked(tab);
        let mut choices = div().flex().flex_wrap().gap_1();
        for level in TrustLevel::ALL {
            let active = level == current;
            choices = choices.child(
                Button::new(SharedString::from(format!("trust-{level:?}")))
                    .small()
                    .label(level.label())
                    .when(active, |b| b.primary())
                    .when(!active, |b| b.outline())
                    .disabled(level == TrustLevel::Yolo && !available)
                    .on_click(cx.listener(move |app, _, win, cx| {
                        if app.active_tab_id != who.owner
                            || app.caller(who.owner) != who
                            || app.active_tab().is_none_or(|t| t.binding_epoch != epoch)
                            || pending.is_some_and(|key| !app.current_extension_request(key))
                        {
                            return;
                        }
                        app.select_trust(who, epoch, level, cx);
                        if let Some(key) = pending
                            && level == TrustLevel::Yolo
                        {
                            app.continue_extension_read(key, win, cx);
                        }
                    })),
            );
        }
        div().flex().flex_col().gap_1()
            .child(choices)
            .child(div().text_xs().text_color(cx.theme().muted_foreground).child(
                if !available {
                    "YOLO needs an available website tool on this tab."
                } else if pending.is_some() {
                    "YOLO runs this request and lets the agent and extensions use current site tools without asking. Scripts can send data or delete work."
                } else {
                    "YOLO lets the agent and extensions use current site tools without asking. Scripts can send data or delete work."
                }))
    }

    pub(in crate::browser) fn permission_button(&self, cx: &mut Context<Self>) -> AnyElement {
        let entity = cx.entity().clone();
        let who = self.caller(self.active_tab_id);
        let p = self.permission_policy(Some(who.owner));
        let badge::Badge {
            app,
            trusted,
            yolo,
            available_yolo,
        } = self.composer_badge(who, &p);
        let level = TrustLevel::current(p.mode, yolo.is_some());
        let label = level.label();
        let epoch = self.active_tab().map(|t| t.binding_epoch);
        let session = &self.agents[who.owner];
        let is_antigravity = session.kind == AgentKind::Antigravity;
        let antigravity_turbo = is_antigravity && session.antigravity_turbo;
        let antigravity_busy = session.busy();
        let antigravity_connecting = session.handle.is_some() && session.connected.is_none();
        let mut tooltip = app.as_ref().map_or_else(
            || format!("Agent permissions · {label}"),
            |(key, _, status, _)| format!("Agent permissions · {label}\n{key}\n{status}"),
        );
        if antigravity_turbo {
            tooltip.push_str("\nAntigravity Turbo is on (skips provider prompts)");
        }
        Button::new("composer-permissions")
            .xsmall()
            .ghost()
            .dropdown_caret(true)
            .when_some(self.centre.trigger.as_ref(), |b, f| b.track_focus(f))
            .icon(if trusted {
                IconName::CircleCheck
            } else {
                IconName::Shield
            })
            .accessibility_label(format!("Agent permissions, {label}"))
            .label(label)
            .tooltip(tooltip)
            // Snap the menu against the right window edge. A right-aligned
            // trigger can otherwise put the first columns under the HWND
            // of the WebView at the 320 px minimum dock width.
            .dropdown_menu_with_anchor(Anchor::BottomLeft, move |menu, _, _| {
                let mut m = menu
                    .min_w(px(258.))
                    .max_w(px(300.))
                    .label("Agent and extensions · This tab");
                if let Some((scope, _, _, _)) = &app {
                    m = m.label(scope.strip_prefix("https://").unwrap_or(scope).to_string());
                }
                let available = available_yolo && app.as_ref().is_some_and(|a| a.3);
                for choice in TrustLevel::ALL {
                    let e = entity.clone();
                    m = m.item(
                        PopupMenuItem::new(choice.label())
                            .checked(choice == level)
                            .disabled(choice == TrustLevel::Yolo && !available)
                            .on_click(move |_, _, cx| {
                                if let Some(epoch) = epoch {
                                    e.update(cx, |app, cx| {
                                        app.select_trust(who, epoch, choice, cx)
                                    });
                                }
                            }),
                    );
                }
                if available {
                    m = m
                        .label("YOLO runs site tools and scripts.")
                        .label("They can send data or delete work.");
                } else {
                    m = m.label("YOLO needs available site tools.");
                }
                if is_antigravity {
                    let e = entity.clone();
                    m = m
                        .separator()
                        .label("Antigravity · This chat")
                        .item(
                            PopupMenuItem::new("Turbo (skip provider prompts)")
                                .checked(antigravity_turbo)
                                .disabled(antigravity_busy || antigravity_connecting)
                                .on_click(move |_, win, cx| {
                                    e.update(cx, |app, cx| {
                                        if app.active_tab_id == who.owner
                                            && app.agent().kind == AgentKind::Antigravity
                                        {
                                            app.toggle_antigravity_turbo(win, cx);
                                        }
                                    });
                                }),
                        )
                        .label(if antigravity_busy {
                            "Stop or finish this turn to change Turbo."
                        } else {
                            "Skips Antigravity’s own prompts for this chat."
                        });
                }
                let e = entity.clone();
                m.separator().item(
                    PopupMenuItem::new("Manage permissions…")
                        .icon(IconName::Settings)
                        .on_click(move |_, win, cx| {
                            e.update(cx, |app, cx| {
                                if app.active_tab_id == who.owner {
                                    app.open_permission_manager(win, cx);
                                }
                            })
                        }),
                )
            })
            .into_any_element()
    }

    pub(in crate::browser) fn permission_manager(&self, cx: &mut Context<Self>) -> AnyElement {
        let panel = self.centre.manager.as_ref().expect("Permission panel open");
        let theme = cx.theme().clone();
        let waiting = self.needs_answer(self.active_tab_id)
            || self.pending_for(self.active_tab_id).next().is_some();
        let mut tabs = div().flex().gap_1().items_center();
        for (i, (section, label)) in [
            (Section::Access, "Access"),
            (Section::Rules, "Rules"),
            (Section::Activity, "Activity"),
        ]
        .into_iter()
        .enumerate()
        {
            tabs = tabs.child(
                Button::new(("permission-page", i))
                    .small()
                    .label(label)
                    .when(panel.section == section, |b| b.primary())
                    .when(panel.section != section, |b| b.ghost())
                    .on_click(cx.listener(move |app, _, _, cx| {
                        if let Some(view) = &mut app.centre.manager {
                            view.section = section;
                        }
                        cx.notify();
                    })),
            );
        }
        let body = match panel.section {
            Section::Access => self.permission_access(cx),
            Section::Rules => self.permission_rules(panel.filter, cx),
            Section::Activity => self.permission_activity(cx),
        };
        div()
            .id("agent-permission-manager")
            .role(Role::Group)
            .aria_label("Agent permissions")
            .flex()
            .flex_col()
            .flex_1()
            .min_h_0()
            .gap_2()
            .px_3()
            .py_2()
            .child(
                div()
                    .flex()
                    .items_center()
                    .gap_2()
                    .child(
                        Icon::new(IconName::Shield)
                            .size(px(16.))
                            .text_color(theme.primary),
                    )
                    .child(
                        div()
                            .flex_1()
                            .font_semibold()
                            .text_sm()
                            .child("Agent permissions"),
                    )
                    .child(
                        Button::new("permissions-help")
                            .xsmall()
                            .ghost()
                            .icon(IconName::CircleQuestionMark)
                            .accessibility_label("Help for this permissions page")
                            .tooltip("Learn about this permissions page")
                            .on_click(cx.listener(|app, _, win, cx| {
                                app.open_help(app.permission_guide(), win, cx)
                            })),
                    )
                    .child(
                        Button::new("close-permissions")
                            .xsmall()
                            .ghost()
                            .track_focus(&panel.close)
                            .icon(IconName::X)
                            .accessibility_label("Back to conversation")
                            .tooltip("Back to conversation (Esc)")
                            .on_click(
                                cx.listener(|app, _, win, cx| {
                                    app.close_permission_manager(win, cx)
                                }),
                            ),
                    ),
            )
            .child(tabs)
            .when(waiting, |d| {
                d.child(
                    Button::new("return-to-review")
                        .small()
                        .outline()
                        .label("Review waiting requests")
                        .on_click(cx.listener(|app, _, win, cx| app.focus_pending_review(win, cx))),
                )
            })
            .child(
                div()
                    .id(("perm-scroll", panel.section as usize))
                    .flex_1()
                    .min_h_0()
                    .overflow_y_scroll()
                    .child(body),
            )
            .into_any_element()
    }
}

impl BrowserApp {
    fn permission_access(&self, cx: &mut Context<Self>) -> AnyElement {
        let theme = cx.theme().clone();
        let owner = self.active_tab_id;
        let who = self.caller(owner);
        let kind = who.actor.kind;
        let p = self.permission_policy(Some(owner));
        let mode = p.mode;
        let agent = p.profile.agents.get(&kind).copied();
        let private = self.active_tab().is_none_or(|t| t.is_inprivate);
        let mut body = div()
            .flex()
            .flex_col()
            .gap_3()
            .text_xs()
            .child(
                div()
                    .text_color(theme.muted_foreground)
                    .child("Agent and extensions · This tab"),
            )
            .child(self.trust_choices(None, cx))
            .when(
                self.agent().consent.mode.is_some() || self.trust_level() == TrustLevel::Yolo,
                |d| {
                    d.child(
                        Button::new("reset-chat-trust")
                            .small()
                            .outline()
                            .label("Use defaults")
                            .on_click(
                                cx.listener(move |app, _, _, cx| app.set_chat_mode(who, None, cx)),
                            ),
                    )
                },
            )
            .when(!private, |d| {
                d.child(div().font_semibold().child("Defaults for new chats"))
            });
        let mut defaults = div().flex().flex_col().gap_1();
        for (i, (caption, current)) in [
            (format!("{} default", kind.short_label()), agent),
            ("Profile default".into(), Some(p.profile.mode)),
        ]
        .into_iter()
        .enumerate()
        {
            if private {
                continue;
            }
            let entity = cx.entity().clone();
            defaults = defaults.child(
                div()
                    .flex()
                    .items_center()
                    .justify_between()
                    .child(caption)
                    .child(
                        Button::new(("perm-defaults", i))
                            .small()
                            .outline()
                            .label(current.map_or("Inherit", Mode::label))
                            .dropdown_caret(true)
                            .dropdown_menu_with_anchor(Anchor::TopRight, move |menu, _, _| {
                                let mut m = menu.min_w(px(170.));
                                for next in [None, Some(Mode::Ask), Some(Mode::Balanced)] {
                                    if next.is_none() && i == 1 {
                                        continue;
                                    }
                                    let e = entity.clone();
                                    m = m.item(
                                        PopupMenuItem::new(next.map_or("Inherit", Mode::label))
                                            .checked(current == next)
                                            .on_click(move |_, _, cx| {
                                                e.update(cx, |app, cx| {
                                                    if app.active_tab_id != owner
                                                        || app.caller(owner) != who
                                                    {
                                                        return;
                                                    }
                                                    let previous = app.settings.permissions.clone();
                                                    match i {
                                                        0 => {
                                                            if let Some(mode) = next {
                                                                app.settings
                                                                    .permissions
                                                                    .agents
                                                                    .insert(kind, mode);
                                                            } else {
                                                                app.settings
                                                                    .permissions
                                                                    .agents
                                                                    .remove(&kind);
                                                            }
                                                        }
                                                        _ => {
                                                            if let Some(mode) = next {
                                                                app.settings.permissions.mode =
                                                                    mode;
                                                            }
                                                        }
                                                    }
                                                    if !app.save_settings() {
                                                        app.settings.permissions = previous;
                                                        app.permission_save_warning(false, cx);
                                                    }
                                                    cx.notify();
                                                })
                                            }),
                                    );
                                }
                                m
                            }),
                    ),
            );
        }
        body = body.child(defaults);
        if mode == Mode::Custom && !private {
            let custom = &p.profile.custom;
            let mut rows = div()
                .flex()
                .flex_col()
                .gap_2()
                .p_2()
                .rounded_md()
                .bg(theme.muted)
                .child(div().font_semibold().child("Custom defaults · Profile"))
                .child("Explicit rules still apply. Required reviews stay on.");
            for (i, (label, value)) in [
                ("Browser reads", custom.browser_reads),
                ("Website reads", custom.site_reads),
                ("Shared files and documents", custom.local_reads),
                ("Ordinary edits in trusted apps", custom.trusted_edits),
                ("Edits in folders allowing changes", custom.workspace_edits),
                ("Create or update generated files", custom.artifacts),
            ]
            .into_iter()
            .enumerate()
            {
                rows = rows.child(
                    Switch::new(("policy-category", i))
                        .small()
                        .checked(value)
                        .label(label)
                        .on_click(cx.listener(move |app, v, _, cx| {
                            let previous = app.settings.permissions.custom;
                            let c = &mut app.settings.permissions.custom;
                            match i {
                                0 => c.browser_reads = *v,
                                1 => c.site_reads = *v,
                                2 => c.local_reads = *v,
                                3 => c.trusted_edits = *v,
                                4 => c.workspace_edits = *v,
                                _ => c.artifacts = *v,
                            }
                            if !app.save_settings() {
                                app.settings.permissions.custom = previous;
                                app.permission_save_warning(false, cx);
                            }
                            cx.notify();
                        })),
                );
            }
            body = body.child(rows);
        }
        if let Some(tab) = self
            .active_tab()
            .filter(|t| t.agent_visible() && !t.loading)
            && let Some(selected) = self.selected_scope(tab)
        {
            let scope = selected.clone();
            let epoch = tab.binding_epoch;
            let status = self.app_status(tab);
            let block = self.application_blocked(tab);
            let mut current = div()
                .flex()
                .flex_col()
                .gap_2()
                .p_3()
                .rounded_lg()
                .border_1()
                .border_color(theme.border)
                .child(div().font_semibold().child("Current application"))
                .child(selected.clone())
                .child(div().text_color(theme.muted_foreground).child(status));
            if !block {
                if let Some(dir) = tab.permission_site().directory() {
                    let label = format!(
                        "Limit new rules to /{}/",
                        dir.rsplit('/').next().unwrap_or("")
                    );
                    current = current.child(
                        Switch::new("permission-directory")
                            .small()
                            .label(label)
                            .checked(selected == dir)
                            .on_click(cx.listener(move |app, value: &bool, _, cx| {
                                if let Some(panel) = app.centre.manager.as_mut() {
                                    panel.directory = value.then_some(epoch);
                                }
                                cx.notify();
                            })),
                    );
                }
                let mut actions = div().flex().flex_wrap().gap_1();
                for (i, (title, life, access)) in [
                    ("Edits this session", Lifetime::Session, Access::Edits),
                    ("Always allow edits", Lifetime::Profile, Access::Edits),
                    ("Block for agent", Lifetime::Profile, Access::Block),
                ]
                .into_iter()
                .enumerate()
                {
                    if access == Access::Edits && tab.tools.is_empty() {
                        continue;
                    }
                    actions = actions.child(
                        Button::new(("app-access", i))
                            .small()
                            .outline()
                            .label(title)
                            .on_click(cx.listener(move |app, _, win, cx| {
                                app.trust_current(who, epoch, life, access, None, cx);
                                app.drive_agents(win, cx);
                            })),
                    );
                }
                current = current.child(actions.child(
                    Button::new("profile-site-block").small().outline().label("Block for all")
                        .tooltip("Block this scope for every agent, external MCP and Canvas in this profile")
                        .on_click(cx.listener(move |app, _, win, cx| {
                            if app.active_tab().is_some_and(|t|
                                t.id == who.owner && t.binding_epoch == epoch && !t.loading && t.agent_visible()
                                && app.selected_scope(t).as_ref()==Some(&selected)) {
                                app.settings.permissions.blocked_sites.insert(selected.clone());
                                if !app.save_settings() {
                                    app.permission_save_warning(true, cx);
                                }
                                app.invalidate_reviews();
                                app.drive_agents(win, cx);
                                cx.notify();
                            }
                        }))
                ));
                if !tab.tools.is_empty() {
                    current=current.child(div().text_color(theme.muted_foreground)
                        .child("Edit permissions apply to ordinary changes in Balanced. Do not trust asks every time."));
                }
            }
            body = body.child(current);
            if !block && !tab.tools.is_empty() {
                let mut tools = div().flex().flex_col().gap_1().child(
                    div()
                        .font_semibold()
                        .child("Tool exceptions · Saved for this agent"),
                );
                for (i, t) in tab.tools.iter().enumerate() {
                    let name = t.name.clone();
                    let preview = self.preview_tool(tab, t);
                    let read = preview.effect == Effect::Read;
                    let available = matches!(preview.effect, Effect::Read | Effect::Edit)
                        && !(preview.effect == Effect::Edit
                            && (self.is_favorites_tab(tab)
                                || webview_host::canvas::is_canvas(&tab.url)));
                    let active = p
                        .rules(who, Some(epoch))
                        .filter(|(r, _)| {
                            r.tool.is_some()
                                && r.targets(who.actor, tab.permission_site(), Some(&name))
                                && (r.access == Access::Block || r.covers(t))
                        })
                        .max_by_key(|(r, _)| r.access == Access::Block);
                    let entity = cx.entity().clone();
                    let row = div()
                        .flex()
                        .items_center()
                        .gap_2()
                        .child(div().flex_1().min_w_0().truncate().child(name.clone()));
                    tools = tools.child(if let Some((r, _)) = active {
                        let id = r.id;
                        row.child(
                            Button::new(("unset-tool", i))
                                .xsmall()
                                .outline()
                                .label(format!("{} · Revoke", r.access.label()))
                                .on_click(
                                    cx.listener(move |app, _, win, cx| {
                                        app.revoke_rule(id, win, cx)
                                    }),
                                ),
                        )
                    } else {
                        row.child(
                            Button::new(("set-tool", i))
                                .xsmall()
                                .ghost()
                                .dropdown_caret(true)
                                .label(if available {
                                    "Add rule"
                                } else {
                                    "Review required"
                                })
                                .accessibility_label(format!("Add rule for {name}"))
                                .dropdown_menu_with_anchor(Anchor::TopRight, move |menu, _, _| {
                                    let mut m = menu.label("Save for this agent");
                                    for (label, access) in [
                                        if read {
                                            ("Allow reads", Access::Reads)
                                        } else {
                                            ("Allow ordinary edits", Access::Edits)
                                        },
                                        ("Block tool", Access::Block),
                                    ] {
                                        if !available && access != Access::Block {
                                            continue;
                                        }
                                        let e = entity.clone();
                                        let tool = name.clone();
                                        m = m.item(PopupMenuItem::new(label).on_click(
                                            move |_, win, cx| {
                                                e.update(cx, |app, cx| {
                                                    app.trust_current(
                                                        who,
                                                        epoch,
                                                        Lifetime::Profile,
                                                        access,
                                                        Some(&tool),
                                                        cx,
                                                    );
                                                    app.drive_agents(win, cx);
                                                })
                                            },
                                        ));
                                    }
                                    m
                                }),
                        )
                    });
                }
                body = body.child(tools);
                if !webview_host::canvas::is_canvas(&tab.url) && !self.is_favorites_tab(tab) {
                    let allowed = self.settings.permissions.canvas_sites.contains_key(&scope);
                    body=body.child(div().flex().flex_col().gap_1().border_t_1().border_color(theme.border).pt_2()
                        .child(div().font_semibold().child("Built-in Canvas"))
                        .child(div().text_color(theme.muted_foreground).child("Separate website permission for connected views. Each document still needs its own action grant."))
                        .child(Button::new("canvas-site-access").small().outline()
                            .label(if allowed {"Revoke Canvas site approval"}else{"Allow connected Canvas edits here"})
                            .on_click(cx.listener(move|app,_,_,cx|{
                                let Some(t)=app.active_tab().filter(|t| t.id==owner && t.binding_epoch==epoch && t.agent_visible()&&!t.loading
                                    && app.selected_scope(t).as_ref()==Some(&scope)) else {return;};
                                if allowed {app.settings.permissions.canvas_sites.remove(&scope);}
                                else {
                                    let definitions=t.tools.iter().filter(|d|!d.source.is_custom()&&!d.is_read_only())
                                        .map(|t|(t.name.clone(),crate::permissions::signature(t))).collect();
                                    app.settings.permissions.canvas_sites.insert(scope.clone(),definitions);
                                }
                                if !app.save_settings() {
                                    if !allowed {
                                        app.settings.permissions.canvas_sites.remove(&scope);
                                    }
                                    app.permission_save_warning(allowed, cx);
                                }
                                cx.notify();
                            }))));
                }
            }
        }
        if !private {
            body = body.child(
                Button::new("manage-agent-workspaces")
                    .small()
                    .outline()
                    .icon(IconName::FolderOpen)
                    .label(format!(
                        "Workspace access · {} folder(s)",
                        self.agent().local.folders.len()
                    ))
                    .on_click(cx.listener(|app, _, win, cx| {
                        app.close_permission_manager(win, cx);
                        if app.agent().local.folders.is_empty() {
                            app.local_action(local::LocalAction::Tools, win, cx);
                        } else {
                            app.toggle_local_view(local::View::Workspace, cx);
                        }
                    })),
            );
        }
        body.pb_3().into_any_element()
    }

    fn retire_rule_reviews(&mut self, id: Uuid) {
        let rule = self
            .settings
            .permissions
            .rules
            .iter()
            .chain(self.centre.leases.iter().map(|l| &l.rule))
            .find(|r| r.id == id)
            .cloned();
        let Some(rule) = rule else {
            return;
        };
        if rule.access != Access::Block {
            let lease = self.centre.leases.iter().find(|l| l.rule.id == id);
            let tabs: HashSet<_> = self
                .tabs
                .iter()
                .filter(|t| t.permission_site().includes(&rule.scope))
                .map(|t| t.id)
                .collect();
            let retired: Vec<_> = self
                .pending_approvals
                .extract_if(.., |req| {
                    req.review.area == Area::Website
                        && tabs.contains(&req.tab_id)
                        && req.review.caller.is_some_and(|c| {
                            c.actor == rule.actor
                                && lease.is_none_or(|l| l.applies_to(c, req.review.binding))
                        })
                        && rule.tool.as_ref().is_none_or(|n| n == &req.tool_name)
                })
                .collect();
            for req in retired {
                self.retire_decision(&req, "Application permission revoked");
                req.action.reject("Application permission revoked.".into());
            }
        }
    }

    fn revoke_rule(&mut self, id: Uuid, window: &mut Window, cx: &mut Context<Self>) {
        self.retire_rule_reviews(id);
        self.centre.leases.retain(|l| l.rule.id != id);
        let previous = self
            .settings
            .permissions
            .rules
            .iter()
            .find(|r| r.id == id)
            .cloned();
        self.settings.permissions.rules.retain(|r| r.id != id);
        let saved = previous.is_none() || self.save_settings();
        if saved {
            self.set_status_toast(
                "Rule removed. Other permissions and mode defaults still apply.",
                false,
                cx,
            );
        } else if let Some(block) = previous.filter(|r| r.access == Access::Block) {
            self.settings.permissions.rules.push(block);
            self.permission_save_warning(false, cx);
        } else {
            self.permission_save_warning(true, cx);
        }
        self.sync_mcp_hub();
        self.drive_agents(window, cx);
        self.sync_taskbar_attention(false);
        cx.notify();
    }

    fn permission_activity(&self, cx: &mut Context<Self>) -> AnyElement {
        let theme = cx.theme().clone();
        let log = &self.agent().consent.log;
        let mut rows = div()
            .flex()
            .flex_col()
            .gap_2()
            .text_xs()
            .child(
                div()
                    .font_semibold()
                    .child("Latest task · This conversation"),
            )
            .child(
                div()
                    .p_3()
                    .flex()
                    .flex_col()
                    .gap_1()
                    .rounded_md()
                    .bg(theme.muted)
                    .child(format!(
                        "{} tool calls  ·  {} automatic",
                        log.calls, log.automatic
                    ))
                    .child(format!(
                        "{} provider requests  ·  {} forwarded",
                        log.providers, log.handoffs
                    ))
                    .child(format!(
                        "{} review cards  ·  {} blocked",
                        log.cards, log.blocked
                    )),
            );
        if log.recent.is_empty() {
            rows = rows.child("No permission decisions for this task yet.");
        }
        for item in &log.recent {
            let label = &item.label;
            let decision = item.decision;
            let result = item.answer.unwrap_or_else(|| decision.label());
            rows = rows.child(
                div()
                    .flex()
                    .flex_col()
                    .gap_1()
                    .pb_2()
                    .border_b_1()
                    .border_color(theme.border)
                    .child(div().font_medium().child(format!("{label}  ·  {result}")))
                    .child(
                        div()
                            .text_color(theme.muted_foreground)
                            .child(decision.reason()),
                    ),
            );
        }
        rows.child(
            div()
                .text_color(theme.muted_foreground)
                .child("Last 20 decisions, newest first. Activity stays in this window."),
        )
        .into_any_element()
    }
}

impl BrowserApp {
    fn permission_rules(&self, filter: Filter, cx: &mut Context<Self>) -> AnyElement {
        let theme = cx.theme().clone();
        let who = self.caller(self.active_tab_id);
        let tab = self.active_tab().filter(|t| t.agent_visible());
        let mut filters = div().flex().flex_wrap().gap_1();
        for (i, (kind, label)) in [
            (Filter::All, "All"),
            (Filter::Application, "This app"),
            (Filter::Agent, "This agent"),
            (Filter::Blocked, "Blocked"),
        ]
        .into_iter()
        .enumerate()
        {
            filters = filters.child(
                Button::new(("permission-filter", i))
                    .xsmall()
                    .label(label)
                    .when(kind == filter, |b| b.outline())
                    .when(kind != filter, |b| b.ghost())
                    .on_click(cx.listener(move |app, _, _, cx| {
                        if let Some(view) = &mut app.centre.manager {
                            view.filter = kind;
                        }
                        cx.notify();
                    })),
            );
        }
        let mut rows = div().flex().flex_col().gap_2().text_xs().child(filters);
        let mut n = 0usize;
        let leases = self
            .centre
            .leases
            .iter()
            .filter(|l| l.lifetime == Lifetime::Session || l.applies(who))
            .map(|l| (&l.rule, l.lifetime));
        let profile = &self.settings.permissions;
        for (rule, life) in leases.chain(profile.rules.iter().map(|r| (r, Lifetime::Profile))) {
            let on_site = tab.is_some_and(|t| t.permission_site().includes(&rule.scope));
            if (filter == Filter::Application && !on_site)
                || (filter == Filter::Agent && rule.actor != who.actor)
                || (filter == Filter::Blocked && rule.access != Access::Block)
            {
                continue;
            }
            let id = rule.id;
            let name = if let Some(name) = &rule.tool {
                name.clone()
            } else if rule.access == Access::Block {
                "All application tools".into()
            } else {
                format!("{} registered tools", rule.definitions.len())
            };
            let changed = on_site
                && rule.access != Access::Block
                && tab.is_some_and(|t| {
                    t.tools
                        .iter()
                        .filter(|d| rule.tool.as_ref().is_none_or(|name| name == &d.name))
                        .any(|d| !rule.covers(d))
                });
            rows = rows.child(
                div()
                    .flex()
                    .flex_col()
                    .p_3()
                    .gap_1()
                    .rounded_lg()
                    .border_1()
                    .border_color(theme.border)
                    .child(div().font_semibold().child(format!(
                        "{} · {} · {}",
                        rule.actor.kind.short_label(),
                        rule.access.label(),
                        life.label()
                    )))
                    .child(rule.scope.clone())
                    .child(div().text_color(theme.muted_foreground).child(name))
                    .when(changed, |r| {
                        r.child("New or changed tools need a fresh grant.")
                    })
                    .child(
                        div()
                            .flex()
                            .flex_wrap()
                            .gap_1()
                            .when(rule.access == Access::Trust, |r| {
                                r.child(
                                    Button::new(("narrow-rule", n))
                                        .small()
                                        .outline()
                                        .label("Reads only")
                                        .on_click(cx.listener(move |app, _, win, cx| {
                                            app.retire_rule_reviews(id);
                                            for rule in app
                                                .settings
                                                .permissions
                                                .rules
                                                .iter_mut()
                                                .chain(
                                                    app.centre
                                                        .leases
                                                        .iter_mut()
                                                        .map(|l| &mut l.rule),
                                                )
                                                .filter(|r| r.id == id)
                                            {
                                                rule.access = Access::Reads;
                                            }
                                            if !app.save_settings() {
                                                app.permission_save_warning(true, cx);
                                            }
                                            app.invalidate_reviews();
                                            app.drive_agents(win, cx);
                                            cx.notify();
                                        })),
                                )
                            })
                            .child(
                                Button::new(("revoke-rule", n))
                                    .small()
                                    .outline()
                                    .label(if rule.access == Access::Block {
                                        "Unblock"
                                    } else {
                                        "Revoke"
                                    })
                                    .on_click(cx.listener(move |app, _, win, cx| {
                                        app.revoke_rule(id, win, cx)
                                    })),
                            ),
                    ),
            );
            n += 1;
        }
        if matches!(filter, Filter::All | Filter::Application) {
            for scope in profile.canvas_sites.keys() {
                if filter == Filter::Application
                    && !tab.is_some_and(|t| t.permission_site().includes(scope))
                {
                    continue;
                }
                let key = scope.clone();
                rows = rows.child(
                    div()
                        .flex()
                        .flex_col()
                        .p_3()
                        .gap_1()
                        .rounded_lg()
                        .border_1()
                        .border_color(theme.border)
                        .child(
                            div()
                                .font_semibold()
                                .child("Connected Canvas views · Saved"),
                        )
                        .child(scope.clone())
                        .child(
                            Button::new(("revoke-canvas", n))
                                .small()
                                .outline()
                                .label("Revoke")
                                .on_click(cx.listener(move |app, _, _, cx| {
                                    app.settings.permissions.canvas_sites.remove(&key);
                                    if !app.save_settings() {
                                        app.permission_save_warning(true, cx);
                                    }
                                    cx.notify();
                                })),
                        ),
                );
                n += 1;
            }
        }
        if filter != Filter::Agent {
            for (set, denied, old) in [
                (&profile.blocked_sites, true, false),
                (&self.settings.denied_origins, true, true),
                (&self.settings.approved_origins, false, true),
            ] {
                for key in set {
                    let matches = tab.is_some_and(|t| {
                        if old {
                            t.permission_site().legacy_blocked_by(key)
                        } else {
                            t.permission_site().blocked_by(key)
                        }
                    });
                    if (filter == Filter::Blocked && !denied)
                        || (filter == Filter::Application && !matches)
                    {
                        continue;
                    }
                    let remove = key.clone();
                    let legacy = key.clone();
                    let narrow = tab
                        .filter(|t| {
                            !denied
                                && matches
                                && t.permission_site().key().is_some()
                                && !t.tools.is_empty()
                        })
                        .map(|t| t.binding_epoch);
                    rows = rows.child(
                        div()
                            .flex()
                            .flex_col()
                            .p_3()
                            .gap_1()
                            .rounded_lg()
                            .border_1()
                            .border_color(theme.border)
                            .child(div().font_semibold().child(if denied {
                                "Profile block · All agents"
                            } else {
                                "Earlier approval · Inactive"
                            }))
                            .child(key.clone())
                            .when(!denied, |r| {
                                r.child("Previous origin grants no longer allow changes.")
                            })
                            .child(
                                div()
                                    .flex()
                                    .flex_wrap()
                                    .gap_1()
                                    .when_some(narrow, |r, epoch| {
                                        r.child(
                                            Button::new(("narrow-legacy", n))
                                                .small()
                                                .outline()
                                                .label("Only this app · Reads")
                                                .on_click(cx.listener(move |app, _, _, cx| {
                                                    let before =
                                                        app.settings.permissions.rules.clone();
                                                    app.trust_current(
                                                        who,
                                                        epoch,
                                                        Lifetime::Profile,
                                                        Access::Reads,
                                                        None,
                                                        cx,
                                                    );
                                                    if app.settings.permissions.rules != before {
                                                        app.settings
                                                            .approved_origins
                                                            .remove(&legacy);
                                                        app.save_settings();
                                                    }
                                                })),
                                        )
                                    })
                                    .child(
                                        Button::new(("remove-origin", n))
                                            .small()
                                            .outline()
                                            .label(if denied { "Unblock" } else { "Remove" })
                                            .on_click(cx.listener(move |app, _, _, cx| {
                                                if !old {
                                                    app.settings
                                                        .permissions
                                                        .blocked_sites
                                                        .remove(&remove);
                                                } else if denied {
                                                    app.settings.denied_origins.remove(&remove);
                                                } else {
                                                    app.settings.approved_origins.remove(&remove);
                                                }
                                                if !app.save_settings() {
                                                    if !old {
                                                        app.settings
                                                            .permissions
                                                            .blocked_sites
                                                            .insert(remove.clone());
                                                    } else if denied {
                                                        app.settings
                                                            .denied_origins
                                                            .insert(remove.clone());
                                                    } else {
                                                        app.settings
                                                            .approved_origins
                                                            .insert(remove.clone());
                                                    }
                                                    app.permission_save_warning(false, cx);
                                                }
                                                app.sync_mcp_hub();
                                                cx.notify();
                                            })),
                                    ),
                            ),
                    );
                    n += 1;
                }
            }
        }
        if n == 0 {
            rows = rows.child(
                div()
                    .py_2()
                    .text_color(theme.muted_foreground)
                    .child("No matching rules."),
            );
        }
        rows.child(div().text_color(theme.muted_foreground).child("Session rules end when Ternlet exits. Task and conversation rules appear only in their chat.")).into_any_element()
    }
}
