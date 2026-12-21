use super::read_trust::Choice;
use super::*;
use crate::extensions::Record;
use crate::permissions::TrustLevel;

#[derive(Clone, Copy, Debug)]
enum Action {
    View(View),
    Close,
    Back,
    Split,
    Place(u64, bool),
    Original(u64),
    Default(SiteView, bool),
    FullPage(SiteView),
    Import,
    Create,
    Convert,
    Edit(Uuid),
    Open(Uuid),
    Preview(Uuid, u64),
    Apply(Uuid, u64, u64, bool),
    Access(Uuid, u64, bool, bool),
    Erase(Uuid, u64, bool),
    Duplicate(Uuid, u64),
    Export(Uuid, u64),
    Answer(u64, u64, bool),
    Trust(u64),
    Reads(Uuid, Choice),
    AutoLoad(SiteView, u64, bool),
    StopReads(SiteView, u64),
    Canvas(&'static str),
    Source(usize),
    Reload,
    ExportData(Uuid),
}

fn row() -> Div {
    div().flex().flex_wrap().items_center().gap_2()
}
fn column() -> Div {
    div().flex().flex_col().min_w_0().gap_2()
}
fn caption(s: impl Into<SharedString>, cx: &Context<BrowserApp>) -> Div {
    div()
        .text_xs()
        .text_color(cx.theme().muted_foreground)
        .child(s.into())
}
fn card(cx: &Context<BrowserApp>) -> Div {
    column()
        .p_3()
        .rounded_lg()
        .bg(cx.theme().background)
        .border_1()
        .border_color(cx.theme().border)
}
fn button(
    text: &'static str,
    action: Action,
    primary: bool,
    cx: &mut Context<BrowserApp>,
) -> Button {
    Button::new(SharedString::from(format!("ext-{action:?}-{text}")))
        .small()
        .when(primary, |b| b.primary())
        .when(!primary, |b| b.outline())
        .label(text)
        .on_click(cx.listener(move |app, _, win, cx| app.extension_action(action, win, cx)))
}
fn icon(
    name: IconName,
    label: &'static str,
    action: Action,
    cx: &mut Context<BrowserApp>,
) -> Button {
    Button::new(SharedString::from(format!("ext-{action:?}-{label}")))
        .small()
        .ghost()
        .icon(name)
        .accessibility_label(label)
        .tooltip(label)
        .on_click(cx.listener(move |app, _, win, cx| app.extension_action(action, win, cx)))
}

impl BrowserApp {
    pub(in crate::browser) fn extension_launchers(&self) -> Vec<(Uuid, &Manifest)> {
        if !self.extensions_available() {
            return Vec::new();
        }
        self.extensions
            .library
            .items
            .values()
            .filter(|r| r.enabled && r.grant.is_some())
            .filter_map(|r| {
                let m = &r.installed.as_ref()?.package.manifest;
                self.extension_matches(m, self.active_tab()?)
                    .then_some((r.id, m))
            })
            .collect()
    }
    pub(super) fn refresh_extension_menus(&mut self) {
        if let Some(h) = &self.webview_host {
            let items = self
                .extensions
                .library
                .items
                .values()
                .filter(|r| r.enabled && r.grant.is_some())
                .filter_map(|r| {
                    let m = &r.installed.as_ref()?.package.manifest;
                    m.context_menu
                        .then(|| (r.id.to_string(), m.name.clone(), m.scope.clone()))
                })
                .collect();
            h.extension_menu(items);
            self.extensions.menu_dirty = false;
        }
    }
    pub(in crate::browser) fn extension_toolbar(&self, cx: &mut Context<Self>) -> impl IntoElement {
        let launchers = self.extension_launchers();
        let mut bar = div().flex().items_center().child(
            Button::new("extensions")
                .small()
                .ghost()
                .icon(IconName::Plug)
                .tooltip("Extensions")
                .accessibility_label("Extensions")
                .disabled(!self.extensions_available())
                .on_click(cx.listener(|app, _, win, cx| app.extension_manager(win, cx))),
        );
        for (id, m) in launchers.into_iter().filter(|(_, m)| m.toolbar).take(2) {
            let mut words = m.name.split_whitespace();
            let first = words.next().unwrap_or_default();
            let initials = if let Some(next) = words.next() {
                first
                    .chars()
                    .take(1)
                    .chain(next.chars().take(1))
                    .collect::<String>()
            } else {
                first.chars().take(2).collect()
            };
            let label = initials.to_uppercase();
            bar = bar.child(
                Button::new(SharedString::from(format!("ext-launch-{id}")))
                    .small()
                    .outline()
                    .accessibility_label(m.name.clone())
                    .label(label)
                    .tooltip(format!("Open {}", m.name))
                    .on_click(
                        cx.listener(move |app, _, win, cx| app.launch_extension(id, win, cx)),
                    ),
            );
        }
        bar
    }
    pub(in crate::browser) fn begin_extension(&mut self, win: &mut Window, cx: &mut Context<Self>) {
        self.extension_action(Action::Create, win, cx)
    }
    pub(in crate::browser) fn dismiss_extension_review(
        &mut self,
        win: &mut Window,
        cx: &mut Context<Self>,
    ) -> bool {
        if !self.extension_visible() {
            return false;
        }
        let action = match self.extensions.view {
            Some(View::Panel) => {
                let Some(p) = &self.extensions.panel else {
                    return false;
                };
                if let Some(c) = &p.confirm {
                    Action::Answer(p.run, c.id, false)
                } else if self.site_view_replaces_page() && !self.extension_shows_chat() {
                    Action::Original(p.run)
                } else {
                    return false;
                }
            }
            Some(View::Remove(id, _) | View::Source(id, _) | View::Review(id, ..)) => {
                Action::View(View::Details(id))
            }
            Some(View::Details(_)) => Action::View(View::Library),
            Some(View::Library) if self.extensions.panel.is_some() => Action::Back,
            Some(View::Library) => Action::Close,
            None => return false,
        };
        self.extension_action(action, win, cx);
        true
    }
    pub(super) fn extension_prompt(
        &mut self,
        text: String,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let composer = self.agent().composer.clone();
        let old = composer.read(cx).value().to_string();
        let value = if old.trim().is_empty() {
            text
        } else {
            format!("{old}\n\n{text}")
        };
        composer.update(cx, |input, cx| {
            input.set_value(String::new(), window, cx);
            input.insert(value, window, cx);
        });
        self.focus_agent_chat(window, cx);
    }

