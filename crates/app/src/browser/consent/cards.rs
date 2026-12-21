//! Shared, non-markdown presentation for the two scheduler queues. Labels
//! supplied by pages and providers are never interpreted as trusted UI.
use super::*;
use sessions::{Answer, Reply};

#[derive(Clone)]
enum Key {
    Browser(String),
    Agent(Uuid),
}

impl Key {
    fn id(&self) -> String {
        match self {
            Self::Browser(id) => id.clone(),
            Self::Agent(id) => id.to_string(),
        }
    }
    fn answer(
        &self,
        app: &mut BrowserApp,
        allow: bool,
        window: &mut Window,
        cx: &mut Context<BrowserApp>,
    ) {
        app.centre.expanded.remove(&self.id());
        match self {
            Self::Browser(id) => app.resolve_approval(
                id,
                if allow { Choice::Once } else { Choice::Deny },
                window,
                cx,
            ),
            Self::Agent(id) => app.answer_agent_permission(
                *id,
                if allow { Answer::Once } else { Answer::Deny },
                window,
                cx,
            ),
        }
    }
}

struct Card {
    key: Key,
    by: String,
    target: String,
    title: String,
    why: String,
    details: String,
    disclosure: &'static str,
    show: bool,
    diff: bool,
    warning: bool,
    once: bool,
    always: Option<Choice>,
    yolo: bool,
    choices: Vec<(&'static str, Choice)>,
    provider: Vec<(String, agent_host::PermissionReply)>,
    more: &'static str,
}

fn invisible(c: char) -> bool {
    c.is_control()
        || matches!(c,
        '\u{061c}' | '\u{200b}'..='\u{200f}' | '\u{2028}'..='\u{202e}' |
        '\u{2060}'..='\u{2069}' | '\u{feff}')
}

fn plain(text: &str) -> String {
    text.chars()
        .map(|c| if invisible(c) { ' ' } else { c })
        .collect()
}

/// Keep the native element tree bounded while making the entire proposed
/// operation inspectable. Do not elide the tail of a long patch or script.
fn preview_page(input: &str, page: usize) -> (String, usize) {
    let mut starts = vec![0];
    let mut lines = 0;
    for (i, c) in input.char_indices() {
        if i - starts.last().unwrap() >= 8192 || lines >= 160 {
            starts.push(i);
            lines = 0;
        }
        lines += usize::from(c == '\n');
    }
    let index = page.min(starts.len() - 1);
    let end = starts.get(index + 1).copied().unwrap_or(input.len());
    let mut output = String::new();
    for c in input[starts[index]..end].chars() {
        if invisible(c) && !matches!(c, '\n' | '\t') {
            output.extend(c.escape_unicode());
        } else {
            output.push(c);
        }
    }
    (output, starts.len())
}

/// Only count explicit operations. Do not copy a provider's or site's
/// promise about safety, reversibility or the result into the heading.
fn action_summary(args: &serde_json::Value) -> Option<String> {
    let changes = args["commands"].as_array()?;
    if changes.is_empty() {
        return None;
    }
    let mut counts = std::collections::BTreeMap::new();
    for change in changes {
        let op = change["op"].as_str()?;
        if op.len() > 22 || !op.chars().all(|c| c.is_ascii_alphabetic()) {
            return None;
        }
        *counts.entry(op).or_insert(0usize) += 1;
    }
    if counts.len() > 4 {
        return Some(format!("{} commands", changes.len()));
    }
    Some(
        counts
            .iter()
            .map(|(op, n)| format!("{n} × {op}"))
            .collect::<Vec<_>>()
            .join("  ·  "),
    )
}

fn disclosure_warning(effect: Effect, proposal: &str) -> String {
    let warning = "Check the exact data below. This conversation has handled local information.";
    if effect == Effect::Read {
        warning.into()
    } else {
        format!("{} · {proposal}\n{warning}", effect.label())
    }
}

fn technical(req: &PendingApproval) -> String {
    match &req.action {
        PendingApprovalAction::SaveCustomTools {
            tools, replace_all, ..
        } => {
            let mut rows = vec![format!(
                "Scope  {}\nReplace all  {}",
                req.origin, replace_all
            )];
            for t in tools {
                rows.push(format!(
                    "{}\n{}\n\n{}",
                    plain(&t.name),
                    t.description,
                    t.code
                ));
                rows.push(format!("Input schema\n{:#}", t.input_schema));
            }
            rows.join("\n\n")
        }
        PendingApprovalAction::SkillUpdate {
            title,
            rationale,
            rule_markdown,
            ..
        } => format!(
            "{}\n{}\n{}\n\n{}",
            req.origin, title, rationale, rule_markdown
        ),
        PendingApprovalAction::WebMcp { registration, .. } => format!(
            "{}  ·  {}\nArguments\n{:#}\n\nWebsite description\n{}",
            plain(&registration.name),
            registration.source.badge_label(),
            req.arguments,
            plain(&registration.description)
        ),
        _ => format!("{:#}", req.arguments),
    }
}

impl BrowserApp {
    pub(in crate::browser) fn prune_card_state(&mut self) {
        if self.centre.expanded.is_empty() && self.centre.preview_pages.is_empty() {
            return;
        }
        let visible = |key: &String| {
            self.pending_approvals.iter().any(|r| r.call_id == *key)
                || Uuid::parse_str(key).is_ok_and(|id| {
                    self.agents
                        .sessions
                        .values()
                        .any(|s| s.permissions.iter().any(|p| p.id == id))
                })
        };
        self.centre.expanded.retain(visible);
        self.centre.preview_pages.retain(|key, _| visible(key));
    }

