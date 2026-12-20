use super::*;
use attachments::Import;

pub(super) fn bytes(n: usize) -> String {
    if n >= 1_048_576 {
        format!("{:.1} MB", n as f64 / 1_048_576.)
    } else if n >= 1024 {
        format!("{} KB", n.div_ceil(1024))
    } else {
        format!("{n} B")
    }
}

fn chip(
    file: &Snapshot,
    draft: bool,
    entry: usize,
    entity: Entity<BrowserApp>,
    cx: &App,
) -> AnyElement {
    let theme = cx.theme();
    let id = file.id;
    let thumbnail = file.thumbnail();
    let key = if draft { "draft" } else { "sent" };
    let type_name = file
        .name
        .rsplit('.')
        .next()
        .unwrap_or("")
        .to_ascii_uppercase();
    let name = truncate_str(&file.name, 29);
    let status = if file.data.is_none() {
        if file.retained {
            " · Saved"
        } else {
            " · Expired"
        }
    } else if file.retained {
        " · Snapshot"
    } else {
        " · Temporary"
    };
    let note = format!(
        "{} · {}{}",
        truncate_str(&type_name, 8),
        bytes(file.size),
        status
    );
    let saved = file.clone();
    let remove = entity.clone();
    let reuse = entity.clone();
    let file_copy = file.clone();
    div()
        .flex()
        .min_w_0()
        .max_w_full()
        .items_center()
        .gap_1()
        .px_1()
        .py_1()
        .rounded_md()
        .border_1()
        .border_color(theme.border)
        .bg(theme.background)
        .child(
            div()
                .id(SharedString::from(format!("{key}-{entry}-{id}")))
                .min_w_0()
                .flex()
                .gap_2()
                .items_center()
                .role(Role::Button)
                .aria_label(format!(
                    "{} {}",
                    if draft { "Preview" } else { "Attach" },
                    file.name
                ))
                .tab_index(0)
                .focus_visible(|d| d.bg(theme.muted))
                .cursor_pointer()
                .hover(|d| d.bg(theme.muted))
                .when_some(thumbnail.clone(), |d, img_data| {
                    d.child(
                        img(img_data)
                            .size(px(34.))
                            .object_fit(ObjectFit::Contain)
                            .rounded_sm(),
                    )
                })
                .when(thumbnail.is_none(), |d| {
                    d.child(
                        Icon::new(IconName::FileText)
                            .size(px(17.))
                            .text_color(theme.primary),
                    )
                })
                .child(
                    div()
                        .min_w_0()
                        .max_w(px(174.))
                        .flex()
                        .flex_col()
                        .child(div().text_xs().font_medium().truncate().child(name))
                        .child(
                            div()
                                .text_xs()
                                .text_color(theme.muted_foreground)
                                .truncate()
                                .child(note),
                        ),
                )
                .on_click(move |_, win, cx| {
                    entity.update(cx, |app, cx| {
                        if !draft {
                            app.import(vec![Import::Restore(saved.clone())], cx);
                            app.focus_agent_chat(win, cx);
                        } else if saved.data.is_none() {
                            app.import(vec![Import::Restore(saved.clone())], cx);
                        } else {
                            app.toggle_local_view(View::Preview(id), cx);
                        }
                    })
                }),
        )
        .when(draft, |d| {
            d.child(
                Button::new(SharedString::from(format!("remove-file-{id}")))
                    .xsmall()
                    .ghost()
                    .icon(IconName::X)
                    .tooltip(format!("Remove {}", file.name))
                    .on_click(move |_, _, cx| {
                        remove.update(cx, |app, cx| {
                            let local = &mut app.agents[app.active_tab_id].local;
                            local.files.draft.retain(|f| f.id != id);
                            if local.view == View::Preview(id) {
                                local.view = View::Composer;
                            }
                            local.problem = None;
                            app.schedule_chat_save(cx);
                            cx.notify();
                        })
                    }),
            )
        })
        .when(!draft, |d| {
            d.child(
                Button::new(SharedString::from(format!("reuse-file-{entry}-{id}")))
                    .xsmall()
                    .ghost()
                    .icon(IconName::Paperclip)
                    .tooltip("Attach this snapshot again")
                    .on_click({
                        let e = reuse;
                        move |_, win, cx| {
                            e.update(cx, |app, cx| {
                                app.import(vec![Import::Restore(file_copy.clone())], cx);
                                app.focus_agent_chat(win, cx);
                            })
                        }
                    }),
            )
        })
        .into_any_element()
}

