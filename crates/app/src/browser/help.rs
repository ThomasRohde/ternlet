//! Browser entry points and the complete allow-list of handbook actions.
use super::*;
use serde_json::{Value, json};
use webview_host::help::is_help;

pub(super) fn address(path: &str) -> String {
    if path.is_empty() {
        ternlet_help::ROOT.into()
    } else {
        format!("{}/{path}", ternlet_help::ROOT)
    }
}

pub(super) fn settings_page(section: SettingsSection) -> &'static str {
    match section {
        SettingsSection::Appearance | SettingsSection::General => "browser/settings",
        SettingsSection::ParallelAgents | SettingsSection::Notifications => {
            "agents/parallel-agents"
        }
        SettingsSection::EdgeImport => "getting-started/edge",
        SettingsSection::WebMcp => "webmcp",
        SettingsSection::SkillsAndTools => "webmcp/custom-tools",
        SettingsSection::AgentsAndBridge => "agents/setup",
        SettingsSection::Updates => "whats-new",
    }
}

impl BrowserApp {
    pub(super) fn help_context(&self) -> &'static str {
        if self.command_palette_open {
            return "browser/command-palette";
        }
        if self.permission_manager_open() {
            return self.permission_guide();
        }
        if self.settings_sheet_open {
            return self
                .help_settings
                .map(settings_page)
                .unwrap_or("browser/settings");
        }
        if self.overview.is_open() {
            return "agents/parallel-agents";
        }
        if self.downloads_open {
            return "browser/downloads";
        }
        if self.extension_visible() {
            if self.site_view_visible() || self.reviewing_extension_reads() {
                return "extensions";
            }
            use extensions::View;
            return match self.extensions.view {
                Some(View::Review(..) | View::Panel) => "extensions/build",
                Some(View::Details(_) | View::Remove(..) | View::Source(..)) => "extensions/manage",
                Some(View::Library) | None => "extensions",
            };
        }
        if self.inspector_open && self.pending_for(self.active_tab_id).next().is_some() {
            return "agents/reviews";
        }
        if let Some(tab) = self.active_tab() {
            if webview_host::canvas::is_canvas(&tab.url) {
                return "canvas";
            }
            if local_file::is_file(&tab.url) {
                return "browser/local-files";
            }
            if self.is_favorites_tab(tab) {
                return "browser/favorites";
            }
            if self.inspector_open && self.settings.dock.drawer_open {
                return "webmcp/page-tools";
            }
            if tab.url == self.playground_url {
                return "webmcp/playground";
            }
            if tab.is_new_tab() {
                return "getting-started";
            }
        }
        ""
    }

    pub(super) fn open_help(&mut self, article: &str, window: &mut Window, cx: &mut Context<Self>) {
        if self.command_palette_open {
            self.close_command_palette(window, cx);
        }
        if self.permission_manager_open() {
            self.close_permission_manager(window, cx);
        }
        self.close_agents_overview(window, cx);
        self.settings_sheet_open = false;
        self.downloads_open = false;
        let private = self.active_tab().is_some_and(|t| t.is_inprivate);
        let url = address(article);
        // Reuse only the exact destination, so an article remains available
        // while following instructions. Never cross an InPrivate boundary.
        if let Some(tab) = self
            .tabs
            .iter()
            .find(|t| t.is_inprivate == private && t.url == url)
        {
            self.switch_tab(tab.id, window, cx);
        } else {
            self.open_tab(url, private, window, cx);
        }
        cx.notify();
    }

    pub(super) fn post_help(&self, id: TabId, data: Value) {
        if let Some(host) = &self.webview_host
            && self
                .tabs
                .iter()
                .any(|t| t.id == id && is_help(&t.url) && host.is_help_document(id, &t.url))
        {
            let _ = host.send_bridge_message(
                id,
                &HostToBridgeMessage::InternalResponse {
                    request_id: "help".into(),
                    ok: true,
                    result: data,
                    error: None,
                },
            );
        }
    }

    #[allow(clippy::too_many_arguments)]
    pub(super) fn handle_help(
        &mut self,
        id: TabId,
        source: &str,
        request: String,
        op: &str,
        args: Value,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let Some(tab) = self
            .tabs
            .iter()
            .find(|t| t.id == id && t.url == source && is_help(source))
        else {
            return;
        };
        if !self
            .webview_host
            .as_ref()
            .is_some_and(|host| host.is_help_document(id, source))
            || request.len() > 128
            || !request.is_ascii()
        {
            return;
        }
        let private = tab.is_inprivate;
        match op {
            "search" => {
                let hits = ternlet_help::search(args["query"].as_str().unwrap_or_default());
                self.post_help(
                    id,
                    json!({
                        "type": "search", "request": request, "results": hits["results"]
                    }),
                );
            }
            "provider" => {
                let config = (!private).then(|| self.help_provider(id, cx));
                self.post_help(
                    id,
                    json!({
                        "type": "provider", "request": request, "private": private, "config": config
                    }),
                );
            }
            "cancel" => self.cancel_help(id),
            "ask" if private || id != self.active_tab_id => {
                self.post_help(
                    id,
                    json!({
                        "type": "ask", "request": request, "status": "error",
                        "text": "Return to this guide in a regular tab and send the question again."
                    }),
                );
            }
            "ask" => {
                let Some(question) = args["question"]
                    .as_str()
                    .map(str::trim)
                    .filter(|s| !s.is_empty() && s.chars().count() <= 2000)
                else {
                    return;
                };
                let Some(recipient) = args["recipient"].as_str() else {
                    return;
                };
                self.ask_help(id, request, question.into(), recipient.into(), cx);
            }
            "action" if id == self.active_tab_id => {
                let Some(name) = args["name"]
                    .as_str()
                    .filter(|s| ternlet_help::actions().any(|a| a == *s))
                else {
                    return;
                };
                if private && !matches!(name, "command-palette" | "new-tab") {
                    self.set_status_toast(
                        "Open Help in a regular tab to try this action.",
                        true,
                        cx,
                    );
                    return;
                }
                match name {
                    "settings" => self.open_settings_section(SettingsSection::General, cx),
                    "canvas" => self.open_canvas("canvas", window, cx),
                    "agents" => self.toggle_agents_overview(window, cx),
                    "playground" => self.open_new_tab(self.playground_url.clone(), window, cx),
                    "favorites" => self.open_favorites_page(window, cx),
                    "command-palette" => self.open_command_palette(window, cx),
                    "new-tab" => self.open_tab(NEW_TAB_URL.into(), private, window, cx),
                    "downloads" => self.downloads_open = true,
                    _ => return,
                }
                cx.notify();
            }
            _ => {}
        }
    }
}

