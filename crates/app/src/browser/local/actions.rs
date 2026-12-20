use super::*;
use attachments::Import;
use base64::{Engine as _, engine::general_purpose::STANDARD};

#[derive(Clone, Copy)]
pub(in crate::browser) enum Action {
    Files,
    Document,
    Documents,
    Tabs,
    Screenshot,
    Paste,
    Workspace,
    Downloads,
    Tools,
}

fn clipboard_files(item: &ClipboardItem) -> Vec<Import> {
    // File drops often have a text fallback containing absolute paths.
    // Always consume that fallback when an attachment format is present.
    let paths: Vec<_> = item
        .entries()
        .iter()
        .filter_map(|e| match e {
            ClipboardEntry::ExternalPaths(p) => Some(p.paths()),
            _ => None,
        })
        .flatten()
        .cloned()
        .map(Import::Path)
        .collect();
    if !paths.is_empty() {
        return paths;
    }
    item.entries()
        .iter()
        .enumerate()
        .filter_map(|(i, e)| {
            let ClipboardEntry::Image(img) = e else {
                return None;
            };
            let suffix = match img.format {
                ImageFormat::Jpeg => "jpg",
                ImageFormat::Webp => "webp",
                ImageFormat::Png => "png",
                ImageFormat::Bmp => "bmp",
                ImageFormat::Gif => "gif",
                ImageFormat::Ico => "ico",
                ImageFormat::Svg => "svg",
                _ => "unsupported",
            };
            let stamp = chrono::Local::now().format("%H%M%S");
            Some(Import::Bytes(
                format!("Paste {stamp}-{}.{suffix}", i + 1),
                img.bytes.clone(),
            ))
        })
        .collect()
}

impl BrowserApp {
    pub(in crate::browser) fn local_actions(&self) -> Vec<(Action, &'static str, IconName)> {
        let mut items = vec![
            (Action::Files, "Attach files…", IconName::Paperclip),
            (Action::Paste, "Paste from clipboard", IconName::Clipboard),
        ];
        if let Some(tab) = self.active_tab().filter(|t| !t.is_inprivate) {
            if webview_host::local_file::is_file(&tab.url) {
                items.push((Action::Document, "Attach open document", IconName::File));
            } else if self
                .tabs
                .iter()
                .any(|t| !t.is_inprivate && webview_host::local_file::is_file(&t.url))
            {
                items.push((Action::Documents, "Attach open document…", IconName::File));
            }
            if tab.agent_visible() && self.tabs.iter().any(|t| t.id != tab.id && t.can_attach()) {
                items.push((Action::Tabs, "Attach open tab (@tab)…", IconName::Globe));
            }
            if tab.webview_created && !tab.loading {
                items.push((
                    Action::Screenshot,
                    "Attach page screenshot",
                    IconName::Camera,
                ));
            }
            items.push((
                Action::Workspace,
                "Add workspace folder…",
                IconName::FolderOpen,
            ));
            if self
                .downloads
                .iter()
                .any(|d| d.state == DownloadState::Completed)
            {
                items.push((Action::Downloads, "Recent downloads", IconName::Download));
            }
        }
        items.push((Action::Tools, "Manage tools", IconName::Wrench));
        items
    }