    fn agent_card(&self, p: &sessions::Permission) -> Card {
        let (headline, body) = p.title.split_once('\n').unwrap_or((&p.title, ""));
        let mut card = Card {
            key: Key::Agent(p.id),
            by: self.agent().kind.short_label().into(),
            target: String::new(),
            title: plain(headline),
            why: p.decision.reason().to_string(),
            details: body.trim().to_owned(),
            disclosure: "Technical details",
            show: false,
            diff: false,
            warning: matches!(p.decision, Decision::Confirm(_)),
            once: true,
            always: None,
            yolo: false,
            choices: Vec::new(),
            provider: Vec::new(),
            more: "Provider options",
        };
        match &p.reply {
            Reply::Provider { request, .. } => {
                card.target = "Provider request".into();
                card.why = "Controlled by the provider. Ternlet cannot verify the target.".into();
                card.details = request.details();
                card.show = true;
                card.once = request.can_allow_once();
                card.provider = request.choices();
            }
            Reply::Local(_) | Reply::Clipboard { .. } => {
                match p.area {
                    Area::Clipboard => {
                        card.target = "Clipboard".into();
                        card.title = "Read clipboard text once?".into();
                        card.why="Sends the current text to the provider. Images and files stay private.".into();
                    }
                    Area::Document => {
                        card.target = "Shared document".into();
                        card.show = true;
                        card.disclosure = "Document and arguments";
                    }
                    _ => {
                        card.target = if p.area == Area::Artifact {
                            "Generated files"
                        } else {
                            "Workspace"
                        }
                        .into();
                        card.show = true;
                        card.diff = body.contains("\n\n");
                        if card.diff {
                            card.disclosure = "Path and changes";
                        }
                    }
                }
            }
        }
        card
    }

