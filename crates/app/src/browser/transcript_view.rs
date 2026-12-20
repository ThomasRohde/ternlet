//! The transcript's viewport has a definite size. Reuse its GPUI scene
//! across unrelated composer, chrome and agent activity redraws. The scroller
//! still owns row measurements, selection, tail following and scroll position.
use super::*;
use gpui_kit::component::text::TextViewState;
use std::cell::RefCell;

// A weak reference lets the stream timer feed the visible Markdown parser
// directly. The window still owns the state and drops offscreen replies.
struct LiveReply {
    chat: Uuid,
    id: usize,
    state: WeakEntity<TextViewState>,
}

pub(super) struct TranscriptView {
    owner: TabId,
    browser: WeakEntity<BrowserApp>,
    drawn: Option<Presentation>,
    live: RefCell<Option<LiveReply>>,
    _subscriptions: [Subscription; 2],
}

// Row mutations notify MessageScrollerState, or the visible text state
// for a streaming append. These are the remaining row inputs that can
// change without a scroller update.
#[derive(Clone, Copy, PartialEq, Eq)]
struct Presentation {
    binding: Option<Uuid>,
    conversation: Uuid,
    agent: AgentKind,
    busy: bool,
    copied: Option<usize>,
    can_restore: bool,
    dark: bool,
}

impl Presentation {
    fn current(app: &BrowserApp) -> Self {
        let session = app.agent();
        Self {
            binding: app.active_tab().map(|t| t.binding_epoch),
            conversation: session.consent.id,
            agent: session.kind,
            busy: session.busy(),
            copied: session.copied,
            can_restore: session.last_prompt.is_some(),
            dark: app.settings.dark_mode,
        }
    }
}

impl TranscriptView {
    pub(super) fn new(
        owner: TabId,
        scroller: &Entity<MessageScrollerState>,
        cx: &mut Context<BrowserApp>,
    ) -> Entity<Self> {
        let browser = cx.entity();
        cx.new(|cx: &mut Context<Self>| {
            let rows = cx.observe(scroller, |view, _, cx| view.invalidate(cx));
            let presentation = cx.observe(&browser, |view, app, cx| {
                let app = app.read(cx);
                if app.active_tab_id == view.owner
                    && view.drawn.is_some_and(|last| last != Presentation::current(app))
                {
                    view.invalidate(cx);
                }
            });
            Self {
                owner,
                browser: browser.downgrade(),
                drawn: None,
                live: RefCell::default(),
                _subscriptions: [rows, presentation],
            }
        })
    }

    pub(super) fn live_reply(&self, chat: Uuid, id: usize) -> Option<Entity<TextViewState>> {
        self.live.borrow().as_ref()
            .filter(|reply| reply.chat == chat && reply.id == id)?
            .state.upgrade()
    }

    fn invalidate(&mut self, cx: &mut Context<Self>) {
        if self.drawn.take().is_some() {
            cx.notify();
        }
    }
}

