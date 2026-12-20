//! An agent can replace the last result many times before the reader reaches
//! it. Do not parse and highlight a new JSON document far below the fold.
use super::*;
use gpui_kit::base::ElementExt as _;

pub(super) fn output(result: &ToolInvocationResult) -> String {
    if let Some(err) = &result.error {
        err.clone()
    } else if let Some(raw) = &result.raw_result {
        serde_json::to_string_pretty(raw).unwrap_or_else(|_| raw.to_string())
    } else {
        serde_json::to_string_pretty(&result.content).unwrap_or_default()
    }
}

#[derive(Default)]
struct Visibility {
    below: bool,
    viewed: Option<String>,
}

impl Visibility {
    fn show(&self, call: &str) -> bool {
        !self.below || self.viewed.as_deref() == Some(call)
    }

    fn observe(&mut self, call: &str, below: bool) {
        self.below = below;
        if !below && self.viewed.as_deref() != Some(call) {
            self.viewed = Some(call.to_owned());
        }
    }
}

#[derive(IntoElement)]
pub(super) struct Json {
    pub owner: TabId,
    pub call: String,
    pub browser: WeakEntity<BrowserApp>,
}

impl RenderOnce for Json {
    fn render(self, window: &mut Window, cx: &mut App) -> impl IntoElement {
        let Self {
            owner,
            call,
            browser,
        } = self;
        // Only one placement hint, with the same lifetime as the inspector.
        // Keep a viewed result mounted for selection and scroll stability.
        let position = window.use_keyed_state(("result-position", owner.0 as usize), cx, |_, _| {
            Visibility::default()
        });
        let show = position.read(cx).show(&call);
        let payload = if show || window.is_a11y_active() {
            let Some(app) = browser.upgrade() else {
                return div();
            };
            let Some(res) = app
                .read(cx)
                .active_tab()
                .filter(|tab| tab.id == owner)
                .and_then(|tab| tab.last_result.as_ref())
                .filter(|res| res.call_id == call)
            else {
                return div();
            };
            output(res)
        } else {
            String::new()
        };
        let body = if show {
            let md = TextView::markdown(
                SharedString::from(format!("res-md-{call}")),
                format!("```json\n{payload}\n```"),
            )
            .on_link_click(ui_link_handler(browser))
            .selectable(true)
            .text_xs();
            div().child(md)
        } else {
            // Same accessible value as a plain GPUI text element. Keep the
            // full result available even before scrolling it into view.
            div().h(px(48.)).when(window.is_a11y_active(), |slot| {
                slot.child(
                    div()
                        .id("offscreen-result")
                        .role(Role::Label)
                        .aria_value(payload),
                )
            })
        };
        body.on_prepaint(move |bounds, window, cx| {
            let below = bounds.top() >= window.content_mask().bounds.bottom() + px(64.);
            position.update(cx, |visibility, _| visibility.observe(&call, below));
            if !below && !show {
                window.on_next_frame(move |_, cx| position.update(cx, |_, cx| cx.notify()));
            }
        })
    }
}

#[cfg(test)]
mod tests {
    use super::Visibility;

    #[::core::prelude::v1::test]
    fn only_defer_new_results_below_the_viewport() {
        let mut slot = Visibility::default();
        assert!(slot.show("first"));
        slot.observe("first", true);
        assert!(!slot.show("next"));
        slot.observe("next", false);
        assert!(slot.show("next"));
        slot.observe("next", true);
        assert!(slot.show("next"));
        assert!(!slot.show("replacement"));
    }
}
