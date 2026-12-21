use super::*;
use crate::{
    extensions::Tool,
    permissions::{TrustLevel, classify, signature, website_effect},
};

fn descriptor<'a>(tab: &'a TabState, spec: &Tool) -> ExtResult<&'a ToolDescriptor> {
    let mut matches = tab.tools.iter().filter(|t| t.name == spec.name);
    let Some(t) = matches.next() else {
        return Err(format!(
            "{} is unavailable. Check site access or ask an agent to repair this extension.",
            spec.name
        ));
    };
    if matches.next().is_some()
        || spec.custom != t.source.is_custom()
        || t.auto_submit
        || t.annotations.destructive_hint == Some(true)
        || (!spec.write && !t.is_read_only())
        || !storage::url_matches_approval_scope(&tab.url, &tab.origin, &t.origin)
        || spec
            .reads
            .iter()
            .any(|args| classify(t, args) != Effect::Read)
    {
        return Err(format!(
            "The definition or access for {} does not match.",
            spec.name
        ));
    }
    Ok(t)
}

impl BrowserApp {
    // The active catalog and saved scripts can be refreshed separately.
    // Check the actual code and scope again before review or execution.
    fn current_script(&self, tool: &ToolDescriptor) -> bool {
        let Some(tab) = self.active_tab() else {
            return false;
        };
        let Some(pack) = self
            .custom_tools
            .match_url(&tab.url)
            .filter(|pack| tab.uses_pack(pack) && pack.scope_key() == tool.origin)
        else {
            return false;
        };
        let mut scripts = pack.tools.iter().filter(|s| s.name == tool.name);
        scripts
            .next()
            .is_some_and(|s| s.to_descriptor(&tool.origin) == *tool)
            && scripts.next().is_none()
    }

    pub(super) fn extension_code(&self, name: &str) -> Option<&str> {
        let tab = self.active_tab()?;
        self.custom_tools
            .match_url(&tab.url)
            .filter(|pack| tab.uses_pack(pack))?
            .tools
            .iter()
            .find(|t| t.name == name)
            .map(|t| t.code.as_str())
    }

    pub(super) fn review_extension(&self, id: Uuid, version: u64) -> ExtResult<(Binding, Pins)> {
        let snap = self.extensions.library.get(id)?.find(version)?;
        let manifest = &snap.package.manifest;
        let binding = self
            .extension_binding(manifest)
            .ok_or("Visit the matching website and wait for it to finish loading.")?;
        let tab = self.active_tab().ok_or("Tab closed.")?;
        let mut pins = Pins::new();
        for spec in &manifest.tools {
            let t = descriptor(tab, spec)?;
            if spec.custom && !self.current_script(t) {
                return Err("The saved script changed or is missing. Check site access.".into());
            }
            pins.insert(spec.name.clone(), signature(t));
        }
        Ok((binding, pins))
    }

    pub(super) fn stop_fields(&self, p: &Running) {
        if (p.manifest.fields.is_empty() && p.manifest.article_links.is_none()) || p.pins.is_none()
        {
            return;
        }
        if let (Some(b), Some(h)) = (p.binding, &self.webview_host) {
            h.execute_script(
                b.tab,
                &format!("dispatchEvent(new Event('ternlet:stop:{}'))", p.epoch),
            );
        }
    }

    pub(super) fn watch_fields(&self) {
        let Some(p) = self.extensions.panel.as_ref().filter(|p| {
            p.ready
                && p.pins.is_some()
                && (!p.manifest.fields.is_empty() || p.manifest.article_links.is_some())
                && self.extension_current(p)
        }) else {
            return;
        };
        if let (Some(tab), Some(host)) = (self.active_tab(), &self.webview_host) {
            let args = json!({"href":tab.url,"ticket":p.epoch,"fields":p.manifest.fields,"articleLinks":p.manifest.article_links});
            host.execute_script(tab.id, &format!("{}({args})", include_str!("fields.js")));
        }
    }

