use super::*;
use mcp_hub::{AgentTools, EffectiveToolSpec, RichReply, TurnStamp};
use workspace_files::{Output, Prepared};

pub(super) type Response = oneshot::Sender<Result<RichReply, String>>;
const PREFIX: &str = "ternlet_local_";

fn inventory(turn: &Turn) -> AgentTools {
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
        browser: groups.browser,
        websites: groups.websites,
        local,
    }
}

impl BrowserApp {
    pub(in crate::browser) fn local_tools(&self, owner: TabId) -> AgentTools {
        self.agents[owner]
            .local
            .turn
            .as_ref()
            .map(inventory)
            .unwrap_or_default()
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
        title: String,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> oneshot::Receiver<bool> {
        let (reply, rx) = oneshot::channel();
        self.agents[owner].permissions.push(sessions::Permission {
            id: Uuid::new_v4(),
            title,
            reply,
            answer: None,
            local: true,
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
            let _ = tx.send(Err(
                "Local tool unavailable. Check this conversation's grants.".into(),
            ));
            return;
        }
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
            let consent=self.ask_once(owner,"Read clipboard text once? This sends the current text to the provider when you approve. Images and files stay private.".into(),window,cx);
            cx.spawn_in(window, async move |this,cx| {
                let allowed=tokio::select!{biased; _=tx.closed()=>false, answer=consent=>answer.unwrap_or(false)};
                let _=this.update_in(cx,|app,win,cx| {
                    let result=if allowed && !tx.is_closed() && app.local_current(owner,stamp) {
                        app.agents[owner].local.sensitive=true;
                        cx.read_from_clipboard().and_then(|item|item.entries().iter().find_map(|e|match e {
                            ClipboardEntry::String(s)=>Some(s.text.clone()),
                            _=>None,
                        })).filter(|s|s.len()<=32_000).map(|s|(s,None)).ok_or_else(||"Clipboard must contain up to 32 KB of text. Ask the user to paste it.".to_string())
                    } else {Err("Clipboard access denied.".into())};
                    let _=tx.send(result);
                    app.drive_agents(win,cx);
                });
            }).detach();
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
        if turn.groups.artifacts {
            if local.managed.is_none() {
                let path = self
                    .chats_path
                    .with_file_name("artifacts")
                    .join(local.key.to_string());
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
        local.sensitive = true;
        let runtime = self.runtime.clone();
        cx.spawn_in(window,async move |this,cx| {
            let prepared=runtime.spawn_blocking(move || workspace_files::prepare(&grants,&name,&args)).await;
            let response=match prepared {
                Ok(Ok(Prepared::Done(out)))=>Ok(out),
                Ok(Ok(Prepared::Change(change)))=>{
                    if tx.is_closed() || !token.load(AtomicOrdering::Acquire) {return;}
                    if change.requires_confirmation {
                        let consent=this.update_in(cx,|app,window,cx| {
                            app.local_current(owner,stamp).then(||app.ask_once(owner,format!("{}\n\n{}",change.title,change.diff),window,cx))
                        });
                        let Ok(Some(consent))=consent else {return;};
                        let allowed=tokio::select!{biased; _=tx.closed()=>false, answer=consent=>answer.unwrap_or(false)};
                        if !allowed {
                            let _=tx.send(Err("Change declined. The file was not modified.".into()));
                            let _=this.update_in(cx,|app,window,cx|app.drive_agents(window,cx));
                            return;
                        }
                    }
                    if !this.update(cx,|app,_|app.local_current(owner,stamp)).unwrap_or(false) {return;}
                    let work=runtime.spawn_blocking(move ||{
                        let result=change.commit(||token.load(AtomicOrdering::Acquire) && !tx.is_closed());
                        (tx,result)
                    }).await;
                    let Ok((sender,result))=work else {return;};
                    tx=sender;
                    result
                }
                Ok(Err(message))=>Err(message),
                Err(_)=>Err("File processing stopped.".into()),
            };
            let _=this.update(cx,|app,cx|{
                if !app.local_current(owner,stamp) || tx.is_closed(){return;}
                let result=response.map(|Output{text,image,artifact,..}|{
                    if let Some(artifact)=artifact {app.record_artifact(owner,artifact,cx);}
                    (text,image)
                });
                let _=tx.send(result);
            });
        }).detach();
    }
}

#[cfg(test)]
mod tests {
    use super::{ToolGroups, Turn, inventory};
    use std::sync::{
        Arc,
        atomic::{AtomicBool, Ordering},
    };

    #[test]
    fn groups_expose_only_available_capabilities_and_retire_with_the_turn() {
        let valid = Arc::new(AtomicBool::new(true));
        let mut turn = Turn {
            groups: ToolGroups::default(),
            valid: valid.clone(),
            workspace_ids: vec![],
            snapshots: vec![],
            share: None,
        };
        let names = |turn: &Turn| {
            inventory(turn)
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
        drop(turn);
        assert!(!valid.load(Ordering::Acquire));
    }
}
