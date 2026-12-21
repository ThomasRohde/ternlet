use super::*;
use mcp_hub::{AgentTools, EffectiveToolSpec, RichReply, TurnStamp};
use workspace_files::{Output, Prepared};

pub(super) type Response = oneshot::Sender<Result<RichReply, String>>;
const PREFIX: &str = "ternlet_local_";
const CHANGE_DECLINED: &str = "Change declined. The file was not modified.";

fn read_only_change(name: &str, args: &Value, grants: &[Workspace]) -> bool {
    name == "files_change"
        && grants
            .iter()
            .any(|ws| args["workspace"] == ws.id() && ws.permission() == Access::ReadOnly)
}

/// Preparation is private. A failed edit can disclose that a file or passage
/// exists, even when no diff can be built. Review that answer as a read.
/// A successful proposal uses just one decision covering its diff and result.
fn file_review(
    name: &str,
    args: &Value,
    grants: &[Workspace],
    prepared: &Result<Prepared, String>,
) -> Option<(Area, Effect, String)> {
    match prepared {
        Ok(Prepared::Change(change)) => {
            let area = if change.is_generated() {
                Area::Artifact
            } else {
                Area::Workspace
            };
            let effect = if change.requires_confirmation {
                Effect::Mandatory("File or folder rules require confirmation")
            } else {
                Effect::Edit
            };
            Some((area, effect, format!("{}\n\n{}", change.title, change.diff)))
        }
        Err(message) if name == "files_change" && args["preview"] != true => {
            let id = args["workspace"].as_str().unwrap_or("artifacts");
            let area = if id == "artifacts" {
                Area::Artifact
            } else {
                Area::Workspace
            };
            let folder = grants.iter().find(|ws| ws.id() == id).map_or_else(
                || "Unavailable workspace".to_owned(),
                |ws| ws.root().display().to_string(),
            );
            Some((
                area,
                Effect::Read,
                format!(
                    "Share a failed file check with the provider?\nFolder  {folder}\nPath  {}\nNo change was made.\nMessage to send\n{}\nRequested arguments\n{args:#}",
                    args["path"],
                    json!(message)
                ),
            ))
        }
        // A preview (including a failed preview) already had its read check.
        _ => None,
    }
}

fn combined_effect(effect: Effect, read: Decision) -> Effect {
    if read.blocked() {
        Effect::Read
    } else if effect == Effect::Edit && !read.automatic() {
        // Custom can enable edits independently of shared reads. A successful
        // edit can still reveal a match, byte count and resulting digest.
        Effect::Mandatory("Review the change and the file information it returns")
    } else {
        effect
    }
}

pub(in crate::browser) fn clipboard_snapshot(cx: &mut Context<BrowserApp>) -> Option<String> {
    cx.read_from_clipboard()
        .and_then(|item| clipboard_text(item.entries()))
}

fn clipboard_text(entries: &[ClipboardEntry]) -> Option<String> {
    // Explorer and image applications can supply a sensitive text fallback.
    match entries {
        [ClipboardEntry::String(text)] if text.text.len() <= 32_000 => Some(text.text.clone()),
        _ => None,
    }
}

fn inventory(turn: &Turn, sensitive: bool) -> AgentTools {
    let groups = turn.groups;
    let mut local = vec![];
    if groups.artifacts || !turn.workspace_ids.is_empty() {
        for t in workspace_files::tools() {
            if !groups.artifacts && t.name.starts_with("artifacts_") {
                continue;
            }
            local.push(EffectiveToolSpec {
                name: format!("{PREFIX}{}", t.name),
                description: t.description.into(),
                parameters: t.parameters,
            });
        }
    }
    if groups.documents && !turn.snapshots.is_empty() {
        let references = turn
            .snapshots
            .iter()
            .map(Snapshot::reference)
            .collect::<Vec<_>>();
        let required = if references.len() == 1 {
            vec![]
        } else {
            vec!["id"]
        };
        local.push(EffectiveToolSpec{
            name:format!("{PREFIX}attachment"),
            description:"Read an attached snapshot. ID is optional for a single file. Omit section to list sections or supply a 1-based section. Offset in characters or list entries.".into(),
            parameters:json!({"type":"object","properties":{
                "id":{"type":"string","enum":references},"section":{"type":"integer","minimum":1},"offset":{"type":"integer","minimum":0}
            },"required":required,"additionalProperties":false}),
        });
    }
    if groups.clipboard {
        local.push(EffectiveToolSpec {
            name: format!("{PREFIX}clipboard"),
            description: "Request one-time access to the user's clipboard text. Requires approval."
                .into(),
            parameters: json!({"type":"object","properties":{},"additionalProperties":false}),
        });
    }
    if let Some(share) = &turn.share {
        local.extend(share.tools());
    }
    AgentTools {
        sensitive,
        browser: groups.browser,
        websites: groups.websites,
        local,
    }
}