    pub(in crate::browser) fn local_action(
        &mut self,
        action: Action,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let owner = self.active_tab_id;
        let key = self.agent().local.key;
        let private = tab_is_inprivate(&self.tabs, owner) != Some(false);
        self.agents[owner].local.problem = None;
        match action {
            Action::Files | Action::Workspace => {
                let files = matches!(action, Action::Files);
                if !files && private {
                    return;
                }
                let paths = cx.prompt_for_paths(PathPromptOptions {
                    files,
                    directories: !files,
                    multiple: files,
                    prompt: Some(
                        if files {
                            "Attach files"
                        } else {
                            "Choose workspace"
                        }
                        .into(),
                    ),
                });
                cx.spawn_in(window, async move |this, cx| {
                    let result = paths.await;
                    let _ = this.update_in(cx, |app, win, cx| {
                        if !app.current_chat(owner, key) || app.active_tab_id != owner {
                            return;
                        }
                        match result {
                            Ok(Ok(Some(mut items))) if files => {
                                app.import(items.drain(..).map(Import::Path).collect(), cx);
                                app.focus_agent_chat(win, cx);
                            }
                            Ok(Ok(Some(mut items))) => {
                                if let Some(folder) = items.pop() {
                                    app.review_folder(folder, cx);
                                }
                            }
                            Ok(Ok(None)) => {}
                            _ => app.local_issue(
                                owner,
                                "Could not open the file picker. Try dragging the files here.",
                                cx,
                            ),
                        }
                    });
                })
                .detach();
            }
            Action::Screenshot if !private => self.stage_screenshot(window, cx),
            Action::Document if !private => {
                if let Some(path) = self
                    .active_tab()
                    .and_then(|t| webview_host::local_file::path(&t.url))
                {
                    self.import(vec![Import::Path(path)], cx);
                    self.focus_agent_chat(window, cx);
                }
            }
            Action::Paste => {
                if let Some(item) = cx.read_from_clipboard() {
                    if !self.paste_files(&item, cx)
                        && let Some(text) = item.text()
                    {
                        self.agent()
                            .composer
                            .update(cx, |input, cx| input.insert(text, window, cx));
                    }
                    self.focus_agent_chat(window, cx);
                } else {
                    self.local_issue(owner, "Copy text, files or an image first.", cx);
                }
            }
            Action::Tools => self.toggle_local_view(View::Tools, cx),
            Action::Documents if !private => self.toggle_local_view(View::Documents, cx),
            Action::Tabs if !private => self.toggle_local_view(View::Tabs, cx),
            Action::Downloads if !private => self.toggle_local_view(View::Downloads, cx),
            _ => {}
        }
        cx.notify();
    }

    pub(in crate::browser) fn paste_files(
        &mut self,
        item: &ClipboardItem,
        cx: &mut Context<Self>,
    ) -> bool {
        let files = clipboard_files(item);
        if !files.is_empty() {
            self.import(files, cx);
            return true;
        }
        if let Some(text) = item.text().filter(|t| t.len() >= 8_192) {
            if text.len() > ternlet_documents::MAX_BYTES {
                self.local_issue(
                    self.active_tab_id,
                    "Clipboard text exceeds 16 MiB. Paste a smaller excerpt.",
                    cx,
                );
            } else {
                self.agents[self.active_tab_id].local.pending_text = Some(text);
                cx.notify();
            }
            return true;
        }
        false
    }

    pub(super) fn stage_screenshot(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let Some(tab) = self
            .active_tab()
            .filter(|t| !t.loading && !t.is_inprivate && t.webview_created)
        else {
            return;
        };
        let owner = tab.id;
        let url = tab.url.clone();
        let key = self.agent().local.key;
        let token = Uuid::new_v4();
        self.agents[owner]
            .local
            .processing
            .push((token, "Page screenshot".into()));
        let (tx, rx) = oneshot::channel();
        self.dispatch_cdp_call(
            cx,
            None,
            owner,
            "Page.captureScreenshot",
            r#"{"format":"png"}"#,
            tx,
        );
        cx.spawn_in(window, async move |this, cx| {
            let bytes = rx
                .await
                .ok()
                .and_then(Result::ok)
                .and_then(|s| serde_json::from_str::<Value>(&s).ok())
                .and_then(|v| STANDARD.decode(v["data"].as_str()?).ok());
            let _ = this.update_in(cx, |app, win, cx| {
                if !app.current_chat(owner, key) {
                    return;
                }
                app.agents[owner]
                    .local
                    .processing
                    .retain(|(id, _)| *id != token);
                if let Some(bytes) = bytes
                    && app.active_tab().is_some_and(|t| {
                        t.id == owner && t.url == url && !t.loading && !t.is_inprivate
                    })
                {
                    app.import(vec![Import::Bytes("Page screenshot.png".into(), bytes)], cx);
                    app.focus_agent_chat(win, cx);
                } else {
                    app.local_issue(
                        owner,
                        "Screenshot unavailable or the page changed. Try again.",
                        cx,
                    );
                }
            });
        })
        .detach();
    }

    pub(in crate::browser) fn attach_drop(
        &mut self,
        paths: Vec<PathBuf>,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        self.import(paths.into_iter().map(Import::Path).collect(), cx);
        self.focus_agent_chat(window, cx);
    }