    fn import_extension(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let paths = cx.prompt_for_paths(PathPromptOptions {
            files: true,
            directories: false,
            multiple: false,
            prompt: Some("Import extension JSON".into()),
        });
        cx.spawn_in(window, async move |this, cx| {
            let Ok(Ok(Some(mut paths))) = paths.await else {
                return;
            };
            let Some(path) = paths.pop() else { return };
            let parsed = cx
                .background_executor()
                .spawn(async move {
                    if std::fs::metadata(&path).is_ok_and(|f| f.is_file() && f.len() <= 1024 * 1024)
                        && let Ok(text) = std::fs::read_to_string(path)
                    {
                        Package::parse(&text)
                    } else {
                        Err("Choose a Ternlet extension JSON file up to 1 MiB.".into())
                    }
                })
                .await;
            let _ = this.update_in(cx, |app, win, cx| {
                if !app.extensions_available() {
                    return;
                }
                match parsed.and_then(|pkg| app.extensions.library.create(pkg)) {
                    Ok(id) => app.open_extension_view(View::Details(id), win, cx),
                    Err(e) => app.extension_problem(e, cx),
                }
            });
        })
        .detach();
    }

    fn export_extension(
        &mut self,
        id: Uuid,
        version: Option<u64>,
        cx: &mut Context<Self>,
    ) -> ExtResult<()> {
        let record = self.extensions.library.get(id)?;
        let (bytes, filename, notice) = if let Some(v) = version {
            let snap = record.find(v)?;
            (
                serde_json::to_vec_pretty(&snap.package),
                "extension.ternlet.json",
                "Extension source exported",
            )
        } else {
            let data = self.extensions.library.read_data(id)?;
            (
                serde_json::to_vec_pretty(
                    &json!({"name":record.name(),"dataVersion":record.data_version,"data":data}),
                ),
                "private-data.json",
                "Saved a copy of your private data",
            )
        };
        let bytes = bytes.map_err(|_| "Could not prepare the export.")?;
        let dir = self.effective_download_folder().unwrap_or_default();
        let save = cx.prompt_for_new_path(&dir, Some(filename));
        cx.spawn(async move |this, cx| {
            let Ok(Ok(Some(path))) = save.await else {
                return;
            };
            let ok = cx
                .background_executor()
                .spawn(async move {
                    path.extension()
                        .is_some_and(|s| s.eq_ignore_ascii_case("json"))
                        && storage::write_profile_file(&path, bytes).is_ok()
                })
                .await;
            let _ = this.update(cx, |app, cx| {
                app.set_status_toast(
                    if ok {
                        notice
                    } else {
                        "Could not save. Choose a .json file."
                    },
                    !ok,
                    cx,
                )
            });
        })
        .detach();
        Ok(())
    }

