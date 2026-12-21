//! Keep the page's JSON separate from its text rendering until the caller is known.
use base64::{Engine as _, engine::general_purpose::STANDARD};
use rmcp::model::{CallToolResult, ContentBlock};
use serde_json::Value;
use webmcp_protocol::{ToolContentBlock, ToolInvocationResult};

#[derive(Debug)]
pub(super) struct ToolOutput {
    pub text: String,
    structured: Option<Value>,
    image: Option<(String, String)>,
}

impl ToolOutput {
    pub fn structured(value: Value) -> Self {
        Self {
            text: value.to_string(),
            structured: Some(value),
            image: None,
        }
    }

    pub fn plain(text: String) -> Self {
        Self {
            text,
            structured: None,
            image: None,
        }
    }

    pub fn screenshot(text: String, png: Option<String>) -> Self {
        Self {
            image: png.map(|data| ("image/png".to_owned(), data)),
            ..Self::plain(text)
        }
    }

    pub fn rich((text, image): super::RichReply) -> Self {
        Self {
            text,
            image: image.map(|(mime, bytes)| (mime, STANDARD.encode(bytes))),
            structured: None,
        }
    }

    pub fn into_rich(self) -> Result<super::RichReply, String> {
        let image = match self.image {
            Some((mime, encoded)) => Some((
                mime,
                STANDARD.decode(encoded).map_err(|_| "Invalid image data")?,
            )),
            None => None,
        };
        Ok((self.text, image))
    }

    pub fn into_mcp(self) -> CallToolResult {
        let mut content = vec![ContentBlock::text(self.text)];
        if let Some((mime, data)) = self.image {
            content.push(ContentBlock::image(data, mime));
        }
        let mut result = CallToolResult::success(content);
        result.structured_content = self.structured;
        result
    }

    pub fn page(result: ToolInvocationResult, has_schema: bool) -> Result<Self, String> {
        // The JS bridge retains the return value alongside its display blocks.
        // An explicit MCP envelope can have a summary unlike its structured data.
        let mut raw = result.raw_result;
        let mut structured = None;
        let mut envelope = false;
        let mut failed = !result.ok;
        if let Some(Value::Object(obj)) = &mut raw {
            if obj.get("content").is_some_and(Value::is_array)
                && obj.keys().all(|key| {
                    matches!(
                        key.as_str(),
                        "content" | "structuredContent" | "isError" | "_meta" | "resultType"
                    )
                })
            {
                envelope = true;
                failed |= obj.get("isError").and_then(Value::as_bool) == Some(true);
                structured = obj.remove("structuredContent");
            } else if obj.len() == 1 && obj.get("structuredContent").is_some_and(Value::is_object) {
                structured = obj.remove("structuredContent");
            } else if has_schema {
                structured = raw.take();
            }
        }

        // The WebMCP bridge preserves image blocks as JSON. Match them
        // against the original MCP envelope so that ordinary JSON business
        // data, even an object with a "type" field, remains ordinary data.
        let mut content = result.content;
        let mut image = None;
        let canvas = result.tool_name == "canvas_capture" && !has_schema;
        for (index, block) in content.iter_mut().enumerate() {
            let ToolContentBlock::Json { data } = block else {
                continue;
            };
            if data["type"] != "image"
                || !(canvas
                    || (envelope && raw.as_ref().is_some_and(|r| r["content"][index] == *data)))
            {
                continue;
            }
            if failed {
                *block = ToolContentBlock::Text {
                    text: "Image omitted from failed tool result.".into(),
                };
                continue;
            }
            if image.is_some() {
                return Err("Request one image per tool call.".into());
            }
            let mime = data["mimeType"].as_str().unwrap_or_default();
            let encoded = data["data"].as_str().unwrap_or_default();
            let limit = if canvas { 4_000_000 } else { 11_184_812 };
            if encoded.len() > limit
                || !STANDARD.decode(encoded).is_ok_and(|bytes| {
                    bytes.len() <= 8 * 1024 * 1024
                        && match mime {
                            "image/png" => bytes.starts_with(b"\x89PNG\r\n\x1a\n"),
                            "image/jpeg" if !canvas => bytes.starts_with(&[0xff, 0xd8, 0xff]),
                            "image/webp" if !canvas => {
                                bytes.starts_with(b"RIFF") && bytes.get(8..12) == Some(b"WEBP")
                            }
                            _ => false,
                        }
                })
            {
                return Err(
                    "Invalid or oversized tool image. Request a smaller PNG, JPEG or WebP.".into(),
                );
            }
            image = Some((mime.to_owned(), encoded.to_owned()));
            *block = ToolContentBlock::Text {
                text: String::new(),
            };
        }
        if image.is_some() {
            content.retain(|b| !matches!(b, ToolContentBlock::Text { text } if text.is_empty()));
            if content.is_empty() {
                content.push(ToolContentBlock::Text {
                    text: "Image from tool".into(),
                });
            }
        }
        let single_block = content.len() == 1;
        let text = if content.is_empty() {
            result
                .error
                .or_else(|| structured.as_ref().or(raw.as_ref()).map(pretty))
                .unwrap_or_else(|| "OK".into())
        } else {
            content
                .into_iter()
                .map(|block| match block {
                    ToolContentBlock::Text { text } => text,
                    ToolContentBlock::Json { data } => pretty(&data),
                })
                .collect::<Vec<_>>()
                .join("\n")
        };
        if failed {
            return Err(text);
        }
        // A single serialized JSON block can also be the only available value.
        // Never reinterpret ordinary text from a tool with no output schema.
        if has_schema && structured.is_none() && single_block {
            structured = serde_json::from_str(&text).ok();
        }
        if has_schema && !structured.as_ref().is_some_and(Value::is_object) {
            return Err(format!(
                "Tool '{}' declared an output schema but returned no JSON object.",
                result.tool_name
            ));
        }
        Ok(Self {
            text,
            structured,
            image,
        })
    }
}