#[cfg(test)]
mod tests {
    use super::{
        SearchEngine, TabId, TabState, UiLinkTarget, address, classify_ui_link,
        resolve_omnibox_input,
    };
    #[test]
    fn help_destinations_exist_and_are_isolated() {
        for id in [
            "browser/settings",
            "agents/parallel-agents",
            "getting-started/edge",
            "webmcp",
            "webmcp/custom-tools",
            "agents/setup",
            "whats-new",
            "browser/command-palette",
            "agents/permissions",
            "agents/trust",
            "agents/reviews",
            "browser/downloads",
            "webmcp/page-tools",
            "canvas",
            "browser/local-files",
            "browser/favorites",
            "webmcp/playground",
            "getting-started",
            "agents/documents",
            "extensions",
            "extensions/build",
            "extensions/manage",
        ] {
            assert!(ternlet_help::known(id), "{id}");
            let url = address(id);
            assert_eq!(classify_ui_link(&url), UiLinkTarget::InApp);
            assert_eq!(resolve_omnibox_input(&url, SearchEngine::Google), url);
            let tab = TabState::new(TabId(3), url);
            assert!(!tab.agent_visible() && !tab.can_attach());
        }
        assert_eq!(
            classify_ui_link("ternlet://help/nonexistent"),
            UiLinkTarget::Ignore
        );
        assert_eq!(
            classify_ui_link("ternlet://help.evil/"),
            UiLinkTarget::Ignore
        );
        assert_eq!(
            ternlet_help::actions().collect::<Vec<_>>(),
            [
                "settings",
                "canvas",
                "agents",
                "playground",
                "favorites",
                "command-palette",
                "new-tab",
                "downloads"
            ]
        );
    }
}