    pub(in crate::browser) fn toggle_local_view(&mut self, next: View, cx: &mut Context<Self>) {
        if matches!(next, View::Tools | View::Workspace) && !self.agent().busy() {
            self.bind_local_recipient(self.active_tab_id, cx);
        }
        let local = &mut self.agents[self.active_tab_id].local;
        local.view = if local.view == next {
            View::Composer
        } else {
            next
        };
        if local.view != View::Workspace {
            local.pending_folder = None;
        }
        cx.notify();
    }

    pub(in crate::browser) fn review_folder(&mut self, path: PathBuf, cx: &mut Context<Self>) {
        if !self.active_tab().is_some_and(|t| !t.is_inprivate) {
            return;
        }
        self.bind_local_recipient(self.active_tab_id, cx);
        self.show_agent_panel();
        let local = &mut self.agents[self.active_tab_id].local;
        local.pending_folder = Some(path);
        local.view = View::Workspace;
        cx.notify();
    }

    pub(super) fn set_folder(
        &mut self,
        id: Option<String>,
        level: Option<Access>,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let owner = self.active_tab_id;
        if tab_is_inprivate(&self.tabs, owner) != Some(false) {
            return;
        }
        if self.agent().busy() {
            if id.is_none() {
                self.local_issue(
                    owner,
                    "Finish or stop the current turn before granting a new folder.",
                    cx,
                );
                return;
            }
            self.stop_agent(owner, window, cx);
        }
        let session = &mut self.agents[owner];
        let local = &mut session.local;
        if let Some(id) = id {
            if let Some(ix) = local.folders.iter().position(|g| g.id() == id) {
                if let Some(level) = level {
                    local.folders[ix].set_permission(level);
                } else {
                    local.folders.remove(ix).revoke();
                }
            }
        } else if let (Some(level), Some(path)) = (level, local.pending_folder.take()) {
            if local.folders.iter().any(|w| w.root() == path) {
                local.problem =
                    Some("Already shared. Choose the permission beside this folder.".into());
            } else if local.folders.len() >= 8 {
                local.problem = Some("Revoke a folder before adding another (limit 8).".into());
            } else {
                match Workspace::grant(&path, level) {
                    Ok(w) if local.folders.iter().any(|existing| existing.same_root(&w)) => {
                        local.problem = Some(
                            "Already shared. Choose the permission beside this folder.".into(),
                        );
                    }
                    Ok(w) => {
                        local.folders.push(w);
                        let mut groups = local.groups(&self.settings, session.kind);
                        groups.files = true;
                        local.options = Some(groups);
                        local.view = View::Composer;
                    }
                    Err(e) => local.problem = Some(e),
                }
            }
        }
        cx.notify();
    }

    pub(in crate::browser) fn review_navigation(
        &mut self,
        Caller { owner, stamp }: Caller,
        tab_id: TabId,
        url: String,
        mut response_tx: oneshot::Sender<Result<String, String>>,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let answer = self.ask_once(
            owner,
            format!(
                "Send this address to a site? Check for local information before continuing.\n{url}"
            ),
            window,
            cx,
        );
        cx.spawn_in(window,async move|this,cx| {
            let allow=tokio::select!{biased; _=response_tx.closed()=>false, answer=answer=>answer.unwrap_or(false)};
            let _=this.update_in(cx,|app,win,cx| {
                if allow && !response_tx.is_closed() && app.accepts_command(stamp,tab_id) {
                    let command=Box::new(McpCommand::Navigate{tab_id,url,response_tx});
                    app.dispatch_command(McpCommand::Agent{stamp,command},true,win,cx);
                } else {let _=response_tx.send(Err("Navigation declined.".into()));}
                app.drive_agents(win,cx);
            });
        }).detach();
    }
}

#[cfg(test)]
mod tests {
    use super::{ClipboardItem, ImageFormat, Import, clipboard_files};
    #[test]
    fn a_path_shaped_string_stays_text_and_image_bytes_stay_binary() {
        assert!(
            clipboard_files(&ClipboardItem::new_string(r"C:\Folder\report.pdf".into())).is_empty()
        );
        let sample = gpui_kit::Image::from_bytes(ImageFormat::Png, vec![10, 20, 30]);
        let files = clipboard_files(&ClipboardItem::new_image(&sample));
        assert!(
            matches!(files.as_slice(), [Import::Bytes(name, data)] if name.ends_with(".png") && data == &[10,20,30])
        );
    }
}