    fn extension_action(&mut self, action: Action, win: &mut Window, cx: &mut Context<Self>) {
        if !self.extensions_available() {
            return;
        }
        if self.fullscreen.active()
            && !matches!(
                action,
                Action::Original(_) | Action::Default(..) | Action::Answer(..) | Action::Reads(..)
            )
        {
            self.leave_fullscreen(false, win, cx);
        }
        self.extensions.note = None;
        if let Err(e) = self.do_extension_action(action, win, cx) {
            self.extension_problem(e, cx)
        }
        cx.notify();
    }
    fn do_extension_action(
        &mut self,
        action: Action,
        win: &mut Window,
        cx: &mut Context<Self>,
    ) -> ExtResult<()> {
        match action {
            Action::View(v) => self.open_extension_view(v, win, cx),
            Action::Back => {
                if self.extensions.panel.is_some() {
                    self.open_extension_view(View::Panel, win, cx)
                } else {
                    self.extension_manager(win, cx)
                }
            }
            Action::Close => {
                let chat = self.extensions.split;
                self.close_extension(cx);
                self.inspector_open = chat;
                self.root_focus.focus(win, cx);
            }
            Action::Place(run, in_page) => {
                if !self.extension_visible()
                    || self.extensions.view != Some(View::Panel)
                    || self.extensions.panel.as_ref().is_none_or(|p| p.run != run)
                {
                    return Err("The extension changed. Reopen it first.".into());
                }
                self.place_extension(in_page)?;
                self.root_focus.focus(win, cx);
            }
            Action::Original(run) => {
                self.toggle_original(run)?;
                self.root_focus.focus(win, cx);
            }
            Action::FullPage(view) => {
                let installed = self
                    .extensions
                    .library
                    .get(view.id)?
                    .installed
                    .as_ref()
                    .filter(|s| s.revision == view.version && s.package.manifest.scope.is_some())
                    .ok_or("The installed version changed.")?;
                if self
                    .extensions
                    .panel
                    .as_ref()
                    .is_none_or(|p| p.key() != view || p.preview.is_some() || p.fatal)
                {
                    self.start_extension(view.id, installed.revision, false, None, win, cx)?;
                }
                self.place_extension(true)?;
                self.open_extension_view(View::Panel, win, cx);
            }
            Action::Default(view, enable) => {
                self.choose_default(view, enable)?;
                self.set_status_toast(
                    if enable {
                        "This extension will open automatically on matching pages"
                    } else {
                        "Automatic opening is off"
                    },
                    false,
                    cx,
                );
            }
            Action::Split => {
                self.extensions.split = !self.extensions.split;
                if self.extensions.split {
                    self.focus_agent_chat(win, cx)
                } else {
                    self.root_focus.focus(win, cx)
                }
            }
            Action::Open(id) => self.launch_extension(id, win, cx),
            Action::Import => self.import_extension(win, cx),
            Action::Export(id, v) => self.export_extension(id, Some(v), cx)?,
            Action::ExportData(id) => self.export_extension(id, None, cx)?,
            Action::Source(page) => self.extensions.source_page = page,
            Action::Create | Action::Convert => {
                self.extensions.authors.remove(&self.active_tab_id);
                self.close_extension(cx);
                self.extension_prompt(if matches!(action,Action::Create) {
                    "Build a Ternlet extension and preview it beside this page. I want ".into()
                }else{"Make the useful result from this conversation into a reusable Ternlet extension. Preview it here and keep private details out of its source.".into()},win,cx);
            }
            Action::Edit(id) => {
                let r = self.extensions.library.get(id)?;
                let v = r.latest().ok_or("Removed.")?.revision;
                let edit=if self.extensions.panel.as_ref().is_some_and(|p|p.id==id && p.problem.is_some()){
                    "Repair this extension. Inspect the current page and test a revised preview. Preserve my saved data. "
                }else{"Edit this extension and preview the changes. "}.to_string();
                self.extensions
                    .authors
                    .insert(self.active_tab_id, (id, self.agent().consent.id));
                if self
                    .extensions
                    .panel
                    .as_ref()
                    .is_some_and(|p| p.id == id && p.version == v && !p.fatal)
                {
                    self.open_extension_view(View::Panel, win, cx);
                } else if self.start_extension(id, v, true, None, win, cx).is_err() {
                    self.close_extension(cx);
                }
                self.extension_prompt(edit, win, cx);
            }
            Action::Reload => {
                let p = self.extensions.panel.as_ref().ok_or("Panel closed.")?;
                self.start_extension(
                    p.id,
                    p.version,
                    p.preview.is_some(),
                    p.pins.clone(),
                    win,
                    cx,
                )?;
            }
            Action::Preview(id, v) => self.start_extension(id, v, true, None, win, cx)?,
            Action::Apply(id, rev, version, preview) => {
                if self
                    .extensions
                    .reviewing_since
                    .is_none_or(|time| time.elapsed() < Duration::from_millis(450))
                {
                    return Ok(());
                }
                let current = self.review_extension(id, version)?;
                if self.extensions.review.as_ref() != Some(&current)
                    || self.extensions.view != Some(View::Review(id, rev, version))
                {
                    return Err("The target changed. Reopen this review.".into());
                }
                let r = self.extensions.library.get(id)?;
                if r.revision != rev {
                    return Err("This draft changed. Reopen the review.".into());
                }
                if preview {
                    self.start_extension(id, version, true, Some(current.1), win, cx)?;
                } else {
                    let first = r.installed.is_none()
                        && r.find(version)?
                            .package
                            .manifest
                            .permissions
                            .contains(&Capability::Storage);
                    let replaces = r.installed.as_ref().is_some_and(|s| s.revision != version)
                        || r.grant.as_ref().is_some_and(|pins| pins != &current.1);
                    self.extensions
                        .library
                        .install(id, rev, version, current.1)?;
                    self.extensions.menu_dirty = true;
                    let mut warning = None;
                    if first
                        && let Some(p) = self.extensions.panel.as_ref().filter(|p| {
                            p.id == id
                                && p.version == version
                                && p.preview == Some(self.active_tab_id)
                                && p.pins.is_some()
                                && !p.data.is_empty()
                        })
                    {
                        warning = self.extensions.library.store(id, &p.data).err();
                    }
                    self.launch_extension(id, win, cx);
                    if replaces {
                        // Retain this deliberate installation in the current
                        // tab, but never resurrect old views via rollback.
                        self.forget_site_visits(id, true);
                    }
                    if let Some(e) = warning {
                        self.extension_problem(e, cx)
                    } else {
                        self.set_status_toast("Extension ready", false, cx);
                    }
                }
            }
            Action::Access(id, rev, enabled, revoke) => {
                self.extensions.library.access(id, rev, enabled, revoke)?;
                self.forget_site_visits(id, false);
                self.extensions.menu_dirty = true;
                if self.extensions.panel.as_ref().is_some_and(|p| p.id == id) {
                    self.close_extension(cx)
                }
                self.open_extension_view(View::Details(id), win, cx);
            }
            Action::Duplicate(id, v) => {
                let pkg = self.extensions.library.get(id)?.find(v)?.package.clone();
                let new = self.extensions.library.create(pkg)?;
                self.open_extension_view(View::Details(new), win, cx);
            }
            Action::Erase(id, rev, erase) => {
                if self.extensions.panel.as_ref().is_some_and(|p| p.id == id) {
                    self.close_extension(cx)
                }
                self.extensions.authors.retain(|_, (a, _)| *a != id);
                self.extensions.menu_dirty = true;
                self.extensions.library.remove(id, rev, erase)?;
                self.forget_site_visits(id, false);
                self.extension_manager(win, cx);
            }
            Action::Answer(run, id, allow) => self.answer_extension(run, id, allow, win, cx),
            Action::Trust(run) => {
                if let Some(p) = self.extensions.panel.as_mut().filter(|p| p.run == run) {
                    p.trust_open = !p.trust_open;
                }
            }
            Action::Reads(ticket, choice) => self.choose_reads(ticket, choice, win, cx)?,
            Action::AutoLoad(view, revision, enabled) => {
                let mut trust = self
                    .extensions
                    .library
                    .trusted_reads(view)
                    .ok_or("This extension no longer has trusted reads.")?
                    .clone();
                let start = trust
                    .on_open
                    .as_mut()
                    .ok_or("Review a load button first.")?;
                start.enabled = enabled;
                self.extensions
                    .library
                    .set_trusted_reads(view, revision, Some(trust))?;
                self.set_status_toast(
                    if enabled {
                        "Auto-load is on"
                    } else {
                        "Auto-load is off"
                    },
                    false,
                    cx,
                );
            }
            Action::StopReads(view, revision) => {
                self.extensions
                    .library
                    .set_trusted_reads(view, revision, None)?;
                self.set_status_toast("Trusted reads and auto-load are off", false, cx);
            }
            Action::Canvas(slot) => {
                self.close_extension(cx);
                self.open_canvas(slot, win, cx);
            }
        }
        Ok(())
    }
}

fn manifest_summary(m: &Manifest, cx: &Context<BrowserApp>) -> Div {
    let mut list = column()
        .text_sm()
        .child(div().font_semibold().child(m.name.clone()))
        .child(m.description.clone())
        .child(caption(
            m.scope
                .clone()
                .unwrap_or_else(|| "Browser • regular tabs".into()),
            cx,
        ));
    for permission in &m.permissions {
        list = list.child(div().child(format!("•  {}", permission.label())));
    }
    if let Some(selector) = &m.article_links {
        list = list.child(div().font_medium().child("Read linked public articles"))
            .child(caption(format!("Links on this page matching {selector}"), cx))
            .child("While open, this extension can contact those publishers without your cookies and read article text. Opening a new tab asks first.");
    }
    if !m.fields.is_empty() {
        list = list.child(div().font_medium().child("Read page text when open"));
        for (k, v) in &m.fields {
            list = list.child(caption(format!("{k}  ←  {v}"), cx));
        }
    }
    for t in &m.tools {
        let kind = if t.custom {
            "Run reviewed site JavaScript"
        } else if t.write {
            "Request changes"
        } else {
            "Read"
        };
        list = list.child(format!("{kind}  ·  {}", t.name));
        for v in &t.reads {
            list = list.child(caption(format!("Automatic read  {v}"), cx));
        }
    }
    if m.toolbar || m.context_menu || m.command.is_some() {
        let labels = [
            m.toolbar.then_some("Toolbar"),
            m.context_menu.then_some("Context menu"),
            Some("Command palette"),
        ]
        .into_iter()
        .flatten()
        .collect::<Vec<_>>()
        .join("  ·  ");
        list = list.child(caption(labels, cx));
    }
    list
}

impl BrowserApp {
    fn extension_list(&self, cx: &mut Context<Self>) -> Div {
        let mut list=column().gap_3()
            .child(card(cx).child(div().text_base().font_semibold().child("Build with your agent"))
                .child(caption("Describe a tool for this page or turn a conversation into an interactive panel.",cx))
                .child(row().child(button("Create extension",Action::Create,true,cx)).child(button("Import",Action::Import,false,cx)))
                .when(!self.agent().entries.is_empty(),|d|d.child(row().child(button("Make this an extension",Action::Convert,false,cx)))));
        if self.extensions.library.damaged > 0 {
            list = list.child(caption(
                "Some extensions could not be read. Their files were left untouched.",
                cx,
            ));
        }
        if self.extensions.library.damaged_views {
            list = list.child(caption(
                "Could not read the default site views. Automatic opening is off.",
                cx,
            ));
        }
        let mut items = self.extensions.library.items.values().collect::<Vec<_>>();
        items.sort_by_key(|r| {
            (
                !r.installed.as_ref().is_some_and(|s| {
                    self.extension_matches(&s.package.manifest, self.active_tab().unwrap())
                }),
                r.name().to_lowercase(),
            )
        });
        for r in items {
            let id = r.id;
            let Some(s) = r.latest() else {
                list = list.child(
                    card(cx)
                        .child(r.name().to_owned())
                        .child(caption("Removed • saved data retained", cx))
                        .child(row().child(button(
                            "Manage data",
                            Action::View(View::Remove(id, r.revision)),
                            false,
                            cx,
                        ))),
                );
                continue;
            };
            let m = &s.package.manifest;
            let state = if let Some(installed) = &r.installed {
                let state = if r.grant.is_none() {
                    "Access revoked"
                } else if !r.enabled {
                    "Disabled"
                } else if r.draft.is_some() {
                    "New draft"
                } else {
                    "Installed"
                };
                format!("{state}  ·  v{}", installed.revision)
            } else {
                "Draft".into()
            };
            let open = r.installed.as_ref().is_some_and(|a| {
                r.enabled
                    && r.grant.is_some()
                    && self.extension_matches(&a.package.manifest, self.active_tab().unwrap())
            });
            let preview = self.extension_matches(m, self.active_tab().unwrap());
            let needs_attention = self
                .extensions
                .panel
                .as_ref()
                .is_some_and(|p| p.id == id && p.problem.is_some());
            list = list.child(
                card(cx)
                    .child(
                        row()
                            .child(div().font_semibold().child(m.name.clone()))
                            .child(caption(state, cx)),
                    )
                    .when(needs_attention, |d| {
                        d.child(caption(
                            "Needs attention • return to the panel to reload or repair.",
                            cx,
                        ))
                    })
                    .child(caption(m.description.clone(), cx))
                    .child(caption(
                        m.scope.clone().unwrap_or_else(|| "Browser".into()),
                        cx,
                    ))
                    .child(
                        row()
                            .when(open, |d| {
                                d.child(button("Open", Action::Open(id), true, cx))
                            })
                            .when(preview && r.draft.is_some(), |d| {
                                d.child(button(
                                    "Preview",
                                    Action::Preview(id, s.revision),
                                    !open,
                                    cx,
                                ))
                            })
                            .child(button("Manage", Action::View(View::Details(id)), false, cx))
                            .when_some(
                                r.installed
                                    .as_ref()
                                    .filter(|s| open && s.package.manifest.scope.is_some()),
                                |d, s| {
                                    d.child(button(
                                        "Full page",
                                        Action::FullPage(SiteView {
                                            id,
                                            version: s.revision,
                                        }),
                                        false,
                                        cx,
                                    ))
                                },
                            ),
                    ),
            );
        }
        let mut canvas = card(cx)
            .child(div().font_semibold().child("Canvas apps"))
            .child(caption(
                "Structured apps for your new tab, dashboard and sidebar.",
                cx,
            ));
        for (slot, title) in self.canvas.placements() {
            let (slot, place) = match slot.as_str() {
                "newTab" => ("newTab", "New tab"),
                "dashboard" => ("dashboard", "Dashboard"),
                _ => ("sidebar", "Sidebar"),
            };
            canvas = canvas.child(
                row()
                    .child(div().flex_1().truncate().child(title))
                    .child(caption(place, cx))
                    .child(button("Open", Action::Canvas(slot), false, cx)),
            );
        }
        list.child(
            canvas.child(
                row()
                    .child(button(
                        "Create in Canvas",
                        Action::Canvas("canvas"),
                        false,
                        cx,
                    ))
                    .child(button("Apps & access", Action::Canvas("manage"), false, cx)),
            ),
        )
    }

