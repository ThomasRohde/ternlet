//! The browser owns presentation. Packages cannot request a takeover or
//! install a default. A one-visit choice belongs to the committed document.
use super::*;

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub(in crate::browser) enum Visit {
    #[default]
    Automatic,
    Website,
    Page(SiteView),
    Original(SiteView),
}

impl Visit {
    pub(super) fn key(self) -> Option<SiteView> {
        match self {
            Self::Page(k) | Self::Original(k) => Some(k),
            Self::Website | Self::Automatic => None,
        }
    }

    pub(super) fn accepts(self, panel: &Running, tab: TabId) -> bool {
        panel.page
            && self.key() == Some(panel.key())
            && panel.preview.is_none_or(|owner| owner == tab)
    }
}

impl BrowserApp {
    pub(super) fn forget_site_visits(&mut self, id: Uuid, keep_active: bool) {
        for tab in &mut self.tabs {
            if (!keep_active || tab.id != self.active_tab_id)
                && tab.site_view.key().is_some_and(|k| k.id == id)
            {
                tab.site_view = Visit::Website;
            }
        }
    }

    pub(super) fn page_panel(&self) -> Option<&Running> {
        let tab = self.active_tab()?;
        self.extensions
            .panel
            .as_ref()
            .filter(|p| tab.site_view.accepts(p, tab.id))
    }

    pub(super) fn page_is_active(&self, panel: &Running) -> bool {
        self.active_tab().is_some_and(|tab| {
            tab.site_view == Visit::Page(panel.key()) && tab.site_view.accepts(panel, tab.id)
        })
    }

    pub(in crate::browser) fn site_view_visible(&self) -> bool {
        self.extensions.view == Some(View::Panel)
            && self.page_panel().is_some()
            && self.extension_visible()
    }

    pub(in crate::browser) fn site_view_replaces_page(&self) -> bool {
        self.active_tab()
            .is_some_and(|tab| matches!(tab.site_view, Visit::Page(_)))
            && self.site_view_visible()
    }

    pub(super) fn can_pause_site_view(&self, panel: &Running) -> bool {
        panel.page
            && panel.ready
            && panel.inspect.is_none()
            && panel.confirm.is_none()
            && panel.call.is_none()
            && panel.binding.is_some_and(|b| {
                self.tabs.iter().any(|tab| {
                    tab.id == b.tab
                        && tab.binding_epoch == b.document
                        && tab.site_view.accepts(panel, tab.id)
                        && self.extension_matches(&panel.manifest, tab)
                })
            })
    }

    /// Moving between layouts keeps the same isolated controller and epoch.
    /// The original page remains the source of approved fields and tools.
    pub(super) fn place_extension(&mut self, in_page: bool) -> ExtResult<()> {
        let p = self.extensions.panel.as_ref().ok_or("Extension closed.")?;
        let visit = if in_page {
            if p.manifest.scope.is_none()
                || p.fatal
                || self.extension_binding(&p.manifest).is_none()
                || p.preview.is_some_and(|id| id != self.active_tab_id)
            {
                return Err("Open the matching website to use this view.".into());
            }
            Visit::Page(p.key())
        } else {
            Visit::Website
        };
        self.active_tab_mut().ok_or("Tab closed.")?.site_view = visit;
        self.extensions.panel.as_mut().unwrap().page = in_page;
        if in_page {
            self.find_bar_open = false;
            self.extensions.split = false;
        } else {
            self.inspector_open = true;
        }
        Ok(())
    }

    pub(super) fn toggle_original(&mut self, run: u64) -> ExtResult<()> {
        let page = self
            .page_panel()
            .filter(|p| p.run == run)
            .ok_or("The site view changed.")?;
        let key = page.key();
        let show = self.page_is_active(page);
        if !show {
            self.find_bar_open = false;
        }
        self.active_tab_mut().ok_or("Tab closed.")?.site_view = if show {
            Visit::Original(key)
        } else {
            Visit::Page(key)
        };
        Ok(())
    }

