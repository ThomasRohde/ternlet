use super::*;

// GPUI toggles the native window asynchronously. Track the requested state
// so back-to-back WebView events cannot invert it or undo an existing F11.
#[derive(Clone, Copy, Default, PartialEq, Eq)]
pub(super) struct Fullscreen {
    browser: bool,
    page: Option<TabId>,
}

impl Fullscreen {
    pub(super) fn active(self) -> bool {
        self.browser || self.page.is_some()
    }

    pub(super) fn has_page(self) -> bool {
        self.page.is_some()
    }

    fn page_changed(mut self, current: TabId, tab: TabId, active: bool) -> Self {
        if active && current == tab {
            self.page = Some(tab);
        } else if !active && self.page == Some(tab) {
            self.page = None;
        }
        self
    }
}

impl BrowserApp {
    fn set_fullscreen(&mut self, next: Fullscreen, window: &mut Window, cx: &mut Context<Self>) {
        let previous = self.fullscreen;
        if previous == next {
            return;
        }
        self.fullscreen = next;
        if next.active() != previous.active() {
            if next.active() {
                self.close_command_palette(window, cx);
                self.close_agents_overview(window, cx);
                self.dismiss_panel(window, cx);
                self.root_focus.focus(window, cx);
                if let Some(host) = &self.webview_host {
                    host.focus_page(self.active_tab_id);
                }
            }
            window.toggle_fullscreen();
        }
        cx.notify();
    }

    pub(super) fn page_fullscreen(
        &mut self,
        tab: TabId,
        active: bool,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let next = self
            .fullscreen
            .page_changed(self.active_tab_id, tab, active);
        self.set_fullscreen(next, window, cx);
    }

    pub(super) fn leave_fullscreen(
        &mut self,
        keep_f11: bool,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        if let (Some(tab), Some(host)) = (self.fullscreen.page, &self.webview_host) {
            host.execute_script(
                tab,
                "if (document.fullscreenElement) document.exitFullscreen().catch(() => {});",
            );
        }
        self.set_fullscreen(
            Fullscreen {
                browser: keep_f11 && self.fullscreen.browser,
                page: None,
            },
            window,
            cx,
        );
    }

    pub(super) fn toggle_fullscreen(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        if self.fullscreen.active() {
            self.leave_fullscreen(false, window, cx);
        } else {
            self.set_fullscreen(
                Fullscreen {
                    browser: true,
                    page: None,
                },
                window,
                cx,
            );
        }
    }
}

#[::core::prelude::v1::test]
fn nested_video_exit_preserves_f11_and_ignores_background_events() {
    let a = TabId(1);
    let b = TabId(2);
    for browser in [true, false] {
        let start = Fullscreen {
            browser,
            page: None,
        };
        assert!(start.page_changed(a, b, true) == start);
        let video = start.page_changed(a, a, true);
        assert!(video.active());
        assert!(video.page_changed(a, b, false) == video);
        assert!(video.page_changed(a, a, true) == video);
        assert!(video.page_changed(a, a, false) == start);
    }
}
