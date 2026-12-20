use super::*;
use attachments::Import;

#[derive(Clone, Debug, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub(in crate::browser) struct ArtifactCard {
    name: String,
    folder: Option<Uuid>,
    bytes: u64,
    digest: String,
    #[serde(default)]
    request_open: bool,
    #[serde(skip)]
    live: Option<Artifact>,
}

impl ArtifactCard {
    fn new(item: Artifact, key: Uuid) -> Self {
        let managed = item.workspace == "artifacts";
        let name = if managed {
            item.relative.clone()
        } else {
            item.path
                .file_name()
                .unwrap_or_default()
                .to_string_lossy()
                .into_owned()
        };
        Self {
            name,
            folder: managed.then_some(key),
            bytes: item.bytes,
            digest: item.digest.clone(),
            request_open: item.request_open,
            live: Some(item),
        }
    }

    // In-memory History must retire live project paths just like JSON restore.
    pub(in crate::browser) fn receipt(&self) -> Self {
        Self {
            live: None,
            ..self.clone()
        }
    }

    fn file(&self, profile: &Path) -> Option<Artifact> {
        if self.live.is_some() {
            return self.live.clone();
        }
        let folder = self.folder?;
        if self
            .name
            .split(['/', '\\'])
            .any(|s| s.is_empty() || s == "." || s == ".." || s.contains(':'))
        {
            return None;
        }
        let path = profile
            .join("artifacts")
            .join(folder.to_string())
            .join(&self.name);
        Some(Artifact {
            workspace: "artifacts".into(),
            relative: self.name.clone(),
            path,
            bytes: self.bytes,
            digest: self.digest.clone(),
            request_open: false,
        })
    }

    pub(in crate::browser) fn render(
        self,
        id: usize,
        app: &BrowserApp,
        entity: Entity<BrowserApp>,
        cx: &App,
    ) -> AnyElement {
        let theme = cx.theme();
        let kind = self
            .name
            .rsplit('.')
            .next()
            .unwrap_or("file")
            .to_ascii_uppercase();
        let file = self.file(&app.file_profile());
        let can_open = file.as_ref().is_some_and(|f| {
            webview_host::local_file::EXTENSIONS.iter().any(|e| {
                f.path
                    .extension()
                    .is_some_and(|x| x.eq_ignore_ascii_case(*e))
            })
        });
        let label = if self.request_open {
            "Preview requested"
        } else if self.folder.is_some() {
            "Generated file"
        } else {
            "Workspace file"
        };
        let inline = format!(
            "{label}  ·  {}",
            super::controls::bytes(self.bytes as usize)
        );
        let button = |key: &str, title: &str, icon: IconName, action: CardAction| {
            let e = entity.clone();
            let file = file.clone();
            let button = Button::new(SharedString::from(format!("artifact-{id}-{key}")))
                .xsmall()
                .icon(icon)
                .tooltip(action.hint())
                .on_click(move |_, win, cx| {
                    if let Some(item) = file.clone() {
                        e.update(cx, |app, cx| app.card_action(item, action, win, cx));
                    }
                });
            let button = if title.is_empty() {
                button
            } else {
                button.label(title.to_owned())
            };
            if matches!(action, CardAction::Open) {
                button.primary()
            } else {
                button.ghost()
            }
        };
        div()
            .px_3()
            .py_1()
            .child(
                div()
                    .p_3()
                    .rounded_lg()
                    .border_1()
                    .border_color(theme.border)
                    .bg(theme.primary.opacity(0.045))
                    .flex()
                    .flex_col()
                    .gap_2()
                    .min_w_0()
                    .child(
                        div()
                            .flex()
                            .gap_2()
                            .items_center()
                            .child(
                                div()
                                    .rounded_md()
                                    .px_2()
                                    .py_1()
                                    .bg(theme.primary.opacity(0.12))
                                    .text_color(theme.primary)
                                    .text_xs()
                                    .font_medium()
                                    .child(truncate_str(&kind, 6)),
                            )
                            .child(
                                div()
                                    .min_w_0()
                                    .flex_1()
                                    .child(
                                        div().truncate().text_sm().font_medium().child(self.name),
                                    )
                                    .child(
                                        div()
                                            .text_xs()
                                            .text_color(theme.muted_foreground)
                                            .child(inline),
                                    ),
                            ),
                    )
                    .when(file.is_some(), |d| {
                        d.child(
                            div()
                                .flex()
                                .flex_wrap()
                                .gap_1()
                                .items_center()
                                .when(can_open, |row| {
                                    row.child(button(
                                        "open",
                                        "Open",
                                        IconName::ExternalLink,
                                        CardAction::Open,
                                    ))
                                })
                                .child(button(
                                    "save",
                                    "Save as",
                                    IconName::Download,
                                    CardAction::Save,
                                ))
                                .child(button("show", "", IconName::FolderOpen, CardAction::Show))
                                .child(button(
                                    "attach",
                                    "",
                                    IconName::Paperclip,
                                    CardAction::Attach,
                                ))
                                .child(button("refine", "", IconName::Pencil, CardAction::Refine))
                                .child(button("new", "", IconName::Plus, CardAction::NewChat)),
                        )
                    })
                    .when(file.is_none(), |d| {
                        d.child(
                            div().text_xs().text_color(theme.muted_foreground).child(
                                "Workspace access ended. Select the file to attach it again.",
                            ),
                        )
                    }),
            )
            .into_any_element()
    }
}