impl BrowserApp {
    pub(in crate::browser) fn local_tools(&self, owner: TabId) -> AgentTools {
        let local = &self.agents[owner].local;
        let mut tools = local
            .turn
            .as_ref()
            .map(|turn| inventory(turn, local.sensitive))
            .unwrap_or_default();
        if tools.browser
            && local.turn.is_some()
            && self.tabs.iter().any(|t| t.id == owner && t.agent_visible())
        {
            tools.local.push(Self::extension_author_tool());
        }
        tools
    }

    pub(super) fn local_current(&self, owner: TabId, stamp: TurnStamp) -> bool {
        self.command_scope(stamp, TabId(0), true)
            && self.agents.owner(stamp) == Some(owner)
            && self.agents[owner]
                .local
                .turn
                .as_ref()
                .is_some_and(|t| t.valid.load(AtomicOrdering::Acquire))
    }

    pub(super) fn ask_once(
        &mut self,
        owner: TabId,
        area: Area,
        effect: Effect,
        title: String,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> oneshot::Receiver<bool> {
        let request = crate::permissions::Request::new(Some(self.caller(owner)), area, effect);
        let decision = self.permission_policy(Some(owner)).decide(request);
        let id = Uuid::new_v4();
        self.record_operation(Some(owner), area, decision, Some(id), None);
        let (reply, rx) = oneshot::channel();
        if decision.automatic() || decision.blocked() {
            let _ = reply.send(decision.automatic());
            return rx;
        }
        self.agents[owner].permissions.push(sessions::Permission {
            id,
            title,
            reply: sessions::Reply::Local(reply),
            answer: None,
            area,
            decision,
        });
        self.request_attention(owner);
        self.drive_agents(window, cx);
        cx.notify();
        rx
    }

    pub(in crate::browser) fn run_local(
        &mut self,
        caller: Caller,
        name: String,
        args: Value,
        mut tx: Response,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let Caller { owner, stamp } = caller;
        if tx.is_closed()
            || !self.local_current(owner, stamp)
            || !self.local_tools(owner).local.iter().any(|t| t.name == name)
        {
            self.record_decision(
                Some(owner),
                Area::Workspace,
                Decision::Unavailable("Local tool unavailable"),
            );
            let _ = tx.send(Err(
                "Local tool unavailable. Check this conversation's grants.".into(),
            ));
            return;
        }
        let extension = name == "ternlet_local_extension";
        // Restrict outgoing site arguments before returning any local result,
        // even if this turn started with only the default managed workspace.
        let reads_user_source = matches!(args["action"].as_str(), Some("inspect" | "test"));
        if (!extension || reads_user_source) && !self.agents[owner].local.sensitive {
            self.agents[owner].local.sensitive = true;
            if let Some(channel) = &self.agents[owner].channel {
                channel.configure_tools(self.local_tools(owner));
            }
        }
        if extension {
            self.author_extension(owner, stamp, args, tx, window, cx);
            return;
        }
        let bare = name.strip_prefix(PREFIX).unwrap_or("");
        let read = match bare {
            "attachment" | "document" | "document_read" | "document_snapshot" => {
                Some(Area::Document)
            }
            "clipboard" => None,
            "files_change" if args["preview"] != true => None,
            "artifacts_open" | "artifacts_list" => Some(Area::Artifact),
            s if s.starts_with("document_tool_") => None,
            s if s.starts_with("document") => Some(Area::Document),
            _ => Some(Area::Workspace),
        };
        if let Some(area) = read {
            let local = &self.agents[owner].local;
            let turn = local.turn.as_ref().unwrap();
            let resource = if bare == "attachment" {
                attachments::resolve(&turn.snapshots, args["id"].as_str().unwrap_or_default())
                    .map(|s| s.name.clone())
                    .unwrap_or_default()
            } else if area == Area::Document {
                turn.share
                    .as_ref()
                    .map(|s| s.name.clone())
                    .unwrap_or_default()
            } else if let Some(ws) = local.folders.iter().find(|f| args["workspace"] == f.id()) {
                ws.root().display().to_string()
            } else if bare == "files_list"
                && args.get("workspace").is_none()
                && args.get("path").is_none()
            {
                "Shared workspaces".into()
            } else {
                "Generated files".into()
            };
            let details = format!(
                "{bare} · {resource}\n{}",
                serde_json::to_string_pretty(&args).unwrap_or_default()
            );
            let consent = self.ask_once(owner, area, Effect::Read, details, window, cx);
            cx.spawn_in(window,async move |this,cx|{
                let allowed=tokio::select!{biased; _=tx.closed()=>false, answer=consent=>answer.unwrap_or(false)};
                let _=this.update_in(cx,|app,win,cx|{
                    if allowed && !tx.is_closed() && app.local_current(owner,stamp)
                        && app.local_tools(owner).local.iter().any(|t| t.name==name) {
                        app.perform_local(caller,name,args,tx,win,cx);
                    } else {let _=tx.send(Err("Local read declined or expired.".into()));}
                    app.drive_agents(win,cx);
                });
            }).detach();
            return;
        }
        self.perform_local(caller, name, args, tx, window, cx);
    }

    fn perform_local(
        &mut self,
        caller: Caller,
        name: String,
        args: Value,
        mut tx: Response,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let Caller { owner, stamp } = caller;
        let name = name.strip_prefix(PREFIX).unwrap_or("").to_string();
        let local = &mut self.agents[owner].local;
        let turn = local.turn.as_ref().unwrap();
        if name == "attachment" {
            let id = args["id"].as_str().unwrap_or_default();
            let result = attachments::resolve(&turn.snapshots, id).and_then(|f| f.section(&args));
            let _ = tx.send(result);
            return;
        }
        if name == "clipboard" {
            let (reply, consent) = oneshot::channel();
            let id = Uuid::new_v4();
            let request = crate::permissions::Request::new(
                Some(self.caller(owner)),
                Area::Clipboard,
                Effect::Mandatory("Each clipboard read requires consent"),
            );
            let decision = self.permission_policy(Some(owner)).decide(request);
            self.record_operation(Some(owner), Area::Clipboard, decision, Some(id), None);
            if decision.blocked() {
                let _ = tx.send(Err(decision.reason().into()));
                return;
            }
            self.agents[owner].permissions.push(sessions::Permission {
                id,
                title: "Read clipboard text once?".into(),
                reply: sessions::Reply::Clipboard {
                    reply,
                    captured: None,
                },
                answer: None,
                area: Area::Clipboard,
                decision,
            });
            self.request_attention(owner);
            self.drive_agents(window, cx);
            cx.notify();
            cx.spawn_in(window, async move |this, cx| {
                let result = tokio::select! {
                    biased;
                    _ = tx.closed() => None,
                    answer = consent => answer.ok(),
                };
                let _ = this.update_in(cx, |app, win, cx| {
                    if !tx.is_closed()
                        && app.local_current(owner, stamp)
                        && app
                            .local_tools(owner)
                            .local
                            .iter()
                            .any(|t| t.name == "ternlet_local_clipboard")
                        && let Some(result) = result
                    {
                        let _ = tx.send(result.map(|text| (text, None)));
                    }
                    app.drive_agents(win, cx);
                });
            })
            .detach();
            return;
        }
        if name.starts_with("document") {
            self.local_document_call(caller, &name, args, tx, window, cx);
            return;
        }
        let token = turn.valid.clone();
        let mut grants: Vec<_> = local
            .folders
            .iter()
            .filter(|w| turn.workspace_ids.iter().any(|id| id == w.id()))
            .cloned()
            .collect();
        if read_only_change(&name, &args, &grants) {
            self.record_decision(
                Some(owner),
                Area::Workspace,
                Decision::Deny("Workspace is read only"),
            );
            let _ = tx.send(Err(
                "Workspace is read only. Ask the user to allow changes or use a generated file."
                    .into(),
            ));
            return;
        }
        if turn.groups.artifacts {
            if local.managed.is_none() {
                let path = self
                    .chats_path
                    .with_file_name("artifacts")
                    .join(local.output_key.to_string());
                match Workspace::managed(&path) {
                    Ok(workspace) => local.managed = Some(workspace),
                    Err(message) => {
                        let _ = tx.send(Err(message));
                        return;
                    }
                }
            }
            grants.extend(local.managed.iter().cloned());
        }
        let runtime = self.runtime.clone();
        cx.spawn_in(window, async move |this, cx| {
            let checked = runtime
                .spawn_blocking(move || {
                    let prepared = workspace_files::prepare(&grants, &name, &args);
                    let review = file_review(&name, &args, &grants, &prepared);
                    (prepared, review)
                })
                .await;
            let (prepared, review) =
                checked.unwrap_or_else(|_| (Err("File processing stopped.".into()), None));
            if let Some((area, effect, title)) = review {
                if tx.is_closed() || !token.load(AtomicOrdering::Acquire) {
                    return;
                }
                let consent = this.update_in(cx, |app, window, cx| {
                    app.local_current(owner, stamp).then(|| {
                        let request = crate::permissions::Request::new(
                            Some(app.caller(owner)),
                            area,
                            Effect::Read,
                        );
                        let read = app.permission_policy(Some(owner)).decide(request);
                        app.ask_once(
                            owner,
                            area,
                            combined_effect(effect, read),
                            title,
                            window,
                            cx,
                        )
                    })
                });
                let Ok(Some(consent)) = consent else { return };
                let allowed = tokio::select! {
                    biased;
                    _ = tx.closed() => false,
                    answer = consent => answer.unwrap_or(false),
                };
                if !allowed {
                    // A denial must not distinguish a failed check from a
                    // valid proposal that the user chose not to apply.
                    let _ = tx.send(Err(CHANGE_DECLINED.into()));
                    let _ = this.update_in(cx, |app, window, cx| app.drive_agents(window, cx));
                    return;
                }
            }
            let response = match prepared {
                Ok(Prepared::Done(out)) => Ok(out),
                Ok(Prepared::Change(change)) => {
                    if !this
                        .update(cx, |app, _| app.local_current(owner, stamp))
                        .unwrap_or(false)
                    {
                        return;
                    }
                    let work = runtime
                        .spawn_blocking(move || {
                            let result = change
                                .commit(|| token.load(AtomicOrdering::Acquire) && !tx.is_closed());
                            (tx, result)
                        })
                        .await;
                    let Ok((sender, result)) = work else { return };
                    tx = sender;
                    result
                }
                Err(message) => Err(message),
            };
            let _ = this.update(cx, |app, cx| {
                if !app.local_current(owner, stamp) || tx.is_closed() {
                    return;
                }
                let result = response.map(
                    |Output {
                         text,
                         image,
                         artifact,
                         ..
                     }| {
                        if let Some(artifact) = artifact {
                            app.record_artifact(owner, artifact, cx);
                        }
                        (text, image)
                    },
                );
                let _ = tx.send(result);
            });
        })
        .detach();
    }
}

#[cfg(test)]
mod tests {
    use super::{
        Access, Area, ClipboardItem, Decision, Effect, ImageFormat, ToolGroups, Turn, Workspace,
        clipboard_text, combined_effect, file_review, inventory, read_only_change,
    };
    use crate::permissions::{Mode, Policy, Profile, Request};
    use serde_json::json;
    use std::sync::{
        Arc,
        atomic::{AtomicBool, Ordering},
    };

