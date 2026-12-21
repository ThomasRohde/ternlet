//! The dock owns one foreground execution, independent of chat and Canvas.
//! The durable library never knows about controllers, tabs or agent turns.
use super::*;
use crate::extensions::{Capability, Data, Library, Manifest, Package, Pins, Result as ExtResult};
use serde_json::{Value, json};
use std::time::{Duration, Instant};

mod agent;
mod runtime;
mod site;
mod ui;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) enum View {
    Library,
    Details(Uuid),
    Review(Uuid, u64, u64),
    Remove(Uuid, u64),
    Source(Uuid, u64),
    Panel,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
struct Binding {
    tab: TabId,
    document: Uuid,
}

#[derive(Clone)]
struct Confirmation {
    id: u64,
    op: String,
    args: Value,
    epoch: Uuid,
    created: Instant,
    title: String,
    details: String,
    registration: Option<ToolDescriptor>,
}

struct Running {
    run: u64,
    id: Uuid,
    version: u64,
    manifest: Manifest,
    preview: Option<TabId>,
    pins: Option<Pins>,
    binding: Option<Binding>,
    epoch: Uuid,
    data: Data,
    fields: Option<Value>,
    ready: bool,
    started: bool,
    writes: std::collections::VecDeque<Instant>,
    last_site: Option<Instant>,
    call: Option<String>,
    confirm: Option<Confirmation>,
    inspect: Option<(Uuid, oneshot::Sender<Value>, Value)>,
    problem: Option<String>,
    fatal: bool,
}

impl Running {
    fn context(&self) -> Value {
        json!({"sdk":1,"id":self.id,"version":self.version,"epoch":self.epoch,
            "preview":self.preview.is_some(),"connected":self.pins.is_some() && self.binding.is_some(),
            "scope":self.manifest.scope,"tabId":self.binding.map(|b|b.tab.0)})
    }
    fn require(&self, cap: Capability) -> ExtResult<()> {
        if !self.manifest.permissions.contains(&cap) {
            return Err("This permission was not requested.".into());
        }
        if self.pins.is_none() && cap != Capability::Storage {
            return Err("Review access to connect this preview.".into());
        }
        Ok(())
    }
}

#[derive(Default)]
pub(super) struct Extensions {
    library: Library,
    pub(super) view: Option<View>,
    panel: Option<Running>,
    next: u64,
    pub(super) split: bool,
    /// Edits are allowed only after creation or explicit selection by the user.
    authors: HashMap<TabId, (Uuid, Uuid)>,
    review: Option<(Binding, Pins)>,
    reviewing_since: Option<Instant>,
    note: Option<String>,
    tabs_dirty: std::cell::Cell<bool>,
    menu_dirty: bool,
    source_page: usize,
}

impl Extensions {
    pub(super) fn load(path: &std::path::Path) -> Self {
        Self {
            library: Library::load(path),
            menu_dirty: true,
            ..Default::default()
        }
    }
    pub(super) fn tabs_changed(&self) {
        self.tabs_dirty.set(true)
    }
    pub(super) fn owns_call(&self, call: &str) -> bool {
        self.panel.as_ref().and_then(|p| p.call.as_deref()) == Some(call)
    }
}

impl BrowserApp {
    pub(super) fn extensions_available(&self) -> bool {
        self.active_tab().is_some_and(TabState::agent_visible) && !self.settings.load_failed
    }
    fn extension_base(&self) -> bool {
        self.extensions_available()
            && self.inspector_open
            && !self.settings_sheet_open
            && !self.fullscreen.active()
            && !self.canvas.sidebar
            && !self.command_palette_open
            && !self.overview.is_open()
            && !self.omnibox.open
            && !self.permission_manager_open()
            && self.can_maximize_drawer()
    }
    fn extension_matches(&self, m: &Manifest, tab: &TabState) -> bool {
        tab.agent_visible()
            && m.scope.as_deref().is_none_or(|scope| {
                tab.ready
                    && !tab.loading
                    && !self.is_favorites_tab(tab)
                    && !webview_host::canvas::is_canvas(&tab.url)
                    && tab.permission_site().includes(scope)
                    && self.metadata_visible(None, tab)
            })
    }
    fn extension_binding(&self, m: &Manifest) -> Option<Binding> {
        let tab = self.active_tab()?;
        self.extension_matches(m, tab).then_some(Binding {
            tab: tab.id,
            document: tab.binding_epoch,
        })
    }
    fn extension_current(&self, p: &Running) -> bool {
        if p.fatal
            || !self.extension_base()
            || self.extensions.view != Some(View::Panel)
            || p.preview.is_some_and(|id| id != self.active_tab_id)
            || p.binding.is_none()
            || p.binding != self.extension_binding(&p.manifest)
        {
            return false;
        }
        if p.manifest.scope.is_some()
            && !self.active_tab().is_some_and(|tab| {
                self.webview_host
                    .as_ref()
                    .and_then(|h| h.document_source(tab.id))
                    .as_ref()
                    == Some(&tab.url)
            })
        {
            return false;
        }
        let Ok(r) = self.extensions.library.get(p.id) else {
            return false;
        };
        if p.preview.is_some() {
            r.latest().is_some_and(|s| s.revision == p.version)
        } else {
            r.enabled
                && p.pins.is_some()
                && r.grant == p.pins
                && r.installed
                    .as_ref()
                    .is_some_and(|s| s.revision == p.version)
        }
    }
    pub(super) fn extension_visible(&self) -> bool {
        match self.extensions.view {
            None => false,
            Some(View::Panel) => {
                self.extension_base()
                    && self.extensions.panel.as_ref().is_some_and(|p| {
                        p.preview.is_none_or(|owner| owner == self.active_tab_id)
                            && self.extension_binding(&p.manifest).is_some()
                    })
            }
            _ => self.extension_base(),
        }
    }
    pub(super) fn extension_surface(&self) -> bool {
        self.extensions.view == Some(View::Panel)
            && self
                .extensions
                .panel
                .as_ref()
                .is_some_and(|p| p.ready && !p.fatal && p.confirm.is_none())
    }
    pub(super) fn extension_shows_chat(&self) -> bool {
        self.extensions.view == Some(View::Panel)
            && self.extensions.split
            && self
                .extensions
                .panel
                .as_ref()
                .is_some_and(|p| p.confirm.is_none())
    }
    pub(super) fn close_extension(&mut self, cx: &mut Context<Self>) {
        if let Some(mut p) = self.extensions.panel.take() {
            self.stop_fields(&p);
            if let Some(call) = p.call.take() {
                self.cancel_tool_call(&call, "Panel closed", cx);
            }
            if let Some(h) = &self.webview_host {
                h.close_extension();
            }
        }
        self.extensions.view = None;
        self.extensions.note = None;
        self.extensions.review = None;
        self.extensions.split = false;
    }
    fn extension_problem(&mut self, err: String, cx: &mut Context<Self>) {
        if self.extensions.view.is_some() {
            self.extensions.note = Some(err);
        } else {
            self.set_status_toast(err, true, cx);
        }
        cx.notify();
    }
    pub(super) fn extension_failed(&mut self, run: u64, message: String, cx: &mut Context<Self>) {
        let Some(p) = self
            .extensions
            .panel
            .as_ref()
            .filter(|p| p.run == run && !p.fatal)
        else {
            return;
        };
        self.stop_fields(p);
        let p = self.extensions.panel.as_mut().unwrap();
        p.problem = Some(message);
        p.fatal = true;
        p.confirm = None;
        p.inspect = None;
        p.binding = None;
        if let Some(call) = p.call.take() {
            self.cancel_tool_call(&call, "Panel stopped", cx);
        }
        if let Some(host) = &self.webview_host {
            host.close_extension();
        }
        cx.notify();
    }
    fn open_extension_view(&mut self, view: View, window: &mut Window, cx: &mut Context<Self>) {
        if !self.extensions_available() {
            self.set_status_toast("Open a regular tab to use extensions.", true, cx);
            return;
        }
        self.canvas.sidebar = false;
        self.inspector_open = true;
        self.settings_sheet_open = false;
        self.extensions.view = Some(view);
        self.extensions.note = None;
        self.extensions.source_page = 0;
        self.extensions.review = None;
        if let View::Review(id, _, version) = view {
            self.extensions.reviewing_since = Some(Instant::now());
            match self.review_extension(id, version) {
                Ok(pair) => self.extensions.review = Some(pair),
                Err(e) => self.extensions.note = Some(e),
            }
        }
        self.root_focus.focus(window, cx);
        cx.notify();
    }
    pub(super) fn extension_manager(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        self.open_extension_view(View::Library, window, cx)
    }
    pub(super) fn launch_extension(
        &mut self,
        id: Uuid,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let Some((version, active)) = self.extensions.library.get(id).ok().and_then(|r| {
            r.installed
                .as_ref()
                .map(|s| (s.revision, r.enabled && r.grant.is_some()))
        }) else {
            self.open_extension_view(View::Details(id), window, cx);
            return;
        };
        if !active {
            self.open_extension_view(View::Details(id), window, cx);
            return;
        }
        if let Err(e) = self.start_extension(id, version, false, None, window, cx) {
            self.open_extension_view(View::Details(id), window, cx);
            self.extension_problem(e, cx);
        }
    }
    fn start_extension(
        &mut self,
        id: Uuid,
        version: u64,
        preview: bool,
        access: Option<Pins>,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> ExtResult<()> {
        if !self.extensions_available() {
            return Err("Switch to a regular tab.".into());
        }
        let record = self.extensions.library.get(id)?;
        let snap = if preview {
            record.latest()
        } else {
            record
                .installed
                .as_ref()
                .filter(|_| record.enabled && record.grant.is_some())
        }
        .filter(|s| s.revision == version)
        .ok_or("This version is no longer available.")?;
        let manifest = snap.package.manifest.clone();
        let pins = if preview {
            access
        } else {
            record.grant.clone()
        };
        let binding = self
            .extension_binding(&manifest)
            .ok_or("Open a matching page and wait for it to load.")?;
        let data = if !preview && manifest.permissions.contains(&Capability::Storage) {
            self.extensions.library.read_data(id)?
        } else {
            Data::new()
        };
        let host = self
            .webview_host
            .clone()
            .ok_or("Browser is still starting.")?;
        self.close_extension(cx);
        self.extensions.next += 1;
        let run = self.extensions.next;
        host.create_extension(run)
            .map_err(|e| format!("Could not start this panel. {e}"))?;
        self.extensions.panel = Some(Running {
            run,
            id,
            version,
            manifest,
            preview: preview.then_some(binding.tab),
            pins,
            binding: Some(binding),
            epoch: Uuid::new_v4(),
            data,
            fields: None,
            ready: false,
            started: false,
            writes: Default::default(),
            last_site: None,
            call: None,
            confirm: None,
            inspect: None,
            problem: None,
            fatal: false,
        });
        self.extensions.split = preview;
        self.open_extension_view(View::Panel, window, cx);
        cx.spawn(async move |this, cx| {
            cx.background_executor()
                .timer(Duration::from_secs(12))
                .await;
            let _ = this.update(cx, |app, cx| {
                if app
                    .extensions
                    .panel
                    .as_ref()
                    .is_some_and(|p| p.run == run && !p.ready)
                {
                    app.extension_failed(
                        run,
                        "This panel did not finish starting. Try reloading it.".into(),
                        cx,
                    )
                }
            });
        })
        .detach();
        Ok(())
    }
    fn post_panel(&self, run: u64, value: Value) {
        if let Some(host) = &self.webview_host {
            host.post_extension(run, &value);
        }
    }
    pub(super) fn set_extension_theme(&self, dark: bool) {
        if let Some(panel) = &self.extensions.panel {
            self.post_panel(panel.run, json!({"type":"theme","dark":dark}));
        }
    }
    pub(super) fn refresh_extension(&mut self, cx: &mut Context<Self>) {
        if self.extensions.menu_dirty {
            self.refresh_extension_menus();
        }
        if self.extensions.view.is_none() && self.extensions.panel.is_some() {
            self.close_extension(cx);
            return;
        }
        let Some(p) = self.extensions.panel.as_ref() else {
            return;
        };
        if p.fatal {
            return;
        }
        let active = self.extension_base()
            && self.extensions.view == Some(View::Panel)
            && p.preview.is_none_or(|id| id == self.active_tab_id);
        let binding = active
            .then(|| self.extension_binding(&p.manifest))
            .flatten();
        if binding != p.binding {
            let mut p = self.extensions.panel.take().unwrap();
            self.stop_fields(&p);
            if let Some(c) = p.confirm.take() {
                self.extension_reply(p.run, c.id, Err("The active page changed.".into()));
            }
            p.epoch = Uuid::new_v4();
            p.binding = binding;
            p.fields = None;
            p.inspect = None;
            if let Some(call) = p.call.take() {
                self.cancel_tool_call(&call, "Panel target changed", cx);
            }
            if p.ready {
                self.post_panel(p.run, json!({"type":"context","state":p.context()}));
            }
            self.extensions.panel = Some(p);
            self.watch_fields();
        }
        if self.extensions.tabs_dirty.replace(false)
            && let Some(p) = self.extensions.panel.as_ref().filter(|p| {
                p.ready
                    && p.binding.is_some()
                    && p.pins.is_some()
                    && p.manifest.permissions.contains(&Capability::Tabs)
            })
        {
            self.post_panel(p.run, json!({"type":"event","event":"tabs"}));
        }
    }
}