impl BrowserApp {
    pub(in crate::browser) fn sent_files(
        &self,
        id: usize,
        entity: Entity<Self>,
        cx: &App,
    ) -> Option<AnyElement> {
        let files = self.agent().local.files.messages.get(&id)?;
        Some(
            div()
                .flex()
                .flex_wrap()
                .justify_end()
                .gap_1()
                .children(
                    files
                        .iter()
                        .map(|file| chip(file, false, id, entity.clone(), cx)),
                )
                .into_any_element(),
        )
    }

    pub(in crate::browser) fn composer_files(&self, cx: &mut Context<Self>) -> AnyElement {
        let local = &self.agent().local;
        let theme = cx.theme().clone();
        let entity = cx.entity();
        let folders = local.folders.len();
        let shared = local.live.is_some();
        let content=div().flex().flex_col().min_w_0().gap_1()
            .when(local.view==View::Composer,|d|d.when_some(self.preview_owner(),|row,owner|{
                row.child(div().flex().flex_wrap().items_center().gap_1()
                    .child(Button::new("return-to-owner").xsmall().ghost().icon(IconName::ArrowLeft)
                        .label("Original chat").tooltip("Continue editing in the chat that created this file")
                        .on_click(cx.listener(move|app,_,win,cx| {
                            app.switch_tab(owner,win,cx);
                            app.focus_agent_chat(win,cx);
                        })))
                    .child(Button::new("share-to-owner").xsmall().ghost().icon(IconName::Shield)
                        .label(format!("Share preview with {}",self.agents[owner].kind.short_label()))
                        .disabled(self.agents[owner].busy())
                        .tooltip("Allow the original chat to read this rendered page and take screenshots until reload")
                        .on_click(cx.listener(move|app,_,win,cx|app.share_preview_with_owner(owner,win,cx)))))
            }))
            .when(local.view!=View::Composer,|d|d.child(self.local_view(cx)))
            .when(local.pending_text.is_some(),|d|d.child(div().flex().flex_wrap().items_center().gap_1()
                .child(div().text_xs().child("Large paste"))
                .child(Button::new("paste-as-file").xsmall().primary().label("Attach text").on_click(cx.listener(|app,_,_,cx|{
                    if let Some(text)=app.agents[app.active_tab_id].local.pending_text.take(){
                        app.import(vec![Import::Bytes("Pasted text.txt".into(),text.into_bytes())],cx);
                    }
                })))
                .child(Button::new("paste-plain").xsmall().label("Insert").on_click(cx.listener(|app,_,window,cx|{
                    if let Some(text)=app.agents[app.active_tab_id].local.pending_text.take(){
                        app.agent().composer.update(cx,|s,cx|s.insert(text,window,cx));
                        app.focus_agent_chat(window,cx);
                    }
                })))
                .child(Button::new("discard-paste").xsmall().ghost().icon(IconName::X).tooltip("Discard paste")
                    .on_click(cx.listener(|app,_,_,cx|{app.agents[app.active_tab_id].local.pending_text=None;cx.notify();})))))
            .when_some(local.failed_import.clone(),|d,message|d.child(div().flex().w_full().min_w_0().items_start().gap_1().rounded_md().p_1().bg(theme.warning.opacity(0.12))
                .child(div().min_w_0().flex_1().text_xs().child(message))
                .child(Button::new("dismiss-import").ghost().xsmall().label("Dismiss")
                    .on_click(cx.listener(|app,_,_,cx|{
                        let local=&mut app.agents[app.active_tab_id].local;
                        local.failed_import=None;
                        local.problem=None;
                        cx.notify();
                    })))))
            .when_some(local.problem.clone(),|d,message|d.child(div().flex().w_full().min_w_0().items_start().gap_1().rounded_md().p_1().bg(theme.warning.opacity(0.1))
                .child(div().min_w_0().flex_1().text_xs().child(message))
                .child(Button::new("dismiss-file-error").ghost().xsmall().icon(IconName::X).tooltip("Dismiss")
                    .on_click(cx.listener(|app,_,_,cx|{app.agents[app.active_tab_id].local.problem=None;cx.notify();})))))
            .when(local.view==View::Composer && (folders>0 || shared),|d|d.child(div().flex().flex_wrap().gap_1()
                .when(folders>0,|r| {
                    let g=&local.folders[0];
                    let label=if folders>1{format!("{folders} workspaces")}else{format!("{} · {}",truncate_str(g.label(),21),g.permission().label())};
                    r.child(Button::new("folder-state").xsmall().ghost().icon(IconName::FolderOpen).label(label)
                        .tooltip("Manage or revoke workspace access")
                        .on_click(cx.listener(|app,_,_,cx|app.toggle_local_view(View::Workspace,cx))))
                })
                .when_some(local.live.as_ref(),|r,share|r.child(Button::new("document-state").xsmall().ghost().icon(IconName::Shield)
                    .label(share.label()).tooltip("Review shared document access").on_click(cx.listener(|app,_,_,cx|app.toggle_local_view(View::Tools,cx)))))))
            .when(!local.files.draft.is_empty() || !local.processing.is_empty(),|d|d.child(div().id("files-scroll")
                .max_h(px(112.)).overflow_y_scroll().flex().flex_wrap().gap_1().min_w_0()
                .children(local.files.draft.iter().map(|file|chip(file,true,0,entity.clone(),cx)))
                .children(local.processing.iter().map(|(_,name)|div().text_xs().text_color(theme.muted_foreground).child(format!("Reading {}…",truncate_str(name,32)))))));
        content.into_any_element()
    }