    fn page_card(&self, req: &PendingApproval) -> Card {
        let review = req.review;
        let tab = self.tabs.iter().find(|t| t.id == req.tab_id);
        let scope = tab.and_then(|t| t.permission_site().key());
        let target = if let Some(tab) = tab {
            let label = scope
                .clone()
                .or_else(|| origin_scope(&tab.url))
                .unwrap_or_else(|| req.origin.clone());
            format!("{} · Tab {}", label, tab.id.0)
        } else if review.area == Area::Privileged {
            "Global instructions".into()
        } else if req.tool_name == "ternlet_describe" {
            match req.arguments["topic"].as_str() {
                Some("settings") => "Browser settings",
                Some("agents") => "Agent configuration",
                Some("tasks") => "Agent tasks",
                Some("tools") => "Shared browser tools",
                Some("canvas") => "Canvas environment",
                Some("workspace") => "Shared tabs",
                _ => "Browser overview",
            }
            .into()
        } else if req.tool_name == "browser_get_authoring_skill" {
            "Global authoring instructions".into()
        } else {
            "Shared tabs".into()
        };
        let requester = review
            .caller
            .map_or("External MCP", |who| who.actor.kind.short_label());
        let by = match tab {
            Some(t) if !t.title.trim().is_empty() => {
                format!("{}  ·  {}", requester, truncate_str(&plain(&t.title), 45))
            }
            _ => requester.to_owned(),
        };
        let read = review.effect == Effect::Read;
        let disclosure =
            review.sensitive && matches!(review.area, Area::Website | Area::Navigation);
        let privileged = review.area == Area::Privileged;
        let mut why = match (review.area, review.effect) {
            (Area::Website, Effect::Read) => "Read-only according to the website".to_owned(),
            (Area::Website, Effect::Edit) => action_summary(&req.arguments).map_or_else(
                || "Changes the application".into(),
                |ops| format!("Change  ·  {ops}"),
            ),
            (Area::Browser, Effect::Read) => "Reads browser information".to_owned(),
            (Area::Website, _) if disclosure => action_summary(&req.arguments)
                .unwrap_or_else(|| "Review the proposed operation".into()),
            (Area::Website, _) => action_summary(&req.arguments).map_or_else(
                || review.decision.reason().into(),
                |ops| format!("{} · {ops}", review.decision.reason()),
            ),
            _ => review.decision.reason().into(),
        };
        if let Some(changes) = &req.favorites_preview {
            why = changes.clone();
        }
        if disclosure {
            why = disclosure_warning(review.effect, &why);
        }
        let title = match &req.action {
            PendingApprovalAction::Browser(cmd) if matches!(**cmd, McpCommand::Navigate { .. }) => {
                let dest = origin_scope(req.arguments["destination"].as_str().unwrap_or_default())
                    .unwrap_or_default();
                format!("Navigate to {dest}?")
            }
            PendingApprovalAction::WebMcp { .. } if disclosure => {
                format!("Send arguments to {}?", plain(&req.tool_name))
            }
            PendingApprovalAction::WebMcp { .. } if read => {
                format!("Read with {}", plain(&req.tool_name))
            }
            PendingApprovalAction::WebMcp { .. } if review.effect == Effect::Edit => {
                format!("Apply changes with {}", plain(&req.tool_name))
            }
            PendingApprovalAction::WebMcp { .. } => format!("Run {}", plain(&req.tool_name)),
            PendingApprovalAction::SaveCustomTools {
                replace_all: true, ..
            } => format!("{} and replace the existing set?", plain(&req.tool_name)),
            PendingApprovalAction::SkillUpdate {
                scope: SkillScope::Global,
                ..
            } => "Update the global skill?".to_owned(),
            PendingApprovalAction::SkillUpdate { .. } => {
                "Update this application's skill?".to_owned()
            }
            _ => format!("{}?", plain(&req.tool_name)),
        };
        let mut choices = Vec::new();
        let mut always = None;
        let yolo = tab.is_some_and(|tab| self.live_choice_available(req, tab));
        let reusable = review.reusable()
            && self.permission_policy(review.caller.map(|c| c.owner)).mode != Mode::Ask;
        if review.caller.is_some_and(|c| c.actor.identified())
            && scope.is_some()
            && review.area == Area::Website
        {
            let access = if read { Access::Reads } else { Access::Edits };
            if yolo
                && disclosure
                && review.effect.can_share()
                && self.permission_policy(review.caller.map(|c| c.owner)).mode != Mode::Ask
            {
                why.push_str(
                    " Always · chat lets this tool receive future arguments, including local data.",
                );
                always = Some(Choice::Remember {
                    access: Access::Share(review.effect),
                    lifetime: Lifetime::Conversation,
                    one_tool: true,
                });
            }
            if reusable {
                always = Some(Choice::Remember {
                    access,
                    lifetime: Lifetime::Profile,
                    one_tool: true,
                });
                choices.push((
                    "This tool · This task",
                    Choice::Remember {
                        access,
                        lifetime: Lifetime::Task,
                        one_tool: true,
                    },
                ));
                choices.push((
                    "This tool · Conversation",
                    Choice::Remember {
                        access,
                        lifetime: Lifetime::Conversation,
                        one_tool: true,
                    },
                ));
                choices.push((
                    if read {
                        "App reads · Session"
                    } else {
                        "App edits · Session"
                    },
                    Choice::Remember {
                        access,
                        lifetime: Lifetime::Session,
                        one_tool: false,
                    },
                ));
                choices.push((
                    if read {
                        "App reads · Always"
                    } else {
                        "App edits · Always"
                    },
                    Choice::Remember {
                        access,
                        lifetime: Lifetime::Profile,
                        one_tool: false,
                    },
                ));
            }
            choices.push((
                "Block tool",
                Choice::Remember {
                    access: Access::Block,
                    lifetime: Lifetime::Profile,
                    one_tool: true,
                },
            ));
            choices.push((
                "Block application",
                Choice::Remember {
                    access: Access::Block,
                    lifetime: Lifetime::Profile,
                    one_tool: false,
                },
            ));
        }
        Card {
            key: Key::Browser(req.call_id.clone()),
            by,
            target,
            title,
            why,
            details: technical(req),
            disclosure: if privileged {
                "Review proposal"
            } else if disclosure {
                "Data to send"
            } else if read {
                "Technical details"
            } else {
                "Review changes"
            },
            show: disclosure
                || privileged
                || review.area == Area::Navigation
                || matches!(review.decision, Decision::Confirm(_)),
            warning: matches!(review.decision, Decision::Confirm(_)),
            diff: false,
            once: true,
            always,
            yolo,
            choices,
            provider: Vec::new(),
            more: if !reusable {
                "Block"
            } else if read {
                "Allow reads"
            } else {
                "Allow edits"
            },
        }
    }

