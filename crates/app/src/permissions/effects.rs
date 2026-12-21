//! Conservative effects for registered web tools. Hints describe a site's
//! contract, never prove the behavior of site code. Reject ambiguous shapes
//! for automation. Site-specific validation still runs at invocation time.
use super::Effect;
use serde_json::Value;
use webmcp_protocol::{ToolDescriptor, ToolSource};

#[derive(Default)]
struct Evidence {
    destructive: bool,
    external: bool,
    edit: bool,
    uncertain: bool,
    visited: usize,
}

fn tokens(value: &str) -> Vec<String> {
    let mut text = String::new();
    let mut lower = false;
    for c in value.chars() {
        if lower && c.is_ascii_uppercase() {
            text.push(' ');
        }
        lower = c.is_ascii_lowercase();
        text.push(if c.is_ascii_alphanumeric() {
            c.to_ascii_lowercase()
        } else {
            ' '
        });
    }
    text.split_whitespace().map(str::to_owned).collect()
}

fn destructive(word: &str) -> bool {
    matches!(
        word,
        "delete"
            | "remove"
            | "destroy"
            | "clear"
            | "erase"
            | "purge"
            | "wipe"
            | "truncate"
            | "drop"
            | "reset"
            | "discard"
            | "overwrite"
            | "replace"
            | "revoke"
            | "trash"
            | "undo"
            | "redo"
            | "rollback"
            | "cancel"
            | "uninstall"
            | "detach"
            | "empty"
    )
}

fn external(word: &str) -> bool {
    matches!(
        word,
        "send"
            | "submit"
            | "share"
            | "publish"
            | "post"
            | "email"
            | "invite"
            | "purchase"
            | "pay"
            | "buy"
            | "transfer"
            | "checkout"
            | "charge"
            | "book"
            | "order"
            | "upload"
            | "download"
            | "export"
            | "import"
            | "install"
            | "execute"
            | "grant"
            | "authorize"
            | "connect"
            | "password"
            | "credentials"
            | "webhook"
            | "shell"
    )
}

fn edit(word: &str) -> bool {
    matches!(
        word,
        "add"
            | "create"
            | "update"
            | "edit"
            | "set"
            | "change"
            | "write"
            | "insert"
            | "append"
            | "modify"
            | "apply"
            | "patch"
            | "rename"
            | "select"
            | "move"
            | "draw"
            | "save"
            | "define"
            | "toggle"
            | "control"
            | "reorder"
            | "resize"
            | "duplicate"
            | "increment"
            | "decrement"
            | "color"
            | "rotate"
            | "scale"
            | "animate"
    )
}

impl Evidence {
    fn verb(&mut self, value: &str, discriminator: bool) {
        let words = tokens(value);
        self.destructive |= words.iter().any(|w| destructive(w));
        self.external |= words.iter().any(|w| external(w));
        self.edit |= words.iter().any(|w| edit(w));
        if discriminator {
            let first = words.first().map_or("", String::as_str);
            if matches!(
                first,
                "motion" | "camera" | "lighting" | "timeline" | "frame" | "play" | "pause" | "seek"
            ) {
                self.edit = true;
            } else if !(edit(first)
                || matches!(
                    first,
                    "read"
                        | "get"
                        | "list"
                        | "find"
                        | "search"
                        | "describe"
                        | "inspect"
                        | "view"
                        | "preview"
                        | "query"
                        | "check"
                        | "validate"
                ))
            {
                self.uncertain = true;
            }
        }
    }