    fn local_view(&self, cx: &mut Context<Self>) -> AnyElement {
        let local = &self.agent().local;
        let theme = cx.theme().clone();
        let (heading,body)=match local.view{
            View::Tools=>("Tools",self.tools_controls(cx)),
            View::Workspace=>("Workspace access",self.workspace_controls(cx)),
            View::Documents=>("Attach a snapshot",self.open_files(cx)),
            View::Tabs=>("Attach open tabs",div().flex().flex_col().gap_1().children(self.tabs.iter()
                .filter(|t|t.id!=self.active_tab_id && t.can_attach()).enumerate()
                .map(|(i,tab)|{
                    let id=tab.id;
                    let icon=if self.agent().attached.contains(&id){IconName::CircleCheck}else{IconName::Circle};
                    Button::new(("attach-tab",i)).small().ghost().label(format!("@{}  {}",id.0,truncate_str(&tab.title,24))).icon(icon)
                        .on_click(cx.listener(move|app,_,win,cx|{
                            app.toggle_attached_tab(id,cx);
                            app.toggle_local_view(View::Composer,cx);
                            app.focus_agent_chat(win,cx);
                        }))
                })).into_any_element()),
            View::ConfirmRemoval=>("Remove saved copies?",div().flex().flex_col().gap_2().text_xs()
                .child("Reopening this chat will require the original files. Your originals and generated files stay on disk.")
                .child(div().flex().flex_wrap().gap_1()
                    .child(Button::new("keep-copies").xsmall().label("Keep copies").on_click(cx.listener(|app,_,_,cx|app.toggle_local_view(View::Tools,cx))))
                    .child(Button::new("remove-copies").xsmall().label("Remove chat copies").on_click(cx.listener(|app,_,_,cx|{
                        let files=&mut app.agents[app.active_tab_id].local.files;
                        files.temporary=true;
                        for file in files.draft.iter_mut().chain(files.messages.values_mut().flatten()){file.retained=false;}
                        app.schedule_chat_save(cx);
                        app.toggle_local_view(View::Tools,cx);
                    })))).into_any_element()),
            View::Downloads=>("Attach a download",div().flex().flex_col().gap_1().children(self.downloads.iter()
                .filter(|item|item.state==DownloadState::Completed && !item.path.is_empty()).take(10).enumerate()
                .map(|(i,item)|{
                    let path=PathBuf::from(&item.path);
                    Button::new(("attach-download",i)).small().ghost().label(truncate_str(&item.filename,34)).icon(IconName::Download)
                        .on_click(cx.listener(move |app,_,win,cx|{
                            app.import(vec![Import::Path(path.clone())],cx);
                            app.toggle_local_view(View::Composer,cx);
                            app.focus_agent_chat(win,cx);
                        }))
                })).into_any_element()),
            View::Preview(id)=>{
                let Some(file)=local.files.draft.iter().find(|f|f.id==id) else{return div().into_any_element()};
                let image=file.thumbnail();
                let text=file.data.as_ref().and_then(|d|d.document.sections.first()).map(|s|truncate_str(&s.text,4000));
                ("Attachment preview",div().flex().flex_col().gap_1().text_xs()
                    .child(file.name.clone())
                    .child(div().text_color(theme.muted_foreground).child(format!("Snapshot · {} · {}",bytes(file.size),file.digest.chars().take(10).collect::<String>())))
                    .when(image.is_none(),|d|d.child(text.unwrap_or_default()))
                    .when_some(image,|d,image|d.child(img(image).w_full().h(px(208.)).object_fit(ObjectFit::Contain))).into_any_element())
            }
            View::Composer=>return div().into_any_element()
        };
        div()
            .flex()
            .flex_col()
            .gap_1()
            .pb_2()
            .border_b_1()
            .border_color(theme.border)
            .child(
                div()
                    .flex()
                    .items_center()
                    .justify_between()
                    .child(div().font_medium().text_sm().child(heading))
                    .child(
                        Button::new("close-local-view")
                            .xsmall()
                            .ghost()
                            .icon(IconName::X)
                            .tooltip("Close")
                            .on_click(cx.listener(|app, _, _, cx| {
                                app.toggle_local_view(View::Composer, cx)
                            })),
                    ),
            )
            .child(
                div()
                    .id("tools-panel-scroll")
                    .max_h(px(254.))
                    .overflow_y_scroll()
                    .child(body),
            )
            .into_any_element()
    }

