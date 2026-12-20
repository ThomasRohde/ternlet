use std::path::{Path, PathBuf};

use anyhow::Result;
use chrono::{DateTime, Utc};
use serde::Serialize;
use webmcp_protocol::{ToolDescriptor, ToolSource, TraceEvent};

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct ConformanceFinding {
    pub severity: String, // "PASS" | "WARN"
    pub tool_name: String,
    pub message: String,
}

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct WebMcpReport {
    pub generated_at: DateTime<Utc>,
    pub page_title: String,
    pub page_url: String,
    pub page_origin: String,
    pub native_document_model_context: bool,
    pub native_navigator_model_context: bool,
    pub native_webmcp_flag_active: bool,
    pub total_tools: usize,
    pub imperative_document_count: usize,
    pub imperative_legacy_count: usize,
    pub declarative_form_count: usize,
    pub findings: Vec<ConformanceFinding>,
    pub tools: Vec<ToolDescriptor>,
    pub traces: Vec<TraceEvent>,
}

// The live inspector needs counts. Only an explicit export should own a
// snapshot of the descriptors, trace events and their potentially large results.
fn check_tool(tool: &ToolDescriptor, mut finding: impl FnMut(&'static str, &str)) {
    if tool.source == ToolSource::ImperativeNavigatorLegacy {
        finding("WARN", "Registered via deprecated navigator.modelContext; migrate to document.modelContext.registerTool(..., { signal }).");
    }
    if tool.description.trim().is_empty() {
        finding("WARN", "Missing natural-language tool description (agents rely on description for selection).");
    } else {
        finding("PASS", "Has non-empty description.");
    }
    if tool.input_schema.get("type").and_then(|v| v.as_str()) != Some("object") {
        finding("WARN", "inputSchema should declare \"type\": \"object\".");
    }
    if tool.annotations.read_only_hint.is_none() {
        finding("WARN", "annotations.readOnlyHint is unset; declare true/false so browsers can apply safe HITL defaults.");
    }
    if tool.source == ToolSource::DeclarativeForm
        && let Some(props) = tool.input_schema.get("properties").and_then(|p| p.as_object())
    {
        let missing: Vec<_> = props
            .iter()
            .filter(|(_, v)| {
                v.get("description")
                    .and_then(|d| d.as_str())
                    .is_none_or(|s| s.trim().is_empty())
            })
            .map(|(k, _)| k.as_str())
            .collect();
        if !missing.is_empty() {
            finding("WARN", &format!(
                "Declarative form fields missing label/toolparamdescription: {}",
                missing.join(", ")
            ));
        }
    }
}

impl WebMcpReport {
    pub fn summary(tools: &[ToolDescriptor]) -> (usize, usize) {
        let (mut pass, mut warn) = (0, 0);
        for tool in tools {
            check_tool(tool, |severity, _| match severity {
                "PASS" => pass += 1,
                "WARN" => warn += 1,
                _ => {}
            });
        }
        (pass, warn)
    }

    #[allow(clippy::too_many_arguments)]
    pub fn build(
        page_title: String,
        page_url: String,
        page_origin: String,
        native_document_model_context: bool,
        native_navigator_model_context: bool,
        native_webmcp_flag_active: bool,
        tools: Vec<ToolDescriptor>,
        traces: Vec<TraceEvent>,
    ) -> Self {
        let mut imperative_document_count = 0;
        let mut imperative_legacy_count = 0;
        let mut declarative_form_count = 0;
        let mut findings = Vec::new();

        for tool in &tools {
            match tool.source {
                ToolSource::ImperativeDocument => imperative_document_count += 1,
                ToolSource::ImperativeNavigatorLegacy => imperative_legacy_count += 1,
                ToolSource::DeclarativeForm => declarative_form_count += 1,
                ToolSource::NativeCdp | ToolSource::CustomCached => {}
            }
            check_tool(tool, |severity, message| {
                findings.push(ConformanceFinding {
                    severity: severity.to_owned(),
                    tool_name: tool.name.clone(),
                    message: message.to_owned(),
                });
            });
        }

        Self {
            generated_at: Utc::now(),
            page_title,
            page_url,
            page_origin,
            native_document_model_context,
            native_navigator_model_context,
            native_webmcp_flag_active,
            total_tools: tools.len(),
            imperative_document_count,
            imperative_legacy_count,
            declarative_form_count,
            findings,
            tools,
            traces,
        }
    }

    pub fn to_markdown(&self) -> String {
        let warn_count = self.findings.iter().filter(|f| f.severity == "WARN").count();
        let pass_count = self.findings.iter().filter(|f| f.severity == "PASS").count();

        let mut md = String::new();
        md.push_str("# WebMCP Conformance & Trace Report\n\n");
        md.push_str(&format!(
            "- **Generated:** `{}`\n\
             - **Page Title:** {}\n\
             - **URL:** `{}`\n\
             - **Origin:** `{}`\n\
             - **Chromium `--enable-features=WebMCPTesting`:** `{}`\n\
             - **Native `document.modelContext` detected:** `{}`\n\
             - **Native `navigator.modelContext` detected:** `{}`\n\n",
            self.generated_at.to_rfc3339(),
            self.page_title,
            self.page_url,
            self.page_origin,
            self.native_webmcp_flag_active,
            self.native_document_model_context,
            self.native_navigator_model_context
        ));

        md.push_str("## Summary\n\n");
        md.push_str(&format!(
            "| Metric | Count |\n|---|---|\n\
             | Total WebMCP Tools | {} |\n\
             | Imperative (`document.modelContext`) | {} |\n\
             | Imperative Legacy (`navigator.modelContext`) | {} |\n\
             | Declarative HTML (`<form toolname>`) | {} |\n\
             | Checks Passed | {} |\n\
             | Warnings | {} |\n\n",
            self.total_tools,
            self.imperative_document_count,
            self.imperative_legacy_count,
            self.declarative_form_count,
            pass_count,
            warn_count
        ));

        md.push_str("## Discovered Tools\n\n");
        if self.tools.is_empty() {
            md.push_str("_No WebMCP tools discovered on this page._\n\n");
        } else {
            for t in &self.tools {
                md.push_str(&format!(
                    "### `{}` ({})\n\n",
                    t.name,
                    t.source.badge_label()
                ));
                if !t.description.is_empty() {
                    md.push_str(&format!("{}\n\n", t.description));
                }
                md.push_str(&format!(
                    "- `readOnlyHint`: `{:?}` | `autoSubmit`: `{}`\n\n",
                    t.annotations.read_only_hint, t.auto_submit
                ));
                let schema_pretty = serde_json::to_string_pretty(&t.input_schema)
                    .unwrap_or_else(|_| "{}".to_string());
                md.push_str("```json\n");
                md.push_str(&schema_pretty);
                md.push_str("\n```\n\n");
            }
        }

        md.push_str("## Conformance Findings\n\n");
        if self.findings.is_empty() {
            md.push_str("_No findings recorded._\n\n");
        } else {
            for f in &self.findings {
                md.push_str(&format!(
                    "- **[{}]** `{}` — {}\n",
                    f.severity, f.tool_name, f.message
                ));
            }
            md.push('\n');
        }

        md.push_str("## Protocol Trace Log\n\n");
        if self.traces.is_empty() {
            md.push_str("_No trace events recorded._\n");
        } else {
            for ev in &self.traces {
                md.push_str(&format!(
                    "- `{}` `[{}]` ({}) {}\n",
                    ev.timestamp.format("%H:%M:%S"),
                    ev.kind.label(),
                    ev.tab_id,
                    ev.summary
                ));
            }
        }

        md
    }

    pub fn save_markdown(&self, dir: &Path) -> Result<PathBuf> {
        std::fs::create_dir_all(dir)?;
        let ts = self.generated_at.format("%Y%m%d-%H%M%S");
        let path = dir.join(format!("webmcp-report-{ts}.md"));
        std::fs::write(&path, self.to_markdown())?;
        Ok(path)
    }

    pub fn save_json(&self, dir: &Path) -> Result<PathBuf> {
        std::fs::create_dir_all(dir)?;
        let ts = self.generated_at.format("%Y%m%d-%H%M%S");
        let path = dir.join(format!("webmcp-report-{ts}.json"));
        let json = serde_json::to_string_pretty(self)?;
        std::fs::write(&path, json)?;
        Ok(path)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use webmcp_protocol::ToolAnnotations;

    #[test]
    fn report_detects_legacy_and_missing_annotations() {
        let tools = vec![
            ToolDescriptor {
                registration_id: String::new(),
                name: "good_tool".into(),
                description: "Well-formed tool".into(),
                input_schema: serde_json::json!({ "type": "object", "properties": {} }),
                output_schema: None,
                annotations: ToolAnnotations {
                    read_only_hint: Some(true),
                    ..Default::default()
                },
                source: ToolSource::ImperativeDocument,
                auto_submit: false,
                origin: "https://demo.test".into(),
            },
            ToolDescriptor {
                registration_id: String::new(),
                name: "legacy_tool".into(),
                description: "".into(),
                input_schema: serde_json::json!({ "type": "object", "properties": {} }),
                output_schema: None,
                annotations: ToolAnnotations::default(),
                source: ToolSource::ImperativeNavigatorLegacy,
                auto_submit: false,
                origin: "https://demo.test".into(),
            },
        ];

        let report = WebMcpReport::build(
            "Demo".into(),
            "https://demo.test/".into(),
            "https://demo.test".into(),
            false,
            false,
            false,
            tools,
            Vec::new(),
        );
        assert_eq!(report.total_tools, 2);
        let counts = WebMcpReport::summary(&report.tools);
        assert_eq!(counts, (1, 3));
        assert_eq!(counts.0 + counts.1, report.findings.len());
        assert_eq!(WebMcpReport::summary(&[]), (0, 0));
        assert_eq!(report.imperative_document_count, 1);
        assert_eq!(report.imperative_legacy_count, 1);
        let md = report.to_markdown();
        assert!(md.contains("good_tool"));
        assert!(md.contains("deprecated navigator.modelContext"));
        assert!(md.contains("Missing natural-language tool description"));
    }
}