    pub(in crate::browser) fn extension_fields(
        &mut self,
        tab: TabId,
        source: &str,
        ticket: &str,
        args: Value,
        cx: &mut Context<Self>,
    ) {
        let Some(p) = self.extensions.panel.as_ref() else {
            return;
        };
        if p.pins.is_none()
            || (p.manifest.fields.is_empty() && p.manifest.article_links.is_none())
            || self.active_tab_id != tab
            || p.epoch.to_string() != ticket
            || !self.extension_current(p)
            || self.active_tab().is_none_or(|t| t.url != source)
        {
            return;
        }
        let args = if p.manifest.article_links.is_some() {
            let links = args["links"]
                .as_array()
                .filter(|a| a.len() <= 100)
                .map_or(&[][..], Vec::as_slice);
            self.extensions
                .panel
                .as_mut()
                .unwrap()
                .articles
                .set_links(links);
            args["fields"].clone()
        } else {
            args
        };
        let p = self.extensions.panel.as_ref().unwrap();
        let Some(values) = args.as_object() else {
            return;
        };
        if values.len() != p.manifest.fields.len()
            || values.iter().any(|(k, v)| {
                !p.manifest.fields.contains_key(k)
                    || !(v.is_null() || v.as_str().is_some_and(|s| s.len() <= 8192))
            })
        {
            return;
        }
        if p.fields.as_ref() == Some(&args) {
            return;
        }
        let missing: Vec<_> = values
            .iter()
            .filter(|(_, v)| v.is_null())
            .map(|(k, _)| k.as_str())
            .collect();
        let problem = (!missing.is_empty()).then(|| {
            format!(
                "Page fields missing: {}. Your saved data is safe.",
                missing.join(", ")
            )
        });
        self.post_panel(
            p.run,
            json!({"type":"event","event":"site","data":args,"epoch":p.epoch}),
        );
        let p = self.extensions.panel.as_mut().unwrap();
        p.fields = Some(args);
        if p.problem != problem {
            p.problem = problem;
            cx.notify();
        }
    }