    fn workspace_controls(&self, cx: &mut Context<Self>) -> AnyElement {
        let local = &self.agent().local;
        let theme = cx.theme().clone();
        let mut rows =
            div()
                .flex()
                .flex_col()
                .gap_2()
                .text_xs()
                .child(if local.pending_folder.is_some() {
                    format!(
                        "Choose access for {} in this chat",
                        self.agent().kind.short_label()
                    )
                } else if local.folders.is_empty() {
                    "No folders shared".into()
                } else {
                    format!(
                        "Shared with {} for this chat",
                        self.agent().kind.short_label()
                    )
                });
        for (i, (path, id, permission)) in local
            .pending_folder
            .iter()
            .map(|p| (p.clone(), None, None))
            .chain(local.folders.iter().map(|g| {
                (
                    g.root().to_owned(),
                    Some(g.id().to_owned()),
                    Some(g.permission()),
                )
            }))
            .enumerate()
        {
            let revoke = id.clone();
            rows = rows.child(
                div()
                    .p_2()
                    .rounded_md()
                    .bg(theme.muted)
                    .flex()
                    .flex_col()
                    .gap_1()
                    .child(path.display().to_string())
                    .children(
                        [Access::ReadOnly, Access::Ask, Access::Allow]
                            .into_iter()
                            .enumerate()
                            .map(|(n, level)| {
                                let id = id.clone();
                                Button::new(("access-option", i * 4 + n))
                                    .xsmall()
                                    .ghost()
                                    .label(level.label())
                                    .icon(if permission == Some(level) {
                                        IconName::CircleCheck
                                    } else {
                                        IconName::Circle
                                    })
                                    .on_click(cx.listener(move |app, _, win, cx| {
                                        app.set_folder(id.clone(), Some(level), win, cx)
                                    }))
                            }),
                    )
                    .when_some(revoke, |row, id| {
                        row.child(
                            Button::new(("revoke-folder", i))
                                .xsmall()
                                .label("Revoke access")
                                .on_click(cx.listener(move |app, _, win, cx| {
                                    app.set_folder(Some(id.clone()), None, win, cx)
                                })),
                        )
                    }),
            );
        }
        rows.child(
            Button::new("more-folders")
                .xsmall()
                .ghost()
                .icon(IconName::Plus)
                .label("Add folder")
                .on_click(
                    cx.listener(|app, _, win, cx| {
                        app.local_action(LocalAction::Workspace, win, cx)
                    }),
                ),
        )
        .child(div().text_color(theme.muted_foreground).child(
            "Changes to active grants stop the current turn. Deletion always requires review.",
        ))
        .into_any_element()
    }