    fn scan(&mut self, args: &Value, schema: &Value, depth: usize, patch: bool, field: &str) {
        if depth > 32 || self.visited >= 50_000 {
            self.uncertain = true;
            return;
        }
        self.visited += 1;
        if !matches_type(schema, args) {
            self.uncertain = true;
        }
        if patch && (args.is_null() || args == "" || args.as_array().is_some_and(Vec::is_empty)) {
            self.destructive = true;
        }
        if let Some(array) = args.as_array() {
            for item in array {
                self.scan(item, &schema["items"], depth + 1, patch, "");
            }
        }
        let Some(map) = args.as_object() else { return };
        let properties = &schema["properties"];
        if let Some(required) = schema["required"].as_array() {
            self.uncertain |= required
                .iter()
                .any(|name| !name.as_str().is_some_and(|s| map.contains_key(s)));
        }
        for (key, value) in map {
            let prop = &properties[key];
            if prop.is_null() && schema["additionalProperties"] == false {
                self.uncertain = true;
            }
            let words = tokens(key);
            let name = words.join("");
            match name.as_str() {
                "op" | "operation" | "action" | "method" | "command" | "opcode" | "verb" => {
                    if let Some(s) = value.as_str() {
                        self.verb(s, true);
                    } else {
                        self.uncertain = true;
                    }
                }
                "type" | "kind" | "mode" => {
                    if let Some(s) = value.as_str() {
                        let words = tokens(s);
                        self.destructive |= words.iter().any(|w| destructive(w));
                        self.external |= words.iter().any(|w| external(w));
                    }
                }
                "commands" | "actions" | "operations" | "ops" | "batch" => {
                    // A geometry modifier list describes the shape being edited.
                    // Keep scanning each item below, including nested commands.
                    let modifiers = field == "geometry" && key == "operations";
                    self.uncertain |= value.as_array().is_none_or(|items| {
                        (items.is_empty() && !modifiers)
                            || items.iter().any(|item| {
                                if modifiers
                                    && matches!(
                                        item["kind"].as_str(),
                                        Some(
                                            "bevel"
                                                | "linear"
                                                | "radial"
                                                | "union"
                                                | "subtract"
                                                | "intersect"
                                        )
                                    )
                                {
                                    self.edit = true;
                                    return false;
                                }
                                !["op", "action", "operation", "method", "command", "verb"]
                                    .iter()
                                    .any(|k| item[*k].is_string())
                            })
                    });
                }
                _ => {
                    if *value != false {
                        self.destructive |= words.iter().any(|s| destructive(s));
                        self.external |= words.iter().any(|s| external(s));
                    }
                }
            }
            self.scan(value, prop, depth + 1, patch || name == "patch", key);
        }
    }
}

// Shape checks for effect evidence, not a substitute for application validation.
// Inspect actual discriminator values. An unused alternative in an enum or a
// verb inside a free-form label is not an instruction.
fn matches_type(schema: &Value, value: &Value) -> bool {
    if schema == false
        || schema.get("const").is_some_and(|v| v != value)
        || schema["enum"]
            .as_array()
            .is_some_and(|items| !items.contains(value))
    {
        return false;
    }
    let is = |kind: &str| match kind {
        "object" => value.is_object(),
        "array" => value.is_array(),
        "string" => value.is_string(),
        "null" => value.is_null(),
        "boolean" => value.is_boolean(),
        "number" => value.is_number(),
        // JSON Schema integers include whole numbers serialized as e.g. 3.0.
        "integer" => {
            value.is_u64() || value.is_i64() || value.as_f64().is_some_and(|n| n.fract() == 0.0)
        }
        _ => false,
    };
    match &schema["type"] {
        Value::String(kind) => is(kind),
        Value::Array(types) => types.iter().any(|v| v.as_str().is_some_and(is)),
        Value::Null => true,
        _ => false,
    }
}

/// Preview the registration for the management UI and Canvas bindings.
/// Never use a preview to authorize a call. Even a declared read can carry
/// a delete command, or a batch may combine ordinary edits and a removal.
pub fn declared_effect(tool: &ToolDescriptor) -> Effect {
    let mut clues = Evidence::default();
    clues.verb(&tool.name, false);
    effect(tool, clues)
}

pub fn classify(tool: &ToolDescriptor, args: &Value) -> Effect {
    let mut clues = Evidence::default();
    clues.verb(&tool.name, false);
    clues.uncertain = !args.is_object();
    clues.scan(args, &tool.input_schema, 0, false, "");
    effect(tool, clues)
}

fn effect(tool: &ToolDescriptor, clues: Evidence) -> Effect {
    if tool.annotations.destructive_hint == Some(true) || clues.destructive {
        Effect::Destructive
    } else if tool.source.is_custom() {
        Effect::Mandatory("Runs custom JavaScript")
    } else if tool.auto_submit
        || matches!(tool.source, ToolSource::DeclarativeForm)
        || tool.annotations.open_world_hint == Some(true)
        || clues.external
    {
        Effect::External
    } else if clues.uncertain
        || !tool.input_schema.is_object()
        || (tool.is_read_only() && clues.edit)
    {
        Effect::Uncertain
    } else if tool.is_read_only() {
        Effect::Read
    } else if tool.annotations.read_only_hint == Some(false)
        && (clues.edit || tool.annotations.destructive_hint == Some(false))
    {
        Effect::Edit
    } else {
        Effect::Uncertain
    }
}