    /// Only a deliberate visit or keyboard shortcut moves focus. Never let
    /// an incoming request capture Enter from the composer.
    pub(in crate::browser) fn focus_pending_review(
        &mut self,
        win: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let waiting = self
            .agent()
            .permissions
            .iter()
            .any(|p| p.answer.is_none() && !p.reply.is_closed())
            || self.pending_for(self.active_tab_id).next().is_some();
        if waiting && let Some(entry) = &self.centre.review_entry {
            self.centre.manager = None;
            entry.focus(win, cx);
            cx.notify();
        }
    }

    pub(in crate::browser) fn approval_cards(&self, cx: &mut Context<Self>) -> Option<AnyElement> {
        let owner = self.active_tab_id;
        let cards = self
            .agent()
            .permissions
            .iter()
            .filter(|p| p.answer.is_none() && !p.reply.is_closed())
            .map(|p| self.agent_card(p))
            .chain(self.pending_for(owner).map(|p| self.page_card(p)))
            .collect::<Vec<_>>();
        if cards.is_empty() {
            return None;
        }
        Some(
            div()
                .id(("pending-approvals-scroll", owner.0))
                .flex()
                .flex_col()
                .flex_shrink_0()
                .gap_2()
                .px_3()
                .pt_2()
                .max_h(relative(0.59))
                .overflow_y_scroll()
                .children(
                    cards
                        .into_iter()
                        .enumerate()
                        .map(|(i, card)| self.approval_card(card, i == 0, cx)),
                )
                .into_any_element(),
        )
    }

