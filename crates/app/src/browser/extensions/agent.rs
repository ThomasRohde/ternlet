use super::*;

use mcp_hub::{EffectiveToolSpec, RichReply, TurnStamp};

fn identity(args: &Value) -> ExtResult<(Uuid, u64)> {
    let id = args["id"]
        .as_str()
        .and_then(|s| Uuid::parse_str(s).ok())
        .ok_or("Supply the selected extension id.")?;
    let rev = args["revision"]
        .as_u64()
        .ok_or("Read the latest revision first.")?;
    Ok((id, rev))
}

impl BrowserApp {
    pub(in crate::browser) fn extension_author_context(&self, owner: TabId) -> String {
        let Some((id, chat)) = self.extensions.authors.get(&owner) else {
            return String::new();
        };
        if self.agents[owner].consent.id == *chat
            && let Ok(r) = self.extensions.library.get(*id)
        {
            format!(
                "[Selected extension {id}, revision {}. Use action inspect before editing.]\n",
                r.revision
            )
        } else {
            String::new()
        }
    }
    pub(in crate::browser) fn extension_author_tool() -> EffectiveToolSpec {
        EffectiveToolSpec{name:"ternlet_local_extension".into(),description:"Build or change a browser extension, interactive side panel or full-page site view. Start with action guide. Create opens a preview. Use present to move the selected open site extension between page and panel on request. Only the user can connect, install, trust reads, enable auto-load or choose a default.".into(),
            parameters:json!({"type":"object","properties":{
                "action":{"type":"string","enum":["guide","inspect","create","edit","validate","preview","test","review","present"]},
                "view":{"type":"string","enum":["page","panel"],"description":"For present only. Changes the open site extension in this tab for this visit."},
                "id":{"type":"string"},"revision":{"type":"integer"},
                "package":{"type":"object","properties":{
                    "sdk":{"type":"integer","enum":[1]},
                    "manifest":{"type":"object","properties":{
                        "name":{"type":"string"},"description":{"type":"string"},
                        "scope":{"type":"string","description":"Site scope from guide. Omit for browser-wide extensions."},
                        "fields":{"type":"object","additionalProperties":{"type":"string"},"description":"Field name to CSS selector, e.g. title to h1"},
                        "articleLinks":{"type":"string","description":"Optional selector for visible article anchors on this site. See guide."},
                        "permissions":{"type":"array","items":{"type":"string","enum":["storage","agent.draft","tabs.read","tabs.activate","tabs.open"]}},
                        "tools":{"type":"array","items":{"type":"object"},"description":"See guide for WebMCP tool declarations"},
                        "toolbar":{"type":"boolean"},"contextMenu":{"type":"boolean"},"command":{"type":"string"},
                        "dataVersion":{"type":"integer"}
                    },"required":["name","description"],"additionalProperties":false},
                    "files":{"type":"object","properties":{"html":{"type":"string","description":"Body fragment"},"css":{"type":"string"},"js":{"type":"string"}},"required":["html"],"additionalProperties":false}
                },"required":["sdk","manifest","files"],"additionalProperties":false},
                "edits":{"type":"array","items":{"type":"object","properties":{"file":{"type":"string"},"find":{"type":"string"},"text":{"type":"string"}},"required":["file","text"]}},
                "separate":{"type":"boolean","description":"Only for a deliberately separate new app while another one is selected."},
                "step":{"type":"object","properties":{"selector":{"type":"string"},"action":{"type":"string","enum":["click","input","fields"]},"value":{"type":"string"},"fields":{"type":"object","additionalProperties":{"type":"string"},"description":"Fictional field values for a disconnected site.onChange test"}}}
            },"required":["action"],"additionalProperties":false})}
    }