    #[test]
    fn clipboard_consent_does_not_send_a_file_or_image_fallback() {
        let text = ClipboardItem::new_string("marker".into());
        assert_eq!(clipboard_text(text.entries()).as_deref(), Some("marker"));
        let image = gpui_kit::Image::from_bytes(ImageFormat::Png, vec![10, 20, 30]);
        let mut mixed = text.entries().to_vec();
        mixed.extend_from_slice(ClipboardItem::new_image(&image).entries());
        assert!(clipboard_text(&mixed).is_none());
        assert!(clipboard_text(ClipboardItem::new_string("x".repeat(32_001)).entries()).is_none());
    }

    #[test]
    fn failed_file_checks_are_reads_and_successful_edits_need_only_one_review() {
        let dir = tempfile::tempdir().unwrap();
        let path = dir.path().join("notes.txt");
        std::fs::write(&path, "first line\nmarker\nlast line").unwrap();
        let grants = [Workspace::grant(dir.path(), Access::Allow).unwrap()];
        let edit = |before: &str, after: &str| {
            json!({
                "workspace": grants[0].id(), "action":"edit", "path":"notes.txt",
                "before":before, "after":after
            })
        };
        let name = "files_change";
        let try_edit = |args: &serde_json::Value| {
            let result = workspace_files::prepare(&grants, name, args);
            let review = file_review(name, args, &grants, &result);
            (result, review)
        };
        let mut profile = Profile::default();
        profile.custom.local_reads = false;
        profile.custom.workspace_edits = true;
        let denied = Default::default();
        for mode in [Mode::Ask, Mode::Custom] {
            let policy = Policy {
                mode,
                profile: &profile,
                leases: &[],
                denied: &denied,
            };
            let decide = |effect| policy.decide(Request::new(None, Area::Workspace, effect));
            let read = decide(Effect::Read);
            for passage in ["marker", "missing", "line"] {
                let (result, review) = try_edit(&edit(passage, passage));
                let (area, effect, title) = review.unwrap();
                assert_eq!((area, effect), (Area::Workspace, Effect::Read));
                assert!(title.contains(result.err().unwrap().as_str()));
                assert!(!decide(combined_effect(effect, read)).automatic());
            }
            let (result, review) = try_edit(&edit("marker", "new text"));
            assert!(result.is_ok());
            let (_, effect, title) = review.unwrap();
            assert_eq!(effect, Effect::Edit);
            assert!(title.contains("notes.txt") && title.contains("new text"));
            assert!(!decide(combined_effect(effect, read)).automatic());
            assert_eq!(
                combined_effect(effect, Decision::Allow("Read")),
                Effect::Edit
            );
        }
        let mut preview = edit("missing", "new text");
        preview["preview"] = json!(true);
        let (result, review) = try_edit(&preview);
        assert!(result.is_err() && review.is_none());
        let mut overwrite = edit("marker", "new text");
        overwrite["action"] = json!("write");
        overwrite["content"] = json!("replacement");
        let (_, effect, _) = try_edit(&overwrite).1.unwrap();
        assert!(matches!(
            combined_effect(effect, Decision::Allow("Read")),
            Effect::Mandatory(_)
        ));
        grants[0].set_permission(Access::ReadOnly);
        assert!(read_only_change(name, &overwrite, &grants));
        assert!(read_only_change(name, &preview, &grants));
        assert_eq!(
            std::fs::read_to_string(path).unwrap(),
            "first line\nmarker\nlast line"
        );
    }

