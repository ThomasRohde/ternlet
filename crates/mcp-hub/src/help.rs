//! Private, read-only Help. The desktop reader, direct model calls and MCP
//! transports all consult the same handbook embedded in this release.
use super::*;
use serde_json::json;

pub const GUIDANCE: &str = "For questions about Ternlet itself use ternlet_help_search and ternlet_help_read when available. Cite the returned ternlet://help links, and distinguish documented behavior from the user's current settings.";

const SEARCH: &str = "ternlet_help_search";
const READ: &str = "ternlet_help_read";
const QUERY_MAX: usize = 512;
const ARTICLE_MAX: usize = 256;
const CONTENT_MAX: usize = 16_000;

pub(super) fn tools() -> Vec<Tool> {
    [
        (SEARCH, "query", QUERY_MAX, "Find instructions in the installed Ternlet handbook. Use first for questions about Ternlet. Returns ranked article IDs, excerpts and links. Reads no tabs or settings."),
        (READ, "article", ARTICLE_MAX, "Read an installed Ternlet Help article by ID or ternlet://help URL returned by ternlet_help_search. Cite its canonical URL in the answer."),
    ]
    .into_iter()
    .map(|(name, key, max, description)| {
        let mut annotations = ToolAnnotations::default();
        annotations.read_only_hint = Some(true);
        annotations.destructive_hint = Some(false);
        annotations.idempotent_hint = Some(true);
        annotations.open_world_hint = Some(false);
        let mut tool = Tool::default();
        tool.name = Cow::Borrowed(name);
        tool.description = Some(Cow::Borrowed(description));
        tool.annotations = Some(annotations);
        tool.input_schema = Arc::new(value_to_json_object(json!({
            "type":"object", "additionalProperties":false,
            "properties":{(key):{"type":"string","minLength":1,"maxLength":max}},
            "required":[key]
        })));
        tool
    })
    .collect()
}

fn argument<'a>(args: &'a Value, key: &str, max: usize) -> Result<&'a str, String> {
    args.as_object()
        .filter(|o| o.len() == 1)
        .and_then(|o| o.get(key))
        .and_then(Value::as_str)
        .filter(|s| s.chars().take(max + 1).count() <= max)
        .map(str::trim)
        .filter(|s| !s.is_empty())
        .ok_or_else(|| format!("Provide just '{key}', a nonempty string up to {max} characters."))
}

pub(super) fn execute(
    shared: &turn::Call<'_>,
    name: &str,
    args: Value,
) -> Result<ToolOutput, String> {
    if shared.agent.is_none() || !(shared.help_only || shared.browser_enabled()) {
        return Err("Ternlet Help is unavailable on this connection.".into());
    }
    let mut response = match name {
        SEARCH => ternlet_help::search(argument(&args, "query", QUERY_MAX)?),
        READ => ternlet_help::read(argument(&args, "article", ARTICLE_MAX)?),
        _ => {
            return Err(
                "Only ternlet_help_search and ternlet_help_read are available in Ask Ternlet."
                    .into(),
            );
        }
    };
    if response.get("error").is_some() {
        return Err("Article not found. Use an ID returned by ternlet_help_search.".into());
    }
    if let Some(content) = response["content"].as_str()
        && let Some((end, _)) = content.char_indices().nth(CONTENT_MAX)
    {
        response["content"] = Value::String(content[..end].to_owned());
        response["truncated"] = Value::Bool(true);
    }
    Ok(ToolOutput::structured(response))
}

#[test]
fn read_only_tools_with_matching_strict_schemas() {
    for (tool, key) in tools().iter().zip(["query", "article"]) {
        assert_eq!(
            tool.annotations.as_ref().unwrap().read_only_hint,
            Some(true)
        );
        assert_eq!(tool.input_schema["required"][0], key);
        assert_eq!(tool.input_schema["properties"][key]["type"], "string");
        assert_eq!(tool.input_schema["additionalProperties"], false);
    }
    let value = json!({"query":"permissions"});
    let result = ToolOutput::structured(value.clone()).into_mcp();
    assert_eq!(result.structured_content.as_ref(), Some(&value));
}