    pub(super) fn choose_default(&mut self, view: SiteView, enable: bool) -> ExtResult<()> {
        if enable {
            let p = self
                .page_panel()
                .filter(|p| {
                    p.key() == view
                        && p.preview.is_none()
                        && p.ready
                        && !p.fatal
                        && p.confirm.is_none()
                        && self.extension_current(p)
                })
                .ok_or("Open the installed extension in full page view first.")?;
            let (binding, pins) = self.review_extension(view.id, view.version)?;
            if p.binding != Some(binding) || p.pins.as_ref() != Some(&pins) {
                return Err("The website changed. Review access again.".into());
            }
        }
        self.extensions.library.set_default(view, enable)
    }

    /// Reconcile on the visible tab only. Opening a document must never start
    /// code in a background tab, supersede an editor or replace a draft.
    pub(super) fn restore_site_view(&mut self, cx: &mut Context<Self>) {
        if self.find_bar_open || !matches!(self.extensions.view, None | Some(View::Panel)) {
            return;
        }
        let Some(tab) = self.active_tab() else { return };
        let visit = tab.site_view;
        if visit == Visit::Website
            || self.page_panel().is_some()
            || !tab.ready
            || tab.loading
            || !tab.agent_visible()
        {
            return;
        }
        let requested = match visit {
            Visit::Automatic => self
                .extensions
                .library
                .matching_view(|scope| tab.permission_site().includes(scope)),
            Visit::Page(key) => Some(key),
            Visit::Original(_) | Visit::Website => None,
        };
        let Some(key) = requested else { return };
        if !self.extension_chrome_ready()
            || self.extensions.panel.as_ref().is_some_and(|p| {
                p.preview.is_some()
                    || p.confirm.is_some()
                    || p.inspect.is_some()
                    || (!p.page && p.key() != key && self.extension_matches(&p.manifest, tab))
            })
        {
            return;
        }
        // A newly loaded document may still be registering its site tools.
        // Leave the website visible until access and definitions agree.
        let Some(record) = self.extensions.library.items.get(&key.id) else {
            return;
        };
        if !record.enabled
            || record
                .installed
                .as_ref()
                .is_none_or(|s| s.revision != key.version || s.package.manifest.scope.is_none())
        {
            return;
        }
        let Ok((_, pins)) = self.review_extension(key.id, key.version) else {
            return;
        };
        if record.grant.as_ref() != Some(&pins)
            || self
                .webview_host
                .as_ref()
                .and_then(|host| host.document_source(tab.id))
                .as_ref()
                != Some(&tab.url)
        {
            return;
        }
        if self
            .extensions
            .panel
            .as_ref()
            .is_none_or(|p| p.key() != key || p.fatal)
            && let Err(problem) = self.mount_extension(key.id, key.version, false, None, cx)
        {
            if let Some(tab) = self.active_tab_mut() {
                tab.site_view = Visit::Website;
            }
            self.set_status_toast(problem, true, cx);
            return;
        }
        if let Err(problem) = self.place_extension(true) {
            self.close_extension(cx);
            self.set_status_toast(problem, true, cx);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[::core::prelude::v1::test]
    fn a_visit_is_bound_to_a_document_and_the_committed_site() {
        let scope = "https://news.ycombinator.com";
        let mut tab = TabState::new(TabId(10), format!("{scope}/news"));
        let other = TabState::new(TabId(11), tab.url.clone());
        assert_eq!(tab.site_view, Visit::Automatic);
        assert!(!tab.permission_site().includes(scope));
        tab.committed_url = Some(tab.url.clone());
        assert!(tab.permission_site().includes(scope));
        let view = SiteView {
            id: Uuid::new_v4(),
            version: 1,
        };
        tab.site_view = Visit::Original(view);
        assert_eq!(tab.site_view.key(), Some(view));
        assert_eq!(other.site_view, Visit::Automatic);
        tab.site_view = Visit::Website;
        tab.set_destination(&format!("{scope}/news#top"));
        assert_eq!(tab.site_view, Visit::Website);
        tab.set_destination("https://example.org/");
        assert!(!tab.permission_site().includes(scope));
        assert!(!tab.permission_site().includes("https://example.org"));
        tab.reset_tools();
        assert_eq!(tab.site_view, Visit::Automatic);
    }
}
