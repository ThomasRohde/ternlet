//! A user can trust an installed site's named read scripts from a native
//! request. Neither the SDK nor the authoring tool can make this decision.
use super::*;
use crate::{
    extensions::{ReadTrust, StartRead},
    permissions::{read_script, read_script_call, signature},
};

#[derive(Clone)]
pub(super) struct Review {
    pub ticket: Uuid,
    pub trust: ReadTrust,
    pub since: Option<Instant>,
    pub code: bool,
    revision: u64,
}

#[derive(Clone, Copy, Debug)]
pub(super) enum Choice {
    Review,
    Back,
    Code,
    Trust { auto_load: bool },
}

fn button(input: &Value, tool: &str) -> Option<StartRead> {
    if !input["args"].as_object()?.is_empty() {
        return None;
    }
    let start = StartRead {
        tool: tool.to_owned(),
        button: input["button"]["id"].as_str()?.into(),
        label: input["button"]["label"].as_str()?.into(),
        enabled: false,
    };
    start.valid().then_some(start)
}

impl BrowserApp {
    fn installed_reads(&self, p: &Running) -> Option<Pins> {
        if p.preview.is_some() || !self.extension_current(p) {
            return None;
        }
        let (binding, pins) = self.review_extension(p.id, p.version).ok()?;
        if p.binding != Some(binding) || p.pins.as_ref() != Some(&pins) {
            return None;
        }
        let tab = self.active_tab()?;
        let mut reads = Pins::new();
        for spec in p.manifest.tools.iter().filter(|s| s.custom && !s.write) {
            // review_extension already checked uniqueness, the current script
            // and its signature for each entry.
            let t = tab.tools.iter().find(|t| t.name == spec.name)?;
            if read_script(t) {
                reads.insert(t.name.clone(), signature(t));
            }
        }
        Some(reads)
    }

    pub(super) fn read_offer(&self, t: &ToolDescriptor, input: &Value) -> Option<Review> {
        if !read_script_call(t, &input["args"]) {
            return None;
        }
        let p = self.extensions.panel.as_ref()?;
        let tools = self.installed_reads(p)?;
        if tools.get(&t.name) != Some(&signature(t)) {
            return None;
        }
        // Someone who allowed the listing once can still choose auto-load
        // while reviewing the first discussion in this same document.
        let on_open = button(input, &t.name).or_else(|| {
            p.approved_start
                .as_ref()
                .filter(|s| tools.contains_key(&s.tool))
                .cloned()
        });
        Some(Review {
            ticket: Uuid::new_v4(),
            revision: self.extensions.library.get(p.id).ok()?.revision,
            trust: ReadTrust { tools, on_open },
            since: None,
            code: false,
        })
    }

    pub(super) fn trusted_script_call(
        &self,
        p: &Running,
        t: &ToolDescriptor,
        args: &Value,
    ) -> bool {
        let Some(trust) = self.extensions.library.trusted_reads(p.key()) else {
            return false;
        };
        trust.tools.get(&t.name) == Some(&signature(t))
            && read_script_call(t, args)
            && self.installed_reads(p).as_ref() == Some(&trust.tools)
    }

    pub(super) fn choose_reads(
        &mut self,
        ticket: Uuid,
        choice: Choice,
        win: &mut Window,
        cx: &mut Context<Self>,
    ) -> ExtResult<()> {
        let changed = "The request changed. Load the data again to review it.";
        let p = self.extensions.panel.as_ref().ok_or(changed)?;
        let c = p.confirm.as_ref().ok_or(changed)?;
        let review = c
            .reads
            .as_ref()
            .filter(|r| r.ticket == ticket)
            .ok_or(changed)?;
        if c.created.elapsed() >= Duration::from_secs(40)
            || c.epoch != p.epoch
            || !self.extension_current(p)
        {
            return Err(changed.into());
        }
        if let Choice::Trust { auto_load } = choice {
            // A second, separate click on the native review is required.
            if review
                .since
                .is_none_or(|t| t.elapsed() < Duration::from_millis(450))
            {
                return Ok(());
            }
            let t = c.registration.as_ref().ok_or(changed)?;
            let current = self.read_offer(t, &c.args).ok_or(changed)?;
            if self.pinned_tool(p, &t.name)? != t
                || current.revision != review.revision
                || current.trust != review.trust
                || (auto_load && review.trust.on_open.is_none())
            {
                return Err(changed.into());
            }
            let (run, id) = (p.run, c.id);
            let mut trust = current.trust;
            if let Some(start) = &mut trust.on_open {
                start.enabled = auto_load;
            }
            self.extensions
                .library
                .set_trusted_reads(p.key(), review.revision, Some(trust))?;
            self.answer_extension(run, id, true, win, cx);
            self.set_status_toast(
                if auto_load {
                    "Reads trusted. Auto-load is on."
                } else {
                    "Reads trusted for this extension"
                },
                false,
                cx,
            );
            return Ok(());
        }
        let review = self
            .extensions
            .panel
            .as_mut()
            .and_then(|p| p.confirm.as_mut())
            .and_then(|c| c.reads.as_mut())
            .ok_or(changed)?;
        match choice {
            Choice::Review => {
                review.since = Some(Instant::now());
                review.code = false;
            }
            Choice::Back => review.since = None,
            Choice::Code => review.code = !review.code,
            Choice::Trust { .. } => unreachable!(),
        }
        Ok(())
    }