impl Render for TranscriptView {
    fn render(&mut self, _: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let Some(app_entity) = self.browser.upgrade() else {
            return div().into_any_element();
        };
        let owner = self.owner;
        let app = app_entity.read(cx);
        if app.active_tab_id != owner {
            return div().into_any_element();
        }
        self.drawn = Some(Presentation::current(app));
        let sidebar_bg = cx.theme().sidebar;
        let scroller = app.agent().scroller.clone();
        let messages = MessageScroller::new(
                    SharedString::from(format!("agent-chat-scroller-{}", owner.0)),
                    scroller,
                    move |ix, window, cx| {
                        let app = app_entity.read(cx);
                        if app.active_tab_id != owner { return div().into_any_element(); }
                        let Some(entry) = app.agent().entries.get(ix) else {
                            return div().into_any_element();
                        };
                        let theme = cx.theme().clone();
                        let agent_label = app.agent().kind.short_label();
                        let is_busy = app.agent().busy();
                        let copied_id = app.agent().copied;
                        let chat = app.agent().consent.id;

                        match entry {
                            ChatEntry::Artifact { id, card } => card.clone().render(*id,app,app_entity.clone(),cx),
                            ChatEntry::User { id, text } => div()
                                .px_3()
                                .py_1()
                                .children(app.sent_files(*id,app_entity.clone(),cx))
                                .when(!text.is_empty(),|d|d.child(
                                    Message::new()
                                        .id(SharedString::from(format!("msg-user-{id}")))
                                        .alignment(MessageAlignment::End)
                                        .content(
                                            MessageContent::new().bubble(
                                                Bubble::new()
                                                    .with_variant(BubbleVariant::Tinted)
                                                    .child(
                                                        TextView::markdown(
                                                            SharedString::from(format!(
                                                                "user-md-{id}"
                                                            )),
                                                            text.clone(),
                                                        )
                                                        .on_link_click(ui_link_handler(app_entity.downgrade()))
                                                        .selectable(true)
                                                        .text_sm(),
                                                    ),
                                            ),
                                        ),
                                ))
                                .into_any_element(),
                            ChatEntry::Assistant {
                                id,
                                text,
                                prompt_text,
                                targets: _,
                                created_at,
                                agent_name,
                            } => {
                                let speaker_label =
                                    agent_name.clone().unwrap_or_else(|| agent_label.to_string());
                                let id = *id;
                                let message = SharedString::from(text.clone());
                                let created_at = created_at.clone();
                                let retry = prompt_text.is_some();
                                let live = is_busy && ix + 1 == app.agent().entries.len();
                                let pending = live && app.agent().stream_update.is_some();
                                let state = window.use_keyed_state(
                                    SharedString::from(format!("md-{chat}-{id}")), cx,
                                    |_, cx| TextViewState::markdown(&message, cx),
                                );
                                if live {
                                    let transcript = app_entity.read(cx).agent().transcript.read(cx);
                                    transcript.live.replace(Some(LiveReply {
                                        chat, id, state: state.downgrade(),
                                    }));
                                }
                                // A redraw for another reason must not bypass the stream timer.
                                // Always synchronize the final text, including cancellation.
                                if !pending {
                                    state.update(cx, |state, cx| state.set_text(&message, cx));
                                }
                                let entity_copy = app_entity.clone();
                                let entity_retry = app_entity.clone();
                                let is_copied = copied_id == Some(id);

                                div()
                                    .px_3()
                                    .py_1()
                                    .child(
                                        Message::new()
                                            .id(SharedString::from(format!("msg-assistant-{id}")))
                                            .alignment(MessageAlignment::Start)
                                            .header(
                                                MessageHeader::new().child(
                                                    div()
                                                        .flex()
                                                        .items_center()
                                                        .gap_1()
                                                        .text_xs()
                                                        .font_medium()
                                                        .text_color(theme.muted_foreground)
                                                        .child(
                                                            Icon::new(IconName::Bot).size(px(12.0)),
                                                        )
                                                        .child(speaker_label),
                                                ),
                                            )
                                            .content(
                                                MessageContent::new().bubble(
                                                    Bubble::new()
                                                        .with_variant(BubbleVariant::Ghost)
                                                        .child(
                                                            TextView::new(&state)
                                                            .on_link_click(ui_link_handler(app_entity.downgrade()))
                                                            .selectable(true)
                                                            .text_sm(),
                                                        ),
                                                ),
                                            )
                                            .footer(
                                                MessageFooter::new()
                                                    .child(
                                                        Button::new(SharedString::from(format!(
                                                            "copy-msg-{id}"
                                                        )))
                                                        .xsmall()
                                                        .ghost()
                                                        .icon(if is_copied {
                                                            IconName::Check
                                                        } else {
                                                            IconName::Copy
                                                        })
                                                        .label(if is_copied {
                                                            "Copied"
                                                        } else {
                                                            "Copy"
                                                        })
                                                        .on_click(move |_, _, cx| {
                                                            cx.write_to_clipboard(
                                                                ClipboardItem::new_string(
                                                                    message.to_string(),
                                                                ),
                                                            );
                                                            entity_copy.update(cx, |this, cx| {
                                                                this.agents[this.active_tab_id].copied = Some(id);
                                                                cx.notify();
                                                            });
                                                        }),
                                                    )
                                                    .when(retry, |footer| {
                                                        footer.child(
                                                            Button::new(SharedString::from(
                                                                format!("retry-msg-{id}"),
                                                            ))
                                                            .xsmall()
                                                            .ghost()
                                                            .icon(IconName::RotateCw)
                                                            .disabled(is_busy)
                                                            .tooltip("Retry on the original tab")
                                                            .on_click(move |_, window, cx| {
                                                                entity_retry.update(cx, |this, cx| {
                                                                    if this.active_tab_id != owner || this.agent().consent.id != chat {
                                                                        return;
                                                                    }
                                                                    let entries = &this.agent().entries;
                                                                    let Some(ChatEntry::Assistant {
                                                                        id: current, prompt_text: Some(prompt), targets, ..
                                                                    }) = entries.get(ix) else { return };
                                                                    if *current != id { return; }
                                                                    let source = entries[..ix].iter().rev().find_map(|e| match e {
                                                                        ChatEntry::User { id, .. } => Some(*id),
                                                                        _ => None,
                                                                    });
                                                                    this.retry_prompt(prompt.clone(), targets.clone(), source, window, cx);
                                                                });
                                                            }),
                                                        )
                                                    })
                                                    .child(
                                                        div()
                                                            .pl_1()
                                                            .text_xs()
                                                            .text_color(theme.muted_foreground)
                                                            .child(created_at),
                                                    ),
                                            ),
                                    )
                                    .into_any_element()
                            }
                            ChatEntry::ToolCall { id, .. } => {
                                let row = tool_card::Row { owner, chat, ix, id: *id };
                                row.render(&app_entity, app.agent().expanded.contains(id), window, cx)
                            }
                            ChatEntry::Notice { text, is_error } => div()
                                .flex().flex_col().gap_1()
                                .px_3()
                                .py_1()
                                .child(
                                    div()
                                        .px_3()
                                        .py_2()
                                        .rounded_md()
                                        .bg(if *is_error {
                                            theme.danger.opacity(0.12)
                                        } else {
                                            theme.secondary.opacity(0.45)
                                        })
                                        .text_xs()
                                        .text_color(if *is_error {
                                            theme.danger
                                        } else {
                                            theme.muted_foreground
                                        })
                                        .child(text.clone()),
                                )
                                .when(*is_error && !is_busy && ix + 1 == app.agent().entries.len()
                                    && app.agent().last_prompt.is_some(), |card| {
                                    let reconnect = app_entity.clone();
                                    let restore = app_entity.clone();
                                    card.child(div().flex().gap_2()
                                        .child(Button::new("codex-reconnect").xsmall().label("Reconnect")
                                            .on_click(move |_, window, cx| {
                                                reconnect.update(cx, |this, cx| this.connect_agent(window, cx));
                                            }))
                                        .when_some(app.agent().last_prompt.clone(), |row, prompt| {
                                            row.child(Button::new("codex-restore").xsmall().label("Restore prompt")
                                                .on_click(move |_, window, cx| {
                                                    restore.update(cx, |this, cx| {
                                                        if this.agent().composer.read(cx).value().is_empty() {
                                                            if let Some(entry)=this.agent().local.files.last_submission
                                                                && this.agent().local.files.messages.contains_key(&entry)
                                                                && !this.restore_files(this.active_tab_id,entry,cx){return;}
                                                            this.agent().composer.update(cx, |input, cx| {
                                                                input.set_value(prompt.clone(), window, cx);
                                                            });
                                                            this.focus_agent_chat(window, cx);
                                                        } else {
                                                            this.set_status_toast("Your current draft is still in the composer", false, cx);
                                                        }
                                                    });
                                                }))
                                        }))
                                })
                                .into_any_element(),
                        }
                    },
                )
                .with_bottom_fade(sidebar_bg)
                .flex_1();
        div().flex().flex_col().size_full().child(messages).into_any_element()
    }
}