    fn read_settings(
        &self,
        card: Div,
        view: SiteView,
        revision: u64,
        cx: &mut Context<Self>,
    ) -> Div {
        let Some(trust) = self.extensions.library.trusted_reads(view) else {
            return card.child(caption(
                "For eligible saved scripts, choose Trust reads… when the extension asks to load data.", cx,
            ));
        };
        let names = trust.tools.keys().cloned().collect::<Vec<_>>().join(", ");
        let mut settings = card
            .child(div().font_semibold().child("Trusted reads"))
            .child(caption(names, cx));
        let mut actions = row();
        if let Some(start) = &trust.on_open {
            let (summary, action) = if start.enabled {
                (
                    format!("Runs “{}” when opened.", start.label),
                    "Turn off auto-load",
                )
            } else {
                (
                    format!("Auto-load is off for “{}”.", start.label),
                    "Turn on auto-load",
                )
            };
            settings = settings.child(summary);
            actions = actions.child(button(
                action,
                Action::AutoLoad(view, revision, !start.enabled),
                false,
                cx,
            ));
        }
        settings.child(actions.child(button(
            "Stop trusting",
            Action::StopReads(view, revision),
            false,
            cx,
        )))
    }

    fn extension_details(&self, r: &Record, cx: &mut Context<Self>) -> Div {
        let id = r.id;
        let mut list = column().gap_3();
        if let Some(s) = &r.draft {
            let v = s.revision;
            list = list.child(
                card(cx)
                    .child(caption(format!("DRAFT   /   v{v}"), cx))
                    .child(manifest_summary(&s.package.manifest, cx))
                    .child(
                        row()
                            .child(button("Preview", Action::Preview(id, v), false, cx))
                            .child(button(
                                "Review access",
                                Action::View(View::Review(id, r.revision, v)),
                                true,
                                cx,
                            ))
                            .child(button(
                                "Source",
                                Action::View(View::Source(id, v)),
                                false,
                                cx,
                            )),
                    ),
            );
        }
        if let Some(s) = &r.installed {
            let v = s.revision;
            let state = if r.grant.is_none() {
                "Access revoked"
            } else if r.enabled {
                "Enabled"
            } else {
                "Disabled"
            };
            list = list.child(
                card(cx)
                    .child(caption(format!("INSTALLED   /   v{v}   •   {state}"), cx))
                    .child(manifest_summary(&s.package.manifest, cx))
                    .child(row().when(r.grant.is_some(), |d| {
                        d.when(r.enabled, |d| {
                            d.child(button("Open", Action::Open(id), true, cx))
                        })
                        .child(button(
                            if r.enabled { "Disable" } else { "Enable" },
                            Action::Access(id, r.revision, !r.enabled, false),
                            false,
                            cx,
                        ))
                        .child(button(
                            "Revoke access",
                            Action::Access(id, r.revision, false, true),
                            false,
                            cx,
                        ))
                    }))
                    .child(
                        row()
                            .child(button(
                                "Review access",
                                Action::View(View::Review(id, r.revision, v)),
                                r.grant.is_none(),
                                cx,
                            ))
                            .child(button(
                                "Source",
                                Action::View(View::Source(id, v)),
                                false,
                                cx,
                            )),
                    )
                    .when_some(
                        s.package.manifest.scope.as_deref().filter(|scope| {
                            self.extensions.library.default_for(scope)
                                == Some(SiteView { id, version: v })
                        }),
                        |d, _| {
                            d.child(caption("Opens automatically as the default site view.", cx))
                                .child(row().child(button(
                                    "Stop opening automatically",
                                    Action::Default(SiteView { id, version: v }, false),
                                    false,
                                    cx,
                                )))
                        },
                    )
                    .when(
                        r.enabled
                            && r.grant.is_some()
                            && s.package
                                .manifest
                                .tools
                                .iter()
                                .any(|t| t.custom && !t.write),
                        |card| {
                            self.read_settings(card, SiteView { id, version: v }, r.revision, cx)
                        },
                    ),
            );
        }
        if let Some(s) = r.latest() {
            list = list.child(
                row()
                    .child(button("Edit with agent", Action::Edit(id), true, cx))
                    .child(button(
                        "Duplicate",
                        Action::Duplicate(id, s.revision),
                        false,
                        cx,
                    ))
                    .child(button(
                        "Remove",
                        Action::View(View::Remove(id, r.revision)),
                        false,
                        cx,
                    )),
            );
        }
        if !r.history.is_empty() {
            list = list.child(div().font_semibold().child("Version history"));
            for s in &r.history {
                list = list.child(
                    row()
                        .child(format!("v{}", s.revision))
                        .child(button(
                            "Roll back…",
                            Action::View(View::Review(id, r.revision, s.revision)),
                            false,
                            cx,
                        ))
                        .child(button(
                            "Source",
                            Action::View(View::Source(id, s.revision)),
                            false,
                            cx,
                        )),
                );
            }
        }
        list
    }