    pub(in crate::browser) fn author_extension(
        &mut self,
        owner: TabId,
        stamp: TurnStamp,
        args: Value,
        tx: oneshot::Sender<ExtResult<RichReply>>,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        if tx.is_closed() {
            return;
        }
        if owner != self.active_tab_id
            || !self.accepts_command(stamp, owner)
            || !self.extensions_available()
            || !self.local_tools(owner).browser
            || !self.metadata_visible(Some(owner), self.active_tab().unwrap())
        {
            let _ = tx.send(Err(
                "Return to the original regular tab and check browser access.".into(),
            ));
            return;
        }
        // Keep generated source and test data out of the conversation card.
        // The same display name can correspond to parallel provider calls.
        let entries = &mut self.agents[owner].entries;
        if let Some(ix) = sessions::match_running_card(entries, "local_extension")
            && let ChatEntry::ToolCall { title, .. } = &mut entries[ix]
        {
            *title = match args["action"].as_str() {
                Some("guide") => "Read extension guide",
                Some("create") => "Build interactive preview",
                Some("edit") => "Update preview",
                Some("validate") => "Check extension",
                Some("test") => "Test preview",
                Some("inspect") => "Read extension source",
                Some("preview") => "Open preview",
                Some("present") => "Change extension view",
                Some("review") => "Request access review",
                _ => "Work on extension",
            }
            .into();
            cx.notify();
        }
        let reply = self.handle_author(owner, &args, window, cx);
        match reply {
            Ok(None) => {
                let (send, recv) = oneshot::channel();
                let p = self.extensions.panel.as_mut().unwrap();
                p.inspect = Some((
                    Uuid::new_v4(),
                    send,
                    args.get("step").cloned().unwrap_or_else(|| json!({})),
                ));
                self.send_extension_step();
                let wait = self
                    .runtime
                    .spawn(async move { tokio::time::timeout(Duration::from_secs(8), recv).await });
                cx.spawn(async move |this, cx| {
                    let reply = wait.await;
                    let _ = this.update(cx, |app, _| {
                        let result = if app.accepts_command(stamp, owner)
                            && app.active_tab_id == owner
                            && let Ok(Ok(Ok(value))) = reply
                        {
                            Ok((value.to_string(), None))
                        } else {
                            Err(
                                "Preview changed or did not respond. Reopen it and try again."
                                    .into(),
                            )
                        };
                        let _ = tx.send(result);
                    });
                })
                .detach();
            }
            result => {
                let _ = tx.send(result.map(|v| (v.unwrap().to_string(), None)));
            }
        }
    }

    pub(super) fn send_extension_step(&self) {
        if let Some(p) = self.extensions.panel.as_ref().filter(|p| p.ready)
            && let Some((ticket, _, step)) = &p.inspect
        {
            self.post_panel(p.run, json!({"type":"inspect","ticket":ticket,"step":step}));
        }
    }