    pub(super) fn pinned_tool<'a>(
        &'a self,
        p: &Running,
        name: &str,
    ) -> ExtResult<&'a ToolDescriptor> {
        let spec = p
            .manifest
            .tools
            .iter()
            .find(|t| t.name == name)
            .ok_or("Tool not declared.")?;
        let tab = self.active_tab().ok_or("Tab closed.")?;
        let t = descriptor(tab, spec)?;
        if p.pins.as_ref().and_then(|pins| pins.get(name)) != Some(&signature(t))
            || spec.custom && !self.current_script(t)
        {
            return Err("The site tool changed. Review access again.".into());
        }
        Ok(t)
    }
    pub(super) fn extension_tools(&self, p: &Running) -> ExtResult<Value> {
        if p.pins.is_none() {
            return Err("Review access to use website tools.".into());
        }
        let mut tools = vec![];
        for spec in &p.manifest.tools {
            let t = self.pinned_tool(p, &spec.name)?;
            tools.push(json!({"name":t.name,"description":t.description,"inputSchema":t.input_schema,"outputSchema":t.output_schema,"write":spec.write,"custom":spec.custom}));
        }
        let value = Value::Array(tools);
        if value.to_string().len() > 256 * 1024 {
            return Err("Tool schemas exceed the panel limit.".into());
        }
        Ok(value)
    }

    fn extension_yolo(&self, p: &Running, t: &ToolDescriptor, args: &Value) -> bool {
        p.preview.is_none()
            && (!t.source.is_custom()
                || p.manifest
                    .tools
                    .iter()
                    .any(|s| s.name == t.name && !s.write))
            && self
                .active_tab()
                .and_then(|tab| self.yolo_rule(self.caller(tab.id), tab))
                .is_some_and(|rule| rule.covers(t))
            && self
                .review(
                    Some(self.active_tab_id),
                    self.active_tab_id,
                    Area::Website,
                    website_effect(t, args),
                    Some(t),
                )
                .decision
                .automatic()
    }

    pub(in crate::browser) fn current_extension_request(&self, key: (u64, u64)) -> bool {
        self.extensions.panel.as_ref().is_some_and(|p| {
            self.extension_visible()
                && self.extension_current(p)
                && p.preview.is_none()
                && p.confirm.as_ref().is_some_and(|c| {
                    key == (p.run, c.id)
                        && c.epoch == p.epoch
                        && c.op == "site.call"
                        && c.created.elapsed() >= Duration::from_millis(450)
                        && c.created.elapsed() < Duration::from_secs(40)
                        && c.registration
                            .as_ref()
                            .is_some_and(|t| self.pinned_tool(p, &t.name).ok() == Some(t))
                })
        })
    }

    pub(in crate::browser) fn continue_extension_read(
        &mut self,
        key: (u64, u64),
        win: &mut Window,
        cx: &mut Context<Self>,
    ) {
        if self.current_extension_request(key)
            && let Some(p) = self.extensions.panel.as_ref()
            && let Some(c) = &p.confirm
            && let Some(t) = &c.registration
            && self.extension_yolo(p, t, &c.args["args"])
        {
            self.answer_extension(key.0, key.1, true, win, cx);
        }
    }

    pub(super) fn extension_call(
        &mut self,
        id: u64,
        input: &Value,
        confirmed: bool,
        cx: &mut Context<Self>,
    ) -> ExtResult<Option<Value>> {
        let p = self.extensions.panel.as_ref().ok_or("Panel closed.")?;
        let name = input["name"].as_str().ok_or("Supply a tool name.")?;
        let args = &input["args"];
        if !args.is_object() || args.to_string().len() > 16 * 1024 {
            return Err("Use a small argument object.".into());
        }
        let t = self.pinned_tool(p, name)?.clone();
        let spec = p.manifest.tools.iter().find(|s| s.name == name).unwrap();
        let effect = classify(&t, args);
        if (!spec.write && !spec.custom && effect != Effect::Read)
            || matches!(effect, Effect::Destructive | Effect::External)
            || (!spec.custom && matches!(effect, Effect::Mandatory(_)))
        {
            return Err("This operation needs the website's own controls.".into());
        }
        if p.call.is_some()
            || self
                .active_tab()
                .is_none_or(|t| t.in_flight_call_id.is_some())
            || p.last_site
                .is_some_and(|last| last.elapsed() < Duration::from_millis(75))
        {
            return Err("The website is busy. Wait a moment.".into());
        }
        let ask = match self.trust_level() {
            TrustLevel::DoNotTrust => true,
            TrustLevel::Yolo if self.extension_yolo(p, &t, args) => false,
            _ if spec.write => true,
            _ if spec.custom => !self.trusted_script_call(p, &t, args),
            _ => !spec.reads.contains(args),
        };
        if !confirmed && ask {
            let title = format!(
                "{} · {name}",
                if spec.custom {
                    "Run saved JavaScript"
                } else if spec.write {
                    "Change website"
                } else {
                    "Send arguments"
                }
            );
            let details = format!(
                "{}\n{}",
                p.manifest.scope.as_deref().unwrap_or_default(),
                serde_json::to_string_pretty(args).unwrap()
            );
            self.extensions.panel.as_mut().unwrap().pending_start = false;
            self.confirm_extension(id, "site.call", input, title, details, cx)?;
            return Ok(None);
        }
        let run = p.run;
        let epoch = p.epoch;
        let call_id = format!("extension-{}", Uuid::new_v4());
        let target = self.active_tab_id;
        let (tx, rx) = oneshot::channel();
        let p = self.extensions.panel.as_mut().unwrap();
        p.pending_start = false;
        p.call = Some(call_id.clone());
        p.last_site = Some(Instant::now());
        self.dispatch_page_tool(
            call_id.clone(),
            target,
            name.into(),
            args.clone(),
            Some(tx),
            cx,
        );
        let wait = self
            .runtime
            .spawn(async move { tokio::time::timeout(Duration::from_secs(18), rx).await });
        cx.spawn(async move |this, cx| {
            let response = wait.await;
            let _ = this.update(cx, |app, cx| {
                let Some(p) = app
                    .extensions
                    .panel
                    .as_mut()
                    .filter(|p| p.run == run && p.call.as_ref() == Some(&call_id))
                else {
                    return;
                };
                p.call = None;
                let p = app.extensions.panel.as_ref().unwrap();
                let valid = app.extension_current(p)
                    && p.epoch == epoch
                    && app.pinned_tool(p, &t.name).ok() == Some(&t);
                let result = match response {
                    _ if !valid => Err("Website connection changed. Check the site.".into()),
                    Ok(Ok(Ok(Ok(v)))) => canvas::website_result(v),
                    Ok(Ok(Ok(Err(e)))) => Err(e),
                    _ => {
                        app.cancel_tool_call(&call_id, "Extension request ended", cx);
                        Err("Request expired. Check the site before retrying.".into())
                    }
                };
                app.extension_reply(run, id, result);
            });
        })
        .detach();
        Ok(None)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use webmcp_protocol::ToolSource;

    fn listing() -> (TabState, Tool) {
        let mut tab = TabState::new(TabId(7), "https://homes.test/list/1".into());
        tab.origin = "https://homes.test".into();
        tab.committed_url = Some(tab.url.clone());
        tab.ready = true;
        tab.loading = false;
        tab.tools.push(ToolDescriptor {
            name: "listing_read".into(),
            description: "Read the listing".into(),
            input_schema: json!({"type":"object","properties":{}}),
            output_schema: None,
            annotations: webmcp_protocol::ToolAnnotations {
                read_only_hint: Some(true),
                ..Default::default()
            },
            source: ToolSource::ImperativeDocument,
            registration_id: "document-a/1".into(),
            auto_submit: false,
            origin: tab.origin.clone(),
        });
        (
            tab,
            Tool {
                name: "listing_read".into(),
                custom: false,
                write: false,
                reads: vec![json!({})],
            },
        )
    }

    #[::core::prelude::v1::test]
    fn reading_list_edit_stays_distinct_from_a_possible_booking() {
        let (tab, _) = listing();
        let mut registration = tab.tools[0].clone();
        registration.annotations.read_only_hint = Some(false);
        registration.annotations.destructive_hint = Some(false);
        registration.name = "add_to_reading_list".into();
        registration.input_schema = json!({
            "type":"object","properties":{"titleId":{"type":"string"}},
            "required":["titleId"],"additionalProperties":false
        });
        let args = json!({"titleId":"nature-0"});
        assert_eq!(classify(&registration, &args), Effect::Edit);
        // A non-destructive edit hint cannot relax a possible external action.
        registration.name = "save_book".into();
        assert_eq!(classify(&registration, &args), Effect::External);
        registration.name = "save".into();
        registration.input_schema =
            json!({"type":"object","properties":{"bookId":{"type":"string"}}});
        assert_eq!(
            classify(&registration, &json!({"bookId":"nature-0"})),
            Effect::External
        );
    }

    #[::core::prelude::v1::test]
    fn native_custom_and_write_declarations_are_distinct() {
        let (mut tab, mut spec) = listing();
        let original = descriptor(&tab, &spec).unwrap().clone();
        tab.tools.push(original.clone());
        assert!(descriptor(&tab, &spec).is_err());
        tab.tools.pop();
        tab.tools[0].source = ToolSource::CustomCached;
        assert!(descriptor(&tab, &spec).is_err());
        spec.custom = true;
        assert!(descriptor(&tab, &spec).is_err());
        spec.reads.clear();
        assert!(descriptor(&tab, &spec).is_ok());
        spec.custom = false;
        tab.tools[0] = original;
        tab.tools[0].annotations.read_only_hint = Some(false);
        assert!(descriptor(&tab, &spec).is_err());
        spec.write = true;
        assert!(descriptor(&tab, &spec).is_ok());
        tab.tools[0].auto_submit = true;
        assert!(descriptor(&tab, &spec).is_err());
        tab.tools[0].auto_submit = false;
        tab.tools[0].annotations.destructive_hint = Some(true);
        assert!(descriptor(&tab, &spec).is_err());
    }

    #[::core::prelude::v1::test]
    fn approval_definition_is_stable_but_document_and_inflight_identity_are_not() {
        let (mut tab, spec) = listing();
        let original = descriptor(&tab, &spec).unwrap().clone();
        let previous = Binding {
            tab: tab.id,
            document: tab.binding_epoch,
        };
        tab.tools[0].registration_id = "document-a/2".into();
        let now = descriptor(&tab, &spec).unwrap();
        assert_ne!(now, &original);
        assert_eq!(signature(now), signature(&original));
        tab.tools[0].input_schema =
            json!({"type":"object","properties":{"label":{"type":"string"}}});
        assert_ne!(signature(&tab.tools[0]), signature(&original));
        tab.tools[0].origin = "https://unrelated.test".into();
        assert!(descriptor(&tab, &spec).is_err());
        tab.reset_tools();
        assert!(descriptor(&tab, &spec).is_err());
        assert_ne!(
            previous,
            Binding {
                tab: tab.id,
                document: tab.binding_epoch
            }
        );
        assert_ne!(
            previous,
            Binding {
                tab: TabId(8),
                document: previous.document
            }
        );
        tab.is_inprivate = true;
        assert!(!tab.agent_visible());
    }
}