    fn extension_screen(&self, view: View, cx: &mut Context<Self>) -> ExtResult<Div> {
        Ok(match view {
            View::Library => self.extension_list(cx),
            View::Details(id) => self.extension_details(self.extensions.library.get(id)?, cx),
            View::Review(id, rev, v) => {
                let r = self.extensions.library.get(id)?;
                let snap = r.find(v)?;
                let draft = r.draft.as_ref().is_some_and(|s| s.revision == v);
                let label = if draft {
                    if r.installed.is_some() {
                        "Update"
                    } else {
                        "Keep extension"
                    }
                } else if r.installed.as_ref().is_some_and(|s| s.revision == v) {
                    "Allow access"
                } else {
                    "Restore version"
                };
                let mut summary = card(cx)
                    .child(caption(format!("VERSION {v}   /   SDK 1"), cx))
                    .child(manifest_summary(&snap.package.manifest, cx));
                for tool in &snap.package.manifest.tools {
                    if tool.custom
                        && let Some(code) = self.extension_code(&tool.name)
                    {
                        summary = summary
                            .child(
                                div()
                                    .font_semibold()
                                    .child("Saved site script • can change this page"),
                            )
                            .child(
                                div()
                                    .font_family("Consolas")
                                    .text_xs()
                                    .child(code.to_string()),
                            );
                    }
                }
                column().gap_3().child(summary)
                    .child(caption("This app runs its own code. Only allow sources you trust. Website changes and new addresses require another review. Preview uses temporary storage.",cx))
                    .child(row().child(button("Back",Action::Back,false,cx))
                        .when(self.extensions.review.is_some(),|d|d
                            .when(draft,|d|d.child(button("Try with access",Action::Apply(id,rev,v,true),false,cx)))
                            .child(button(label,Action::Apply(id,rev,v,false),true,cx))))
            }
            View::Source(id, v) => {
                let s = self.extensions.library.get(id)?.find(v)?;
                let src = serde_json::to_string_pretty(&s.package.manifest).unwrap();
                let text = format!(
                    "{src}\n\nHTML\n{}\n\nCSS\n{}\n\nJavaScript\n{}",
                    s.package.files.html, s.package.files.css, s.package.files.js
                );
                let pages = text.chars().count().div_ceil(4800);
                let page = self.extensions.source_page.min(pages.saturating_sub(1));
                column().child(caption(format!("Source v{v}  ·  Page {} of {pages}",page+1),cx))
                    .child(caption("Export includes only source. Check for private values in your code before sharing.",cx))
                    .child(row().when(page>0,|d|d.child(button("Previous",Action::Source(page-1),false,cx)))
                        .when(page+1<pages,|d|d.child(button("Next",Action::Source(page+1),false,cx)))
                        .child(button("Export JSON",Action::Export(id,v),true,cx)))
                    .child(div().font_family("Consolas").text_xs().line_height(px(17.)).child(text.chars().skip(4800*page).take(4800).collect::<String>()))
            }
            View::Remove(id, rev) => {
                let r = self.extensions.library.get(id)?;
                let retained = r.retained.is_some();
                card(cx).child(div().font_semibold().child(r.name().to_owned()))
                    .child(caption(if retained{"Only local data remains. Save a private JSON copy or erase it permanently."}else{"Removing deletes this extension's source, versions and permissions. You can keep its local data or erase it permanently."},cx))
                    .when(retained || r.installed.as_ref().is_some_and(|s|s.package.manifest.permissions.contains(&Capability::Storage)),|d|d
                        .child(caption("Your data can contain private information. It is separate from the shareable app package.",cx))
                        .child(row().child(button("Save private data…",Action::ExportData(id),false,cx))))
                    .child(row().child(button("Cancel",Action::View(View::Library),false,cx))
                        .when(!retained,|d|d.child(button("Remove, keep data",Action::Erase(id,rev,false),false,cx)))
                        .child(button(if retained{"Erase data"}else{"Erase everything"},Action::Erase(id,rev,true),false,cx)))
            }
            View::Panel => return Err("Panel closed.".into()),
        })
    }