#[derive(Clone, Copy)]
enum CardAction {
    Open,
    Save,
    Show,
    Attach,
    Refine,
    NewChat,
}

impl CardAction {
    fn hint(self) -> &'static str {
        match self {
            Self::Open => "Open in Ternlet",
            Self::Save => "Save a copy to a new file",
            Self::Show => "Show in Explorer",
            Self::Attach => "Attach snapshot",
            Self::Refine => "Refine this file",
            Self::NewChat => "Attach to a new conversation",
        }
    }
}

impl BrowserApp {
    // Keep ownership on the original tab. Opening a preview never moves a
    // session or grants the new tab access to the creator's workspace.
    pub(super) fn preview_owner(&self) -> Option<TabId> {
        let current = self
            .active_tab()
            .filter(|t| !t.is_inprivate && !t.loading)?;
        let (owner, key) = current.preview_chat?;
        (owner != current.id
            && local_file::is_file(&current.url)
            && self.tabs.iter().any(|t| t.id == owner && !t.is_inprivate)
            && self
                .agents
                .sessions
                .get(&owner)
                .is_some_and(|s| s.local.output_key == key))
        .then_some(owner)
    }

    pub(super) fn record_artifact(&mut self, owner: TabId, item: Artifact, cx: &mut Context<Self>) {
        let s = &mut self.agents[owner];
        // Successive writes in one turn update the existing card instead of
        // pushing the whole transcript out of view.
        if let Some((ix,ChatEntry::Artifact{card,..}))=s.entries.iter_mut().enumerate().rev()
            .take_while(|(_,e)| !matches!(e,ChatEntry::User{..}))
            .find(|(_,e)|matches!(e,ChatEntry::Artifact{card,..} if card.live.as_ref().is_some_and(|a| a.path==item.path))) {
            *card=ArtifactCard::new(item,s.local.output_key);
            s.scroller.update(cx,|sc,cx|sc.remeasure_items(ix..ix+1,cx));
            self.schedule_chat_save(cx);
        } else {
            let card=ArtifactCard::new(item,s.local.output_key);
            let id=self.next_chat_id;
            self.next_chat_id+=1;
            self.push_chat_entry(owner,ChatEntry::Artifact{id,card},cx);
        }
        cx.notify();
    }

