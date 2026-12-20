use crate::{GENERATED, NO_GRANT, Output, Prepared, Result, Workspace, changes, query};
use serde_json::{Value, json};

#[derive(Clone, Debug)]
pub struct Tool {
    pub name: &'static str,
    pub description: &'static str,
    pub parameters: Value,
}

/// Six schemas cover the full workflow. The app supplies its reserved prefix
/// at the private hub boundary and filters these by enabled tool group.
pub fn tools() -> Vec<Tool> {
    let workspace = json!({"type":"string","description":"Granted folder ID. Defaults to artifacts for generated files."});
    let path = json!({"type":"string","description":"Relative to the workspace. Separate folders with /."});
    let offset = json!({"type":"integer","minimum":0});
    let limit = json!({"type":"integer","minimum":1,"maximum":100});
    let integer = json!({"type":"integer","minimum":1});
    let string = json!({"type":"string"});
    let spec = |name, description, props: Value, required: Vec<&'static str>| Tool {
        name,
        description,
        parameters: json!({"type":"object","properties":props,"required":required,"additionalProperties":false}),
    };
    vec![
        spec(
            "files_list",
            "With no arguments, list granted folders and permissions. Supply workspace to list its files.",
            json!({
                "workspace":workspace,"path":path,"offset":offset,"limit":limit
            }),
            vec![],
        ),
        spec(
            "files_read",
            "For workspace files only. User attachments are separate. Inspect metadata, list sections or read text or images. Lines and sections start at 1. Offset counts characters in the selected range or sections in structure mode.",
            json!({
                "workspace":workspace,"path":path,"mode":{"type":"string","enum":["metadata","structure","content"]},
                "section":integer,"start_line":integer,"end_line":integer,"offset":offset
            }),
            vec!["path"],
        ),
        spec(
            "files_search",
            "Find file names or matching lines in text files. Literal search, ignoring ASCII case.",
            json!({
                "workspace":workspace,"path":path,"query":string,
                "mode":{"type":"string","enum":["name","content","both"]},"offset":offset,"limit":limit
            }),
            vec!["query"],
        ),
        spec(
            "files_change",
            "Create or write text with content. Edit one unique before to after. Move to a new relative file path. Delete one file or mkdir one folder. Use preview for a diff only.",
            json!({
                "workspace":workspace,"path":path,
                "action":{"type":"string","enum":["create","write","edit","mkdir","move","delete"]},
                "content":string,"before":string,"after":string,"to":path,
                "expected_digest":{"type":"string","description":"Optional SHA-256 from the latest read."},
                "preview":{"type":"boolean"}
            }),
            vec!["action", "path"],
        ),
        spec(
            "artifacts_list",
            "List files produced in the current conversation. Optional workspace filter.",
            json!({
                "workspace":workspace,"offset":offset,"limit":limit
            }),
            vec![],
        ),
        spec(
            "artifacts_open",
            "Ask the user to open a generated file. Only a current artifact can be requested.",
            json!({
                "workspace":workspace,"path":path
            }),
            vec!["path"],
        ),
    ]
}

#[derive(Clone, Copy)]
pub(crate) struct Args<'a>(&'a Value);

impl<'a> Args<'a> {
    pub fn text(self, key: &str) -> Result<&'a str> {
        self.0[key]
            .as_str()
            .ok_or_else(|| format!("Provide {key} as text."))
    }

    pub fn has(self, key: &str) -> bool {
        self.0.get(key).is_some()
    }

    pub fn optional(self, key: &str, fallback: &'a str) -> Result<&'a str> {
        if self.has(key) {
            self.text(key)
        } else {
            Ok(fallback)
        }
    }

    pub fn preview(self) -> bool {
        self.0["preview"] == true
    }

    pub fn number(self, key: &str, fallback: usize) -> usize {
        self.0[key].as_u64().map(|n| n as usize).unwrap_or(fallback)
    }

    fn validated(name: &str, args: &'a Value) -> Result<Self> {
        let spec = tools()
            .into_iter()
            .find(|t| t.name == name)
            .ok_or("Unknown local tool.")?;
        let object = args.as_object().ok_or("Expected a JSON object.")?;
        for (key, value) in object {
            let rule = spec.parameters["properties"]
                .get(key)
                .ok_or("Unexpected argument. Check the tool schema.")?;
            let valid = match rule["type"].as_str() {
                Some("boolean") => value.is_boolean(),
                Some("string") => {
                    value.is_string()
                        && rule["enum"]
                            .as_array()
                            .is_none_or(|choices| choices.contains(value))
                }
                Some("integer") => value.as_u64().is_some_and(|n| {
                    n >= rule["minimum"].as_u64().unwrap_or_default()
                        && n <= rule["maximum"].as_u64().unwrap_or(u32::MAX as u64)
                }),
                _ => false,
            };
            if !valid {
                return Err(format!("Invalid {key}. Check the tool schema."));
            }
        }
        Ok(Self(args))
    }
}

/// Read-only requests return immediately. Every proposed mutation, including
/// one which policy permits without a dialog, is returned unexecuted.
pub fn prepare(workspaces: &[Workspace], name: &str, args: &Value) -> Result<Prepared> {
    let args = Args::validated(name, args)?;
    if name == "files_list" && !args.has("workspace") && !args.has("path") {
        return Ok(Prepared::Done(query::grants(workspaces, args)));
    }
    if name == "artifacts_list" {
        return query::artifacts(workspaces, args).map(Prepared::Done);
    }
    let id = args.optional("workspace", GENERATED)?;
    let ws = workspaces
        .iter()
        .find(|w| w.id() == id && w.is_active())
        .ok_or("No such granted workspace. List granted folders or ask the user to add one.")?;
    let epoch = ws.state().epoch;
    drop(ws.check(epoch)?);
    let response = match name {
        "files_list" => Prepared::Done(query::directory(ws, args)?),
        "files_read" => Prepared::Done(query::read(ws, args)?),
        "files_search" => Prepared::Done(query::search(ws, args, epoch)?),
        "artifacts_open" => Prepared::Done(query::open(ws, args)?),
        "files_change" => {
            let change = changes::propose(ws, args, epoch)?;
            if args.preview() {
                Prepared::Done(Output::json(json!({
                    "preview":true, "workspace":ws.id(), "path":args.text("path")?, "diff":change.diff,
                    "requires_confirmation":change.requires_confirmation,
                })))
            } else {
                Prepared::Change(change)
            }
        }
        _ => return Err(NO_GRANT.into()),
    };
    drop(ws.check(epoch)?);
    Ok(response)
}