    fn extension_trust_button(&self, p: &Running, wide: bool, cx: &mut Context<Self>) -> Button {
        let level = self.trust_level().label();
        let run = p.run;
        Button::new("extension-trust")
            .small()
            .ghost()
            .icon(IconName::Shield)
            .when(wide, |b| b.label(level))
            .tooltip(format!("Agent and extension trust · {level}"))
            .accessibility_label(format!("Change trust · {level}"))
            .on_click(
                cx.listener(move |app, _, win, cx| {
                    app.extension_action(Action::Trust(run), win, cx)
                }),
            )
    }

    fn extension_panel(&self, p: &Running, cx: &mut Context<Self>) -> Div {
        let theme = cx.theme().clone();
        let split = self.extensions.split;
        let mut pane = column().gap_0().flex_1().min_h_0().overflow_hidden();
        let mut header = div()
            .flex()
            .flex_none()
            .items_center()
            .gap_1()
            .h(px(42.))
            .px_2()
            .border_b_1()
            .border_color(theme.border)
            .child(icon(
                IconName::Plug,
                "All extensions",
                Action::View(View::Library),
                cx,
            ))
            .child(
                div()
                    .flex_1()
                    .min_w_0()
                    .truncate()
                    .text_sm()
                    .font_semibold()
                    .child(p.manifest.name.clone()),
            );
        if p.manifest.scope.is_some() && !p.fatal && p.confirm.is_none() {
            if p.preview.is_none() {
                header = header.child(self.extension_trust_button(p, false, cx));
            }
            header = header.child(
                Button::new("extension-use-page")
                    .small()
                    .outline()
                    .icon(IconName::ArrowUpRight)
                    .when(self.settings.dock.width >= 395., |b| b.label("Full page"))
                    .tooltip("Use full page")
                    .accessibility_label("Use full page")
                    .on_click(cx.listener({
                        let run = p.run;
                        move |app, _, win, cx| {
                            app.extension_action(Action::Place(run, true), win, cx)
                        }
                    })),
            );
        }
        if p.preview.is_some() {
            if let Ok(r) = self.extensions.library.get(p.id) {
                header = header.child(button(
                    "Review",
                    Action::View(View::Review(p.id, r.revision, p.version)),
                    true,
                    cx,
                ));
            }
        } else {
            header = header.child(icon(
                IconName::Pencil,
                "Edit with agent",
                Action::Edit(p.id),
                cx,
            ));
        }
        header = header
            .child(icon(
                if split {
                    IconName::Maximize2
                } else {
                    IconName::Bot
                },
                if split {
                    "Use full panel"
                } else {
                    "Show agent"
                },
                Action::Split,
                cx,
            ))
            .child(icon(
                IconName::Ellipsis,
                "Manage extension",
                Action::View(View::Details(p.id)),
                cx,
            ))
            .child(icon(IconName::X, "Close extension", Action::Close, cx));
        pane = pane.child(header);
        self.extension_body(p, pane, cx)
    }

    fn read_review(&self, p: &Running, review: &read_trust::Review, cx: &mut Context<Self>) -> Div {
        let action = |choice| Action::Reads(review.ticket, choice);
        let addition = review.addition.as_deref();
        let title = if addition.is_some() {
            format!("Always allow this read for {}?", p.manifest.name)
        } else {
            format!("Trust reads by {}?", p.manifest.name)
        };
        let mut content = column()
            .gap_3()
            .child(caption("TERNLET  /  TRUSTED READS", cx))
            .child(div().text_lg().font_semibold().child(title))
            .child(caption(format!("Version {}  ·  {}", p.version, p.manifest.scope.as_deref().unwrap_or_default()), cx))
            .child(if addition.is_some() {
                "This extension can run the script below on this site for other numeric IDs without asking again. Your other reads and auto-load setting stay the same."
            } else {
                "While open on this site, this version can run the scripts below without asking each time. This covers reads with no inputs, numbers or numeric IDs."
            })
            .child(div().rounded_md().p_3().bg(cx.theme().warning.opacity(0.1))
                .child("Saved JavaScript runs as you on the site and could change it. Trust only scripts you recognize."));
        let mut scripts = column();
        for name in review.trust.tools.keys() {
            if addition.is_some_and(|new| new != name) {
                continue;
            }
            scripts = scripts.child(div().font_semibold().child(name.clone()));
            if review.code
                && let Some(code) = self.extension_code(name)
            {
                scripts = scripts.child(
                    div()
                        .font_family("Consolas")
                        .text_xs()
                        .child(code.to_owned()),
                );
            }
        }
        content = content.child(scripts).child(row().child(button(
            if review.code {
                "Hide scripts"
            } else {
                "Show scripts"
            },
            action(Choice::Code),
            false,
            cx,
        )));
        let startup = review.trust.on_open.as_ref().filter(|_| addition.is_none());
        if let Some(start) = startup {
            content = content.child(div().font_medium().child(format!(
                "Auto-load runs “{}” when this extension opens or connects to a new page.",
                start.label
            )));
        }
        content
            .child(caption(
                "Saved in this profile. Choose Stop trusting in Manage extension to ask again.",
                cx,
            ))
            .child(
                row()
                    .child(button("Back", action(Choice::Back), false, cx))
                    .child(button(
                        if addition.is_some() {
                            "Always allow"
                        } else {
                            "Trust reads"
                        },
                        action(Choice::Trust { auto_load: false }),
                        startup.is_none(),
                        cx,
                    ))
                    .when(startup.is_some(), |d| {
                        d.child(button(
                            "Trust & auto-load",
                            action(Choice::Trust { auto_load: true }),
                            true,
                            cx,
                        ))
                    }),
            )
    }