    fn card_action(
        &mut self,
        item: Artifact,
        action: CardAction,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let owner = self.active_tab_id;
        if self.agent().busy() && matches!(action, CardAction::NewChat) {
            self.local_issue(
                owner,
                "Wait for this turn to finish before starting a new conversation.",
                cx,
            );
            return;
        }
        if matches!(action, CardAction::Attach | CardAction::NewChat) {
            if matches!(action, CardAction::NewChat) {
                self.start_new_chat(window, cx);
            }
            self.import(vec![Import::Artifact(item)], cx);
            self.focus_agent_chat(window, cx);
            return;
        }
        let bytes = match workspace_files::verify_artifact(&item) {
            Ok(bytes) => bytes,
            Err(e) => {
                self.local_issue(owner, e, cx);
                return;
            }
        };
        match action {
            CardAction::Open => match webview_host::local_file::from_path(&item.path) {
                Err(message) => self.local_issue(owner, message, cx),
                Ok(url) => {
                    let key = self.agent().local.output_key;
                    let existing = self
                        .tabs
                        .iter()
                        .find(|t| !t.is_inprivate && t.url == url)
                        .map(|t| t.id);
                    if let Some(id) = existing {
                        self.switch_tab(id, window, cx);
                    } else {
                        self.open_new_tab(url.clone(), window, cx);
                    }
                    // Attribute this exact preview to the user-selected card,
                    // even if another chat has an older receipt for its path.
                    if let Some(tab) = self.tab_mut(self.active_tab_id).filter(|t| t.url == url) {
                        tab.preview_chat = Some((owner, key));
                    }
                    self.set_status_toast(
                        "Preview open. Use Local file to turn on automatic reload.",
                        false,
                        cx,
                    );
                }
            },
            CardAction::Save => {
                let name = item.path.file_name().and_then(|s| s.to_str());
                let dir = self
                    .effective_download_folder()
                    .or_else(|| std::env::var_os("USERPROFILE").map(PathBuf::from))
                    .unwrap_or_default();
                let save = cx.prompt_for_new_path(&dir, name);
                let runtime = self.runtime.clone();
                cx.spawn(async move |this, cx| {
                    let Ok(Ok(Some(path))) = save.await else {
                        return;
                    };
                    let result = runtime
                        .spawn_blocking(move || {
                            if path.extension() != item.path.extension() {
                                return Err(
                                    "Keep the original file extension when saving.".to_string()
                                );
                            }
                            workspace_files::save_copy(&path, &bytes)
                        })
                        .await
                        .unwrap_or_else(|_| Err("Could not save this copy.".into()));
                    let _ = this.update(cx, |app, cx| match result {
                        Ok(()) => app.set_status_toast("Copy saved", false, cx),
                        Err(e) => app.set_status_toast(e, true, cx),
                    });
                })
                .detach();
            }
            CardAction::Show => cx.reveal_path(&item.path),
            CardAction::Refine => {
                let local = &self.agent().local;
                let active = local.folders.iter().chain(local.managed.iter()).any(|w| {
                    w.is_active()
                        && w.id() == item.workspace
                        && w.root().join(&item.relative) == item.path
                });
                let prompt = if active {
                    format!("Update {} in workspace {}. ", item.relative, item.workspace)
                } else {
                    self.import(vec![Import::Artifact(item)], cx);
                    "Create a revised copy from the attached snapshot. ".to_owned()
                };
                self.agent()
                    .composer
                    .update(cx, |s, cx| s.insert(prompt, window, cx));
                self.focus_agent_chat(window, cx);
            }
            _ => {}
        }
    }
}

#[cfg(test)]
mod tests {
    use super::{Artifact, ArtifactCard, Uuid};

    #[test]
    fn managed_card_survives_without_restoring_access_to_a_project_folder() {
        let profile = tempfile::tempdir().unwrap();
        let key = Uuid::new_v4();
        let entry = |workspace: &str, name: &str| {
            let item = Artifact {
                workspace: workspace.into(),
                relative: name.into(),
                path: profile.path().join(name),
                digest: "123".into(),
                bytes: 123,
                request_open: false,
            };
            let card = ArtifactCard::new(item, key);
            let restored = card.receipt();
            assert!(restored.live.is_none());
            assert_eq!(
                restored.file(profile.path()).is_some(),
                workspace == "artifacts" && !name.starts_with("..")
            );
            let stored = serde_json::to_string(&card).unwrap();
            assert!(!stored.contains("Users"));
            serde_json::from_str::<ArtifactCard>(&stored)
                .unwrap()
                .file(profile.path())
        };
        assert_eq!(
            entry("artifacts", "reports/chart.html").unwrap().path,
            profile
                .path()
                .join("artifacts")
                .join(key.to_string())
                .join("reports/chart.html")
        );
        assert!(entry("artifacts", "../chart.html").is_none());
        assert!(entry("project", "chart.html").is_none());
    }
}