    fn handle_author(
        &mut self,
        owner: TabId,
        args: &Value,
        win: &mut Window,
        cx: &mut Context<Self>,
    ) -> ExtResult<Option<Value>> {
        let action = args["action"]
            .as_str()
            .ok_or("Choose an extension action.")?;
        let conversation = self.agents[owner].consent.id;
        let selected = self
            .extensions
            .authors
            .get(&owner)
            .filter(|(_, key)| *key == conversation)
            .and_then(|(id, _)| self.extensions.library.items.get(id));
        if action == "guide" {
            return Ok(Some(
                json!({"tabId":owner.0,"scope":self.active_tab().and_then(|t|t.permission_site().key()),
                "next":if selected.is_some(){"Use inspect then edit the selected extension by id and revision."}else{"For a website call browser_get_page_info then browser_inspect_dom before choosing fields. Do not invent selectors."},
                "selected":selected.map(|r|json!({"id":r.id,"revision":r.revision,"installed":r.installed.as_ref().map(|s|s.revision)})),
                "guide":include_str!("../../../../../docs/extensions/agent.md")}),
            ));
        }
        if self
            .extensions
            .panel
            .as_ref()
            .is_some_and(|p| p.confirm.is_some())
            || matches!(
                self.extensions.view,
                Some(View::Review(..) | View::Remove(..))
            )
        {
            return Err("Wait for the user to finish the native review.".into());
        }
        let id = if action == "create" {
            if selected.is_some_and(|r| r.latest().is_some()) && args["separate"] != true {
                return Err("An extension is selected. Use inspect then edit it, preserving the user's identity and saved data. Only set separate:true if the user requested a different extension.".into());
            }
            let package = Package::parse(&args["package"].to_string())?;
            if !self.extension_matches(&package.manifest, self.active_tab().unwrap()) {
                return Err("Use the current application scope from guide.".into());
            }
            let id = self.extensions.library.create(package)?;
            self.extensions.authors.insert(owner, (id, conversation));
            id
        } else {
            let r = selected.ok_or("Choose Edit with agent on an extension or create a draft.")?;
            let s = r.latest().ok_or("Extension removed.")?;
            let id = r.id;
            if !self.extension_matches(&s.package.manifest, self.active_tab().unwrap()) {
                return Err("Return to the application this extension belongs to.".into());
            }
            if action == "inspect" {
                if args.get("id").is_some() && args["id"] != id.to_string() {
                    return Err("Wrong extension. Check guide.".into());
                }
                return Ok(Some(
                    json!({"id":id,"revision":r.revision,"version":s.revision,"tabId":owner.0,"package":s.package,
                    "installed":r.installed.as_ref().map(|i|i.revision),"draft":r.draft.as_ref().map(|d|d.revision)}),
                ));
            }
            if identity(args)? != (id, r.revision) {
                return Err("Selection or revision changed. Inspect again.".into());
            }
            match action {
                "edit" => {
                    let next = s.package.change(&args["edits"])?;
                    if !self.extension_matches(&next.manifest, self.active_tab().unwrap()) {
                        return Err("Use the working application scope.".into());
                    }
                    self.extensions.library.edit(id, r.revision, next)?;
                }
                "validate" => {
                    s.package.validate()?;
                }
                "test" => {
                    if args["step"]["action"] == "fields" {
                        let fields = &args["step"]["fields"];
                        if !fields.as_object().is_some_and(|map| {
                            !map.is_empty()
                                && map.len() == s.package.manifest.fields.len()
                                && map.iter().all(|(k, v)| {
                                    s.package.manifest.fields.contains_key(k)
                                        && v.as_str().is_some_and(|s| s.len() <= 1024)
                                })
                        }) {
                            return Err(
                                "Provide a short fictional string for each manifest field.".into(),
                            );
                        }
                    }
                    if !self.extensions.panel.as_ref().is_some_and(|p| {
                        p.id == id
                            && p.version == s.revision
                            && p.preview == Some(owner)
                            && p.pins.is_none()
                            && self.extension_current(p)
                            && p.inspect.as_ref().is_none_or(|(_, tx, _)| tx.is_closed())
                    }) {
                        return Err(
                            "Open a disconnected preview of this revision before testing.".into(),
                        );
                    }
                    return Ok(None);
                }
                "preview" => {}
                "present" => {
                    let in_page = match args["view"].as_str() {
                        Some("page") => true,
                        Some("panel") => false,
                        _ => return Err("Choose page or panel for this visit.".into()),
                    };
                    if !self.extensions.panel.as_ref().is_some_and(|p| {
                        p.id == id
                            && p.version == s.revision
                            && p.manifest.scope.is_some()
                            && self.extension_current(p)
                    }) {
                        return Err("Open the selected site extension on its website first.".into());
                    }
                    self.place_extension(in_page)?;
                    cx.notify();
                    return Ok(Some(json!({"id":id,"tabId":owner.0,"view":args["view"],
                        "temporary":true,"defaultChanged":false})));
                }
                "review" => {
                    let view = View::Review(id, r.revision, s.revision);
                    self.open_extension_view(view, win, cx);
                }
                _ => return Err("Read the guide for supported actions.".into()),
            }
            id
        };
        let r = self.extensions.library.get(id)?;
        let version = r.latest().unwrap().revision;
        let mut reply = json!({"id":id,"revision":r.revision,"version":version,"tabId":owner.0,"installed":r.installed.as_ref().map(|s|s.revision),"valid":true});
        if matches!(action, "preview" | "edit" | "create") {
            let fields = &r.latest().unwrap().package.manifest.fields;
            if !fields.is_empty() {
                reply["check"] = json!(
                    "Test with step {action:'fields',fields:{...}} using fictional strings for all fields. Verify text changes. site.onChange(row => ...) supplies plain strings, never DOM nodes. Only claim live results after user review."
                );
            }
            self.start_extension(id, version, true, None, win, cx)?;
            reply["preview"] = json!("Disconnected. Call test, then leave Review to the user.");
        }
        if action == "review" {
            reply["review"] = json!("Only the user may connect or install.");
        }
        Ok(Some(reply))
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[::core::prelude::v1::test]
    fn authoring_uses_private_channel_and_explicit_revisions() {
        let tool = BrowserApp::extension_author_tool();
        assert_eq!(tool.name, "ternlet_local_extension");
        let schema = &tool.parameters["properties"];
        assert_eq!(schema["view"]["enum"], json!(["page", "panel"]));
        assert!(
            schema["action"]["enum"]
                .as_array()
                .unwrap()
                .contains(&json!("present"))
        );
        assert!(schema.get("default").is_none());
        assert!(identity(&json!({"revision":2})).is_err());
        assert!(identity(&json!({"id":Uuid::new_v4()})).is_err());
        let id = Uuid::new_v4();
        assert_eq!(identity(&json!({"id":id,"revision":7})).unwrap(), (id, 7));
    }
}