    pub(super) fn start_trusted_read(&mut self) {
        let Some(p) = self.extensions.panel.as_ref().filter(|p| {
            p.pending_start
                && p.ready
                && p.binding.is_some()
                && !p.paused
                && p.confirm.is_none()
                && p.call.is_none()
                && p.preview.is_none()
        }) else {
            return;
        };
        let start = self
            .extensions
            .library
            .trusted_reads(p.key())
            .and_then(|trust| trust.on_open.as_ref())
            .filter(|start| start.enabled);
        // A docked reader may reconnect before the new tab has finished
        // registering tools. Leave startup pending until that notification.
        if start.is_some()
            && self
                .active_tab()
                .is_none_or(|tab| tab.in_flight_call_id.is_some() || tab.tools.is_empty())
        {
            return;
        }
        let request = start.and_then(|start| {
            let t = self.pinned_tool(p, &start.tool).ok()?;
            self.trusted_script_call(p, t, &json!({}))
                .then(|| json!({"type":"start-read","epoch":p.epoch,"read":start}))
        });
        let run = p.run;
        self.extensions.panel.as_mut().unwrap().pending_start = false;
        if let Some(message) = request {
            // This goes only to the isolated extension frame. The operation
            // it initiates still passes the normal SDK and dispatch checks.
            self.post_panel(run, message);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::permissions::{Effect, classify};
    use webmcp_protocol::{CustomToolSpec, ToolSource};

    fn read(name: &str, schema: Value) -> ToolDescriptor {
        let spec: CustomToolSpec = serde_json::from_value(json!({
            "name": name, "description": "Read the current listing",
            "inputSchema": schema, "code": "return document.title",
            "annotations": {"readOnlyHint":true, "destructiveHint":false}
        }))
        .unwrap();
        spec.to_descriptor("https://news.ycombinator.com")
    }

    #[::core::prelude::v1::test]
    fn story_ids_and_limits_are_variable_but_other_inputs_still_ask() {
        let tool = read(
            "get_item",
            json!({
                "type":"object", "required":["id"], "properties":{
                    "id":{"type":"string"}, "page":{"type":"integer","minimum":1,"maximum":50},
                    "max_comments":{"type":"integer","maximum":200},
                    "max_chars":{"type":"integer","maximum":5000},
                    "max_depth":{"type":"number","enum":[1,2]},
                    "mode":{"type":"integer"}, "update_id":{"type":"string"},
                    "description":{"type":"string"}
                }
            }),
        );
        for id in ["19", "78923456"] {
            let args = json!({"id":id,"page":2,"max_comments":100,"max_chars":3000,"max_depth":2});
            assert!(read_script_call(&tool, &args));
            assert!(matches!(classify(&tool, &args), Effect::Mandatory(_)));
        }
        for args in [
            json!(null),
            json!([]),
            json!({}),
            json!({"id":42}),
            json!({"id":""}),
            json!({"id":"https://example.test/"}),
            json!({"id":"1","page":0}),
            json!({"id":"1","page":51}),
            json!({"id":"1","page":1.5}),
            json!({"id":"1","max_chars":5001}),
            json!({"id":"1","max_depth":3}),
            json!({"id":"1","mode":1}),
            json!({"id":"1","extra":0}),
            json!({"id":"1","description":"123"}),
            json!({"id":"1","update_id":"5"}),
            json!({"id":"1","page":{"action":"send"}}),
        ] {
            assert!(!read_script_call(&tool, &args), "{args}");
        }
    }

    #[::core::prelude::v1::test]
    fn only_explicit_read_scripts_with_simple_inputs_are_eligible() {
        let schema = json!({"type":"object","properties":{"section":{"type":"string"}}});
        let tool = read("list_stories", schema.clone());
        assert!(read_script_call(&tool, &json!({})));
        assert!(!read_script_call(&tool, &json!({"section":"top"})));
        for name in [
            "save_item",
            "delete_item",
            "listAndSend",
            "run",
            "get_and_edit",
            "getDelete",
        ] {
            assert!(!read_script(&read(name, schema.clone())), "{name}");
        }
        for change in [
            (|t: &mut ToolDescriptor| t.source = ToolSource::NativeCdp) as fn(&mut ToolDescriptor),
            |t| t.auto_submit = true,
            |t| t.annotations.read_only_hint = None,
            |t| t.annotations.read_only_hint = Some(false),
            |t| t.annotations.destructive_hint = Some(true),
            |t| t.annotations.open_world_hint = Some(true),
            |t| t.input_schema["oneOf"] = json!([]),
            |t| t.input_schema["required"] = json!(["section"]),
            |t| t.input_schema["required"] = json!("broken"),
        ] {
            let mut other = tool.clone();
            change(&mut other);
            assert!(!read_script(&other));
        }
    }

    #[::core::prelude::v1::test]
    fn auto_load_requires_an_empty_call_and_a_plain_extension_button() {
        let input = json!({"args":{}, "button":{"id":"load","label":"Load stories"}});
        let start = button(&input, "list_stories").unwrap();
        assert_eq!(start.label, "Load stories");
        assert!(!start.enabled);
        for invalid in [
            json!({"args":{}}),
            json!({"button":{"id":"load","label":"Load stories"}}),
            json!({"args":{"id":"1"},"button":input["button"]}),
            json!({"args":{},"button":{"id":"#load","label":"Load"}}),
            json!({"args":{},"button":{"id":"load","label":"Load\nand save"}}),
        ] {
            assert!(button(&invalid, "list_stories").is_none());
        }
    }
}