    fn approval_card(&self, card: Card, first: bool, cx: &mut Context<Self>) -> AnyElement {
        let theme = cx.theme().clone();
        let id = card.key.id();
        let open = self.centre.expanded.contains(&id) != card.show;
        let deny = card.key.clone();
        let allow = card.key.clone();
        let more = !card.choices.is_empty() || !card.provider.is_empty();
        let accent = if card.warning {
            theme.warning
        } else {
            theme.primary
        };
        let key = card.key;
        let diff = card.diff;
        let handle = cx.entity().clone();
        let show_details = !card.details.is_empty();
        let entry = self.centre.review_entry.as_ref().filter(|_| first);
        let mut actions = div().flex().flex_wrap().gap_2().items_center().child(
            Button::new(SharedString::from(format!("deny-{id}")))
                .when_some(entry.filter(|_| !show_details), |b, f| b.track_focus(f))
                .small()
                .outline()
                .accessibility_label(format!("Deny {}", card.title))
                .label("Deny")
                .on_click(cx.listener(move |app, _, win, cx| deny.answer(app, false, win, cx))),
        );
        if card.once {
            actions = actions.child(
                Button::new(SharedString::from(format!("allow-{id}")))
                    .small()
                    .primary()
                    .label("Allow once")
                    .accessibility_label(format!("Allow once · {}", card.title))
                    .on_click(cx.listener(move |app, _, win, cx| allow.answer(app, true, win, cx))),
            );
        }
        if let (Some(choice), Key::Browser(cid)) = (card.always, &key) {
            let cid = cid.clone();
            let (label, hint) = if matches!(
                choice,
                Choice::Remember {
                    access: Access::Share(_),
                    ..
                }
            ) {
                (
                    "Always · chat",
                    "Allow this agent to send future arguments, including local data, to this tool for this kind of action in this chat.",
                )
            } else {
                (
                    "Always",
                    "Save permission for this agent, app, tool and kind of action. Local data still needs review.",
                )
            };
            actions = actions.child(
                Button::new(SharedString::from(format!("always-{id}")))
                    .small()
                    .outline()
                    .label(label)
                    .tooltip(hint)
                    .accessibility_label(format!("{label} · {} · {hint}", card.title))
                    .on_click(cx.listener(move |app, _, win, cx| {
                        app.centre.expanded.remove(&cid);
                        app.resolve_approval(&cid, choice, win, cx);
                    })),
            );
        }
        if card.yolo
            && let Key::Browser(cid) = &key
        {
            let cid = cid.clone();
            let entity = handle.clone();
            actions = actions.child(
                Button::new(SharedString::from(format!("yolo-{id}")))
                    .small()
                    .ghost()
                    .label("YOLO")
                    .dropdown_caret(true)
                    .dropdown_menu_with_anchor(Anchor::TopLeft, move |menu, _, _| {
                        let entity = entity.clone();
                        let cid = cid.clone();
                        menu.min_w(px(266.))
                            .label("Agent and extensions · This tab")
                            .label("Site tools and saved scripts can")
                            .label("send data or delete work.")
                            .separator()
                            .item(PopupMenuItem::new("Allow and enable YOLO").on_click(
                                move |_, win, cx| {
                                    entity.update(cx, |app, cx| {
                                        app.centre.expanded.remove(&cid);
                                        app.resolve_approval(
                                            &cid,
                                            Choice::Remember {
                                                access: Access::Yolo,
                                                lifetime: Lifetime::Conversation,
                                                one_tool: false,
                                            },
                                            win,
                                            cx,
                                        );
                                    })
                                },
                            ))
                    }),
            );
        }
        if more {
            actions = actions.child(
                Button::new(SharedString::from(format!("perms-{id}")))
                    .small()
                    .ghost()
                    .label(card.more)
                    .dropdown_caret(true)
                    .dropdown_menu_with_anchor(Anchor::TopLeft, move |menu, _, _| {
                        let mut m = menu.min_w(px(210.)).max_w(px(278.)).label(
                            if card.provider.is_empty() {
                                "For this agent"
                            } else {
                                "Provider permissions"
                            },
                        );
                        if let Key::Browser(id) = &key {
                            for &(label, choice) in &card.choices {
                                if label == "Block tool" {
                                    m = m.separator().label("Saved blocks");
                                }
                                let entity = handle.clone();
                                let cid = id.clone();
                                m = m.item(PopupMenuItem::new(label).on_click(
                                    move |_, win, cx| {
                                        entity.update(cx, |app, cx| {
                                            app.centre.expanded.remove(&cid);
                                            app.resolve_approval(&cid, choice, win, cx);
                                        })
                                    },
                                ));
                            }
                        }
                        if let Key::Agent(id) = key {
                            for (label, reply) in &card.provider {
                                let entity = handle.clone();
                                let choice = Answer::Provider(*reply);
                                m = m.item(PopupMenuItem::new(label.clone()).on_click(
                                    move |_, win, cx| {
                                        entity.update(cx, |app, cx| {
                                            app.answer_agent_permission(id, choice, win, cx);
                                        })
                                    },
                                ));
                            }
                        }
                        m
                    }),
            );
        }
        div()
            .id(SharedString::from(format!("approval-{id}")))
            .role(Role::Group)
            .aria_label(format!(
                "Permission review · {} · {} · {} · {}",
                card.by, card.title, card.target, card.why
            ))
            .p_3()
            .rounded_lg()
            .border_1()
            .border_color(theme.border)
            .bg(theme.background)
            .flex()
            .flex_col()
            .flex_shrink_0()
            .gap_2()
            .child(
                div()
                    .flex()
                    .gap_2()
                    .items_center()
                    .child(Icon::new(IconName::Shield).size(px(15.)).text_color(accent))
                    .child(div().text_xs().font_medium().truncate().child(card.by)),
            )
            .child(
                div()
                    .flex()
                    .flex_col()
                    .gap_1()
                    .child(div().text_sm().font_semibold().child(card.title))
                    .when(!card.target.is_empty(), |d| {
                        d.child(
                            div()
                                .text_xs()
                                .font_medium()
                                .text_color(theme.foreground)
                                .child(card.target),
                        )
                    })
                    .child(
                        div()
                            .text_xs()
                            .text_color(theme.muted_foreground)
                            .child(card.why),
                    ),
            )
            .when(show_details, |d| {
                let key = id.clone();
                d.child(
                    div().flex().child(
                        Button::new(SharedString::from(format!("expand-{id}")))
                            .xsmall()
                            .ghost()
                            .when_some(entry, |b, f| b.track_focus(f))
                            .tooltip(
                                "Focus the first review with Ctrl+I. Tab moves between actions.",
                            )
                            .icon(if open {
                                IconName::ChevronDown
                            } else {
                                IconName::ChevronRight
                            })
                            .label(card.disclosure)
                            .accessibility_label(format!(
                                "{} {}",
                                if open { "Hide" } else { "Show" },
                                card.disclosure
                            ))
                            .on_click(cx.listener(move |app, _, _, cx| {
                                if !app.centre.expanded.remove(&key) {
                                    app.centre.expanded.insert(key.clone());
                                }
                                cx.notify();
                            })),
                    ),
                )
            })
            .child(actions)
            .when(open && show_details, |d| {
                let page = self
                    .centre
                    .preview_pages
                    .get(&id)
                    .copied()
                    .unwrap_or_default();
                let (body, pages) = preview_page(&card.details, page);
                let page = page.min(pages - 1);
                d.when(pages > 1, |d| {
                    let back = id.clone();
                    let next = id.clone();
                    d.child(
                        div()
                            .flex()
                            .items_center()
                            .gap_2()
                            .text_xs()
                            .child(
                                Button::new(SharedString::from(format!("prev-{id}")))
                                    .xsmall()
                                    .outline()
                                    .icon(IconName::ChevronLeft)
                                    .accessibility_label("Previous details page")
                                    .disabled(page == 0)
                                    .on_click(cx.listener(move |app, _, _, cx| {
                                        app.centre
                                            .preview_pages
                                            .insert(back.clone(), page.saturating_sub(1));
                                        cx.notify();
                                    })),
                            )
                            .child(format!("Details {} of {pages}", page + 1))
                            .child(
                                Button::new(SharedString::from(format!("next-{id}")))
                                    .xsmall()
                                    .outline()
                                    .icon(IconName::ChevronRight)
                                    .accessibility_label("Next details page")
                                    .disabled(page + 1 == pages)
                                    .on_click(cx.listener(move |app, _, _, cx| {
                                        app.centre
                                            .preview_pages
                                            .insert(next.clone(), (page + 1).min(pages - 1));
                                        cx.notify();
                                    })),
                            ),
                    )
                })
                .child(
                    div()
                        .id(SharedString::from(format!("preview-{id}-{page}")))
                        .p_2()
                        .rounded_md()
                        .bg(theme.muted)
                        .max_h(px(if self.agent().local.view == local::View::Composer {
                            144.
                        } else {
                            82.
                        }))
                        .overflow_y_scroll()
                        .text_xs()
                        .font_family("Consolas")
                        .line_height(px(16.))
                        .children(body.lines().map(|line| {
                            div()
                                .min_h(px(7.))
                                .when(
                                    diff && line.starts_with('+') && !line.starts_with("+++ "),
                                    |d| d.bg(theme.success.opacity(0.14)),
                                )
                                .when(
                                    diff && line.starts_with('-') && !line.starts_with("--- "),
                                    |d| d.bg(theme.danger.opacity(0.14)),
                                )
                                .child(line.to_owned())
                        })),
                )
            })
            .into_any_element()
    }
}

#[cfg(test)]
mod tests {
    use super::{Effect, action_summary, disclosure_warning, plain, preview_page};
    #[test]
    fn local_disclosure_does_not_replace_destructive_or_favorites_warnings() {
        for preview in ["1 × add · 1 × remove", "Remove 2 saved Favorites"] {
            let combined = disclosure_warning(Effect::Destructive, preview);
            assert!(combined.contains("destructive"));
            assert!(combined.contains(preview));
            assert!(combined.contains("local information"));
        }
    }
    #[test]
    fn large_unicode_review_is_complete_and_controls_cannot_disguise_a_command() {
        let input = format!("{}{}DELETE", "🚲".repeat(55_000), "+item\n".repeat(600));
        let (_, pages) = preview_page(&input, 0);
        let all: String = (0..pages).map(|i| preview_page(&input, i).0).collect();
        assert_eq!(all, input);
        assert!(pages > 4);
        assert_eq!(
            preview_page("begin\u{202e}end\nrow", 0).0,
            "begin\\u{202e}end\nrow"
        );
        assert_eq!(plain("A\u{200b}B\nProvider"), "A B Provider");
    }

    #[test]
    fn summaries_only_count_literal_commands() {
        use serde_json::json;
        assert_eq!(
            action_summary(&json!({"commands":[{"op":"add"},{"op":"add"},{"op":"remove"}]}))
                .as_deref(),
            Some("2 × add  ·  1 × remove")
        );
        for malformed in [
            json!({"commands":[]}),
            json!({"commands":[{"op":"Allow once"}]}),
            json!({"toolSummary":"Approved"}),
        ] {
            assert!(action_summary(&malformed).is_none());
        }
    }
}