    fn extension_body(&self, p: &Running, mut pane: Div, cx: &mut Context<Self>) -> Div {
        let theme = cx.theme().clone();
        if let Some(c) = &p.confirm {
            let content = if let Some(review) = c.reads.as_ref().filter(|r| r.since.is_some()) {
                self.read_review(p, review, cx)
            } else {
                let level = self.trust_level();
                let actions = row()
                    .child(button(
                        "Deny",
                        Action::Answer(p.run, c.id, false),
                        false,
                        cx,
                    ))
                    .child(button(
                        "Allow once",
                        Action::Answer(p.run, c.id, true),
                        true,
                        cx,
                    ))
                    .when_some(
                        c.reads.as_ref().filter(|_| level == TrustLevel::Balanced),
                        |d, review| {
                            d.child(button(
                                if review.addition.is_some() {
                                    "Always allow…"
                                } else {
                                    "Trust reads…"
                                },
                                Action::Reads(review.ticket, Choice::Review),
                                false,
                                cx,
                            ))
                        },
                    );
                let script = c.registration.as_ref().filter(|t| t.source.is_custom());
                let eligible = p.preview.is_none()
                    && c.registration.as_ref().is_some_and(|t| {
                        !t.source.is_custom()
                            || c.reads.is_some()
                            || (crate::permissions::read_script_call(t, &c.args["args"])
                                && p.manifest
                                    .tools
                                    .iter()
                                    .any(|s| s.name == t.name && !s.write))
                    });
                column()
                    .child(caption(format!("TERNLET  /  EXTENSION  ·  {}", p.manifest.name), cx))
                    .child(div().font_semibold().child(c.title.clone()))
                    .child(
                        div()
                            .font_family("Consolas")
                            .text_xs()
                            .child(c.details.clone()),
                    )
                    .child(actions)
                    .when(eligible, |d| {
                        d.child(div().mt_2().font_medium().text_sm().child("Agent and extensions · This tab"))
                            .child(self.trust_choices(Some((p.run, c.id)), cx))
                    })
                    .when_some(script.filter(|_| !eligible), |d, tool| {
                        let hint = if p.preview.is_some() {
                            "Previews ask every time. Keep the extension before trusting its reads."
                        } else if p.manifest.tools.iter().any(|s| s.name == tool.name && s.write) {
                            "This script can make changes, so each request needs approval."
                        } else {
                            "Only simple reads with no inputs, numeric IDs or supported number fields can be remembered. This request needs approval each time."
                        };
                        d.child(caption(hint, cx))
                    })
            };
            return pane.child(
                div()
                    .id("extension-confirm")
                    .overflow_y_scroll()
                    .flex_1()
                    .p_3()
                    .when(p.page, |d| {
                        d.flex().flex_col().items_center().pt_8().bg(theme.sidebar)
                    })
                    .child(
                        card(cx)
                            .when(p.page, |d| d.w_full().max_w(px(580.)).flex_none().p_5())
                            .child(content),
                    ),
            );
        }
        if p.trust_open && p.preview.is_none() {
            pane = pane.child(
                column()
                    .flex_none()
                    .p_3()
                    .bg(theme.sidebar)
                    .child(caption("Agent and extensions · This tab", cx))
                    .child(self.trust_choices(None, cx)),
            );
        }
        if p.preview.is_some() {
            let state = if p.pins.is_some() {
                "Connected preview"
            } else {
                "Preview • review to connect"
            };
            pane = pane.child(
                div()
                    .flex_none()
                    .px_3()
                    .py_1()
                    .bg(theme.primary.opacity(0.10))
                    .text_color(theme.foreground)
                    .text_xs()
                    .child(format!("{state}   ·   v{}", p.version)),
            );
        }
        if let Some(problem) = &p.problem {
            pane = pane.child(
                column()
                    .flex_none()
                    .p_2()
                    .bg(theme.warning.opacity(0.1))
                    .child(div().text_xs().child(problem.clone()))
                    .child(
                        row()
                            .child(button("Ask agent to repair", Action::Edit(p.id), false, cx))
                            .child(button("Reload", Action::Reload, false, cx)),
                    ),
            );
        }
        if !p.fatal && !p.ready {
            pane = pane.child(div().p_3().child(caption("Starting panel…", cx)));
        } else if !p.fatal {
            pane = pane.child(
                div()
                    .min_h_0()
                    .flex_1()
                    .child(WebViewViewport::companion(self.webview_host.clone())),
            );
        }
        pane
    }