    fn tools_controls(&self, cx: &mut Context<Self>) -> AnyElement {
        let s = self.agent();
        let theme = cx.theme().clone();
        let g = s.local.groups(&self.settings, s.kind);
        let private = self.active_tab().is_none_or(|t| t.is_inprivate);
        let mut rows = div().flex().flex_col().text_xs().gap_1();
        if !private {
            rows = rows
                .child(
                    Button::new("manage-folders")
                        .small()
                        .outline()
                        .icon(IconName::FolderOpen)
                        .label(if s.local.folders.is_empty() {
                            "Add workspace folder"
                        } else {
                            "Workspace access"
                        })
                        .on_click(cx.listener(|app, _, win, cx| {
                            if app.agent().local.folders.is_empty() {
                                app.local_action(LocalAction::Workspace, win, cx);
                            } else {
                                app.toggle_local_view(View::Workspace, cx);
                            }
                        })),
                )
                .child(self.sharing_controls(cx));
        }
        if s.kind == AgentKind::DirectApi {
            let defaults = self
                .direct_api_from_inputs(self.active_tab_id, cx)
                .capabilities();
            for (i, (name, val, auto)) in [
                ("Vision", g.vision, defaults.vision),
                ("Model tools", g.model_tools, defaults.tools),
            ]
            .into_iter()
            .enumerate()
            {
                let status = match val {
                    Some(true) => "On",
                    Some(false) => "Off",
                    None if auto => "Auto · On",
                    None => "Auto · Off",
                };
                rows = rows.child(
                    div()
                        .flex()
                        .items_center()
                        .justify_between()
                        .child(name)
                        .child(
                            Button::new(("model-caps", i))
                                .xsmall()
                                .label(status)
                                .disabled(s.busy())
                                .on_click(cx.listener(move |app, _, _, cx| {
                                    let mut next = g;
                                    let v = match val {
                                        None => Some(!auto),
                                        Some(v) if v != auto => Some(auto),
                                        _ => None,
                                    };
                                    if i == 0 {
                                        next.vision = v;
                                    } else {
                                        next.model_tools = v;
                                    }
                                    app.agents[app.active_tab_id].local.options = Some(next);
                                    cx.notify();
                                })),
                        ),
                );
            }
        }
        let groups = [
            ("Browser", g.browser),
            ("Website WebMCP", g.websites),
            ("Workspace files", g.files),
            ("Attachment sections", g.documents),
            ("Generated files", g.artifacts),
            ("Clipboard · ask each time", g.clipboard),
        ];
        rows = rows.child(
            div()
                .pt_1()
                .font_medium()
                .child(format!("This chat · {}", s.kind.short_label())),
        );
        for (i, (label, on)) in groups.into_iter().enumerate() {
            if private && i != 3 {
                continue;
            }
            rows = rows.child(
                div()
                    .flex()
                    .items_center()
                    .justify_between()
                    .gap_1()
                    .child(label)
                    .child(
                        Button::new(("group", i))
                            .xsmall()
                            .ghost()
                            .disabled(s.busy())
                            .label(if on { "On" } else { "Off" })
                            .icon(if on {
                                IconName::CircleCheck
                            } else {
                                IconName::Circle
                            })
                            .on_click(cx.listener(move |app, _, _, cx| {
                                let mut next = g;
                                let value = match i {
                                    0 => &mut next.browser,
                                    1 => &mut next.websites,
                                    2 => &mut next.files,
                                    3 => &mut next.documents,
                                    4 => &mut next.artifacts,
                                    _ => &mut next.clipboard,
                                };
                                *value = !on;
                                app.agents[app.active_tab_id].local.options = Some(next);
                                cx.notify();
                            })),
                    ),
            );
        }
        if !private {
            rows=rows.child(div().flex().items_center().justify_between().child("Keep attachment copies")
                .child(Button::new("retain-files").xsmall().ghost().label(if s.local.files.temporary{"Off"}else{"On"})
                    .disabled(s.busy()||!s.local.processing.is_empty())
                    .tooltip("Off removes this chat’s saved copies. Files you created are kept.")
                    .on_click(cx.listener(|app,_,_,cx|{
                        let files=&mut app.agents[app.active_tab_id].local.files;
                        if !files.temporary && files.ids().next().is_some() {
                            app.toggle_local_view(View::ConfirmRemoval,cx);
                            return;
                        }
                        files.temporary= !files.temporary;
                        app.schedule_chat_save(cx);
                        cx.notify();
                    }))))
                .child(div().text_color(theme.muted_foreground).child("Defaults save tool choices only. An external agent can have its own access."))
                .child(div().flex().flex_wrap().gap_1().child(Button::new("agent-default").xsmall().label("Save for agent")
                    .on_click(cx.listener(move|app,_,_,cx|{
                        app.settings.agent_tools.insert(app.agent().kind,g);
                        app.save_settings();
                        app.set_status_toast("Tool choices saved for this agent",false,cx);
                    }))).child(Button::new("profile-default").xsmall().label("Save for profile")
                    .on_click(cx.listener(move|app,_,_,cx|{
                        app.settings.default_tools=ToolGroups{vision:None,model_tools:None,..g};
                        app.save_settings();
                        app.set_status_toast("Profile tool defaults saved",false,cx);
                    }))).child(Button::new("reset-tools").xsmall().ghost().label("Use profile").disabled(s.busy())
                    .on_click(cx.listener(|app,_,_,cx|{
                        let kind=app.agent().kind;
                        app.settings.agent_tools.remove(&kind);
                        app.agents[app.active_tab_id].local.options=None;
                        app.save_settings();
                        cx.notify();
                    }))));
        }
        rows.child(
            Button::new("tools-permissions")
                .small()
                .outline()
                .icon(IconName::Shield)
                .label(format!(
                    "Agent permissions · {}",
                    self.permission_policy(Some(self.active_tab_id))
                        .mode
                        .label()
                ))
                .on_click(cx.listener(|app, _, win, cx| app.open_permission_manager(win, cx))),
        )
        .into_any_element()
    }
}