    #[test]
    fn groups_expose_only_available_capabilities_and_retire_with_the_turn() {
        let valid = Arc::new(AtomicBool::new(true));
        let mut turn = Turn {
            groups: ToolGroups::default(),
            valid: valid.clone(),
            lifetime: tokio::sync::watch::channel(()).0,
            workspace_ids: vec![],
            snapshots: vec![],
            share: None,
        };
        let names = |turn: &Turn| {
            inventory(turn, false)
                .local
                .into_iter()
                .map(|spec| spec.name)
                .collect::<Vec<_>>()
        };
        let tools = names(&turn);
        assert_eq!(tools.len(), 6);
        assert!(tools.iter().all(|n| n.starts_with("ternlet_local_")));
        assert!(tools.iter().any(|n| n.ends_with("files_change")));
        assert!(
            !tools
                .iter()
                .any(|n| n.contains("clipboard") || n.contains("document"))
        );
        turn.groups.artifacts = false;
        assert!(names(&turn).is_empty());
        turn.workspace_ids.push("folder-opaque".into());
        assert_eq!(names(&turn).len(), 4);
        turn.workspace_ids.clear();
        turn.groups.clipboard = true;
        assert_eq!(names(&turn), ["ternlet_local_clipboard"]);
        let lifetime = turn.lifetime.subscribe();
        drop(turn);
        assert!(lifetime.has_changed().is_err());
        assert!(!valid.load(Ordering::Acquire));
    }
}