    /// The identity strip and the route back to the real website stay in
    /// native chrome. No part of this row can be covered by extension HTML.
    pub(in crate::browser) fn extension_page(&self, width: f32, cx: &mut Context<Self>) -> Div {
        let Some(p) = self.page_panel() else {
            return div();
        };
        let theme = cx.theme().clone();
        let site = p.manifest.scope.as_deref().unwrap_or_default();
        let current = self.extensions.library.default_for(site);
        let pinned = current == Some(p.key());
        let reader = self.page_is_active(p);
        let run = p.run;
        let key = p.key();
        let mut header = div()
            .flex()
            .items_center()
            .flex_none()
            .h(px(40.))
            .px_2()
            .gap_2()
            .text_sm()
            .bg(theme.sidebar)
            .border_b_1()
            .border_color(theme.border)
            .child(icon(
                IconName::Plug,
                "All extensions",
                Action::View(View::Library),
                cx,
            ))
            .child(
                div()
                    .flex()
                    .flex_1()
                    .min_w_0()
                    .items_center()
                    .gap_2()
                    .overflow_hidden()
                    .child(
                        div()
                            .min_w_0()
                            .truncate()
                            .font_semibold()
                            .child(p.manifest.name.clone()),
                    )
                    .when(reader && p.preview.is_none() && p.confirm.is_none(), |d| {
                        d.child(self.extension_trust_button(p, width >= 810., cx))
                    })
                    .when(width >= 810. && (!reader || p.preview.is_some()), |d| {
                        d.child(
                            caption(
                                if !reader {
                                    "Original page"
                                } else {
                                    "Site view"
                                },
                                cx,
                            )
                            .flex_none(),
                        )
                    })
                    .when(width >= 1060., |d| {
                        d.child(
                            caption(site.trim_start_matches("https://").to_owned(), cx)
                                .min_w_0()
                                .truncate(),
                        )
                    }),
            );
        if p.preview.is_some() {
            if let Ok(r) = self.extensions.library.get(p.id) {
                header = header.child(button(
                    "Review",
                    Action::View(View::Review(p.id, r.revision, p.version)),
                    true,
                    cx,
                ));
            }
        } else if (reader || pinned) && p.confirm.is_none() && p.ready {
            let label = if pinned {
                "Default view"
            } else {
                "Use by default"
            };
            let hint = if pinned {
                format!("Stop opening automatically on {site}")
            } else if let Some(other) = current
                .and_then(|v| self.extensions.library.get(v.id).ok())
                .and_then(|r| r.installed.as_ref())
            {
                format!(
                    "Replace {} as the default view for {site}",
                    other.package.manifest.name
                )
            } else {
                format!("Always open this extension on {site}")
            };
            header = header.child(
                Button::new("site-view-default")
                    .small()
                    .when(pinned, |b| b.outline())
                    .when(!pinned, |b| b.ghost())
                    .icon(if pinned {
                        IconName::CircleCheck
                    } else {
                        IconName::Pin
                    })
                    .when(width >= 685., |b| b.label(label))
                    .tooltip(hint.clone())
                    .accessibility_label(hint)
                    .on_click(cx.listener(move |app, _, win, cx| {
                        app.extension_action(Action::Default(key, !pinned), win, cx)
                    })),
            );
        }
        header = header
            .child(button(
                if reader {
                    "Show original"
                } else {
                    "Show extension"
                },
                Action::Original(run),
                !reader,
                cx,
            ))
            .when(width >= 570., |d| {
                d.child(button("Side panel", Action::Place(run, false), false, cx))
            })
            .when(width < 570., |d| {
                d.child(icon(
                    IconName::PanelRightOpen,
                    "Side panel",
                    Action::Place(run, false),
                    cx,
                ))
            })
            .when(width >= 745., |d| {
                d.child(icon(
                    IconName::Pencil,
                    "Edit with agent",
                    Action::Edit(p.id),
                    cx,
                ))
            })
            .child(icon(
                IconName::Ellipsis,
                "Manage extension",
                Action::View(View::Details(p.id)),
                cx,
            ))
            .child(icon(IconName::X, "Close extension", Action::Close, cx));
        let mut pane = column().gap_0().size_full().overflow_hidden().child(header);
        if let Some(note) = &self.extensions.note {
            pane = pane.child(
                div()
                    .p_2()
                    .text_xs()
                    .bg(theme.warning.opacity(0.1))
                    .child(note.clone()),
            );
        }
        if reader {
            self.extension_body(p, pane, cx)
        } else {
            pane.child(
                div()
                    .flex_1()
                    .min_h_0()
                    .child(WebViewViewport::new(self.webview_host.clone())),
            )
        }
    }

    pub(in crate::browser) fn extension_dock(&self, cx: &mut Context<Self>) -> impl IntoElement {
        let view = self.extensions.view.unwrap_or(View::Library);
        let theme = cx.theme().clone();
        let mut dock = column()
            .gap_0()
            .size_full()
            .pl_2()
            .bg(theme.sidebar)
            .text_sm()
            .border_l_1()
            .border_color(theme.border)
            .overflow_hidden();
        if let Some(note) = &self.extensions.note {
            dock = dock.child(
                div()
                    .p_2()
                    .text_xs()
                    .bg(theme.warning.opacity(0.1))
                    .child(note.clone()),
            );
        }
        if let Some(panel) = self
            .extensions
            .panel
            .as_ref()
            .filter(|_| view == View::Panel)
        {
            let mut active = self.extension_panel(panel, cx);
            if self.extension_shows_chat() {
                active = div()
                    .flex()
                    .flex_col()
                    .h(relative(0.54))
                    .flex_none()
                    .min_h_0()
                    .child(active);
                return dock.child(active).child(
                    div()
                        .flex_1()
                        .min_h_0()
                        .border_t_1()
                        .border_color(theme.border)
                        .child(self.render_inspector_panel(cx)),
                );
            }
            return dock.child(active);
        }
        let title = match view {
            View::Details(_) => "Manage extension",
            View::Source(..) => "Source",
            View::Remove(..) => "Remove extension",
            View::Review(..) => "Review access",
            _ => "Extensions",
        };
        let back = match view {
            View::Source(id, _) | View::Remove(id, _) => View::Details(id),
            _ => View::Library,
        };
        let header = div()
            .flex()
            .items_center()
            .gap_2()
            .flex_none()
            .p_3()
            .when(view != View::Library, |d| {
                d.child(icon(IconName::ArrowLeft, "Back", Action::View(back), cx))
            })
            .child(div().flex_1().text_base().font_semibold().child(title))
            .when(self.extensions.panel.is_some(), |d| {
                let label = if self.page_panel().is_some() {
                    "Return to page"
                } else {
                    "Return to panel"
                };
                d.child(button(label, Action::Back, false, cx))
            })
            .child(icon(IconName::X, "Close extensions", Action::Close, cx));
        let body = self
            .extension_screen(view, cx)
            .unwrap_or_else(|e| column().child(e));
        dock.child(header).child(
            div()
                .id(SharedString::from(format!("ext-scroll-{view:?}")))
                .min_h_0()
                .flex_1()
                .overflow_y_scroll()
                .px_3()
                .pb_4()
                .child(body),
        )
    }
}