fn pretty(value: &Value) -> String {
    serde_json::to_string_pretty(value).unwrap_or_else(|_| value.to_string())
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    #[test]
    fn inline_png_keeps_text_metadata_and_supports_file_only_clients() {
        let metadata = json!({"tabId":1,"path":"test.png","bytes":68});
        let data = "iVBORw0KGgoAAAANSUhEUgAAAAEAAAABCAQAAAC1HAwCAAAAC0lEQVR42mP8/x8AAwMCAO+jRZkAAAAASUVORK5CYII=";
        for include in [false, true] {
            let out = ToolOutput::screenshot(metadata.to_string(), include.then(|| data.into()));
            let wire = serde_json::to_value(out.into_mcp()).unwrap();
            assert_eq!(wire["content"][0]["text"], metadata.to_string());
            assert!(wire.get("structuredContent").is_none());
            assert_eq!(
                wire["content"].as_array().unwrap().len(),
                if include { 2 } else { 1 }
            );
            if include {
                assert_eq!(wire["content"][1]["type"], "image");
                assert_eq!(wire["content"][1]["mimeType"], "image/png");
                assert_eq!(wire["content"][1]["data"], data);
            }
        }
    }

    fn page(raw: Option<Value>, text: &str) -> ToolInvocationResult {
        ToolInvocationResult {
            call_id: "one".into(),
            tool_name: "get_parts".into(),
            ok: true,
            content: vec![ToolContentBlock::Text { text: text.into() }],
            raw_result: raw,
            error: None,
            duration_ms: 0,
        }
    }

    #[test]
    fn canvas_capture_delivers_png_without_base64_in_text() {
        let png = "iVBORw0KGgoAAAANSUhEUgAAAAEAAAABCAQAAAC1HAwCAAAAC0lEQVR42mP8/x8AAwMCAO+jRZkAAAAASUVORK5CYII=";
        let mut result = page(None, "viewport");
        result.tool_name = "canvas_capture".into();
        result.content.push(ToolContentBlock::Json {
            data: json!({"type":"image","mimeType":"image/png","data":png}),
        });
        let wire =
            serde_json::to_value(ToolOutput::page(result, false).unwrap().into_mcp()).unwrap();
        assert_eq!(wire["content"][0]["text"], "viewport");
        assert_eq!(wire["content"][1]["type"], "image");
        assert_eq!(wire["content"][1]["data"], png);
    }

    #[test]
    fn image_requires_an_explicit_envelope_and_never_appears_in_prompt_text() {
        let png = "iVBORw0KGgoAAAANSUhEUgAAAAEAAAABCAQAAAC1HAwCAAAAC0lEQVR42mP8/x8AAwMCAO+jRZkAAAAASUVORK5CYII=";
        let block = json!({"type":"image","mimeType":"image/png","data":png});
        let mut result = page(Some(json!({"content":[block]})), "");
        result.content = vec![ToolContentBlock::Json {
            data: block.clone(),
        }];
        let (text, image) = ToolOutput::page(result.clone(), false)
            .unwrap()
            .into_rich()
            .unwrap();
        assert!(!text.contains(png));
        assert_eq!(image.unwrap().1, STANDARD.decode(png).unwrap());
        result.raw_result = Some(block);
        assert!(ToolOutput::page(result, false).unwrap().image.is_none());
    }

    #[test]
    fn keeps_the_page_object_and_the_original_display_text() {
        let data = json!({"content":["user data"],"parts":[{"id":"bell","active":false,"time":null}],"nextOffset":0});
        let out = ToolOutput::page(page(Some(data.clone()), "One part"), true).unwrap();
        assert_eq!(out.text, "One part");
        let wire = serde_json::to_value(out.into_mcp()).unwrap();
        assert_eq!(wire["structuredContent"], data);
        assert_eq!(wire["content"][0]["text"], "One part");
    }

    #[test]
    fn explicit_structured_content_is_not_wrapped_twice() {
        let data = json!({"families":[],"total":0});
        let envelope =
            json!({"content":[{"type":"text","text":"No matches"}],"structuredContent":data});
        for has_schema in [true, false] {
            let out =
                ToolOutput::page(page(Some(envelope.clone()), "No matches"), has_schema).unwrap();
            assert_eq!(out.text, "No matches");
            assert_eq!(out.into_mcp().structured_content, Some(data.clone()));
        }
    }

    #[test]
    fn accepts_one_object_block_when_no_raw_object_is_available() {
        let data = json!({"ok":true,"nested":[1,2,null]});
        let mut res = page(None, &data.to_string());
        assert_eq!(
            ToolOutput::page(res.clone(), true).unwrap().structured,
            Some(data.clone())
        );
        res.content = vec![ToolContentBlock::Json { data: data.clone() }];
        assert_eq!(
            ToolOutput::page(res.clone(), true).unwrap().structured,
            Some(data.clone())
        );
        res.content.clear();
        res.raw_result = Some(data.clone());
        let out = ToolOutput::page(res, true).unwrap();
        assert_eq!(serde_json::from_str::<Value>(&out.text).unwrap(), data);
        assert_eq!(out.structured, Some(data));
    }

    #[test]
    fn text_only_tools_and_builtins_keep_their_original_output() {
        let t = r#"{"literal":true}"#;
        for out in [
            ToolOutput::plain(t.into()),
            ToolOutput::page(page(Some(json!({"literal":true})), t), false).unwrap(),
        ] {
            assert_eq!(out.text, t);
            let wire = serde_json::to_value(out.into_mcp()).unwrap();
            assert!(wire.get("structuredContent").is_none());
        }
    }

    #[test]
    fn malformed_success_is_an_error_and_real_errors_keep_their_message() {
        for text in ["not JSON", "null", "[]"] {
            let err = ToolOutput::page(page(None, text), true).unwrap_err();
            assert!(err.contains("get_parts"));
        }
        let mut failure = page(None, "access revoked");
        failure.ok = false;
        assert_eq!(
            ToolOutput::page(failure, true).unwrap_err(),
            "access revoked"
        );
        let envelope = json!({"content":[{"type":"text","text":"denied"}],"isError":true});
        assert_eq!(
            ToolOutput::page(page(Some(envelope), "denied"), true).unwrap_err(),
            "denied"
        );
        let domain_error = json!({"error":"NO_PART","message":"Choose a part."});
        assert_eq!(
            ToolOutput::page(page(Some(domain_error.clone()), "Choose a part."), true)
                .unwrap()
                .structured,
            Some(domain_error)
        );
    }
}
