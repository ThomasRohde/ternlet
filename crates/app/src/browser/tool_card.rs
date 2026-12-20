//! Live tool rows borrow their payload. Never move an argument tree into a
//! click handler, or create a hidden JSON subtree for a settled, closed row.
use super::*;

#[derive(Clone, Copy)]
pub(super) struct Row {
    pub owner: TabId,
    pub chat: Uuid,
    pub ix: usize,
    pub id: usize,
}

impl Row {
    fn entry(self, app: &BrowserApp) -> Option<&ChatEntry> {
        if app.active_tab_id != self.owner || app.agent().consent.id != self.chat {
            return None;
        }
        app.agent()
            .entries
            .get(self.ix)
            .filter(|e| matches!(e, ChatEntry::ToolCall { id, .. } if *id == self.id))
    }

    pub(super) fn render(
        self,
        entity: &Entity<BrowserApp>,
        expanded: bool,
        window: &mut Window,
        cx: &mut App,
    ) -> AnyElement {
        let id = self.id;
        // Match component::Collapsible's reversible spring. Its default motion
        // wrapper lays out and paints the child even when fully clipped.
        let motion = ElementId::from(SharedString::from(format!("tool-call-motion-{id}")));
        let progress = gpui_kit::base::spring(
            (motion.clone(), "reveal"),
            if expanded { 1.0_f32 } else { 0.0 },
            cx.theme().motion_tokens().spring_control,
            window,
            cx,
        );
        let app = entity.read(cx);
        let Some(ChatEntry::ToolCall {
            title,
            raw_tool_name,
            status,
            duration_ms,
            ok,
            arguments,
            result,
            ..
        }) = self.entry(app)
        else {
            return div().into_any_element();
        };
        let theme = cx.theme();
        let done = *ok == Some(true) || status.eq_ignore_ascii_case("completed");
        let failed = *ok == Some(false) || status.eq_ignore_ascii_case("failed");
        let (icon, color) = if done {
            (IconName::Check, theme.success)
        } else if failed {
            (IconName::X, theme.danger)
        } else {
            (IconName::Wrench, theme.primary)
        };
        let toggle = entity.clone();
        let header = div()
            .id(SharedString::from(format!("tool-call-row-{id}")))
            .flex()
            .items_center()
            .justify_between()
            .gap_2()
            .px_2()
            .py(px(5.0))
            .cursor_pointer()
            .text_xs()
            .hover(|s| s.bg(theme.secondary.opacity(0.8)))
            .on_click(move |_, _, cx| {
                toggle.update(cx, |app, cx| {
                    if self.entry(app).is_some() {
                        app.toggle_tool_call_expanded(id, self.ix, cx);
                    }
                });
            })
            .child(
                div()
                    .flex()
                    .items_center()
                    .gap_2()
                    .min_w_0()
                    .child(Icon::new(icon).size(px(12.0)).text_color(color))
                    .child(
                        div()
                            .font_medium()
                            .text_color(theme.foreground)
                            .truncate()
                            .child(title.clone()),
                    ),
            )
            .child(
                div()
                    .flex()
                    .items_center()
                    .gap_2()
                    .flex_shrink_0()
                    .when_some(*duration_ms, |d, ms| {
                        d.child(
                            div()
                                .text_color(theme.muted_foreground)
                                .child(format!("{ms} ms")),
                        )
                    })
                    .child(
                        div()
                            .text_color(if done || failed {
                                color
                            } else {
                                theme.muted_foreground
                            })
                            .child(status.clone()),
                    )
                    .child(
                        Icon::new(if expanded {
                            IconName::ChevronDown
                        } else {
                            IconName::ChevronRight
                        })
                        .size(px(12.0))
                        .text_color(theme.muted_foreground),
                    ),
            );

        let card = gpui_kit::base::Collapsible::new()
            .flex()
            .flex_col()
            .rounded_md()
            .border_1()
            .border_color(theme.border.opacity(0.65))
            .bg(theme.secondary.opacity(0.45))
            .open(expanded)
            .child(header);

        let details = visible_details(expanded, progress, || {
            let args_pretty = arguments
                .as_ref()
                .map(|v| serde_json::to_string_pretty(v).unwrap_or_else(|_| v.to_string()));
            let can_open = app
                .active_tab()
                .is_some_and(|t| t.tools.iter().any(|tool| tool.name == *raw_tool_name));
            let section = |label: &'static str, text: String| {
                div()
                    .flex()
                    .flex_col()
                    .gap_1()
                    .child(div().text_color(theme.muted_foreground).child(label))
                    .child(
                        div()
                            .p_2()
                            .rounded_sm()
                            .bg(theme.background)
                            .text_color(theme.foreground)
                            .child(text),
                    )
            };
            let open = entity.clone();
            div()
                .flex()
                .flex_col()
                .gap_2()
                .px_2()
                .pb_2()
                .pt_1()
                .border_t_1()
                .border_color(theme.border.opacity(0.5))
                .text_xs()
                .when_some(args_pretty, |d, args| d.child(section("Arguments", args)))
                .when_some(result.as_ref(), |d, res| {
                    d.child(section("Result", truncate_str(res, 900)))
                })
                .when(arguments.is_none() && ok.is_none(), |d| {
                    d.child(
                        div()
                            .text_color(theme.muted_foreground)
                            .child("Executed via agent MCP runtime."),
                    )
                })
                .when(can_open, |d| {
                    d.child(
                        div().flex().justify_end().child(
                            Button::new(SharedString::from(format!("open-tool-runner-{id}")))
                                .xsmall()
                                .outline()
                                .icon(IconName::ExternalLink)
                                .label("Open in Tools")
                                .on_click(move |_, window, cx| {
                                    open.update(cx, |app, cx| {
                                        if let Some(ChatEntry::ToolCall {
                                            raw_tool_name,
                                            arguments,
                                            ..
                                        }) = self.entry(app)
                                        {
                                            app.open_tool_in_inspector(
                                                raw_tool_name.clone(),
                                                arguments.clone(),
                                                window,
                                                cx,
                                            );
                                        }
                                    });
                                }),
                        ),
                    )
                })
        });
        div()
            .px_3()
            .py(px(3.0))
            .child(card.when_some(details, |c, child| {
                c.reveal(motion, progress).content(child)
            }))
            .into_any_element()
    }
}

fn visible_details<T>(expanded: bool, progress: f32, build: impl FnOnce() -> T) -> Option<T> {
    (expanded || progress > 0.0).then(build)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[::core::prelude::v1::test]
    fn closed_rows_skip_payload_work_but_keep_the_reversible_animation() {
        let mut builds = 0;
        for (expanded, progress) in [
            (false, 0.),
            (true, 0.),
            (true, 1.),
            (false, 0.6),
            (false, 0.),
        ] {
            let _ = visible_details(expanded, progress, || builds += 1);
        }
        assert_eq!(builds, 3);
        for _ in 0..1000 {
            let _ = visible_details(false, 0., || panic!("closed card touched the payload"));
        }
    }
}
