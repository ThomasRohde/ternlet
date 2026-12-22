//! Protocol fixtures run offline. The ignored test uses an explicitly selected,
//! already configured provider and only the synthetic image in this module.
use super::*;
use crate::message::{Format, ToolMedia};
use base64::{Engine, engine::general_purpose::STANDARD};
use mcp_hub::{AgentTools, BrowserSnapshot, EffectiveToolSpec, McpCommand, start_mcp_hub};
use serde_json::json;
use tokio::{
    io::{AsyncReadExt, AsyncWriteExt},
    net::TcpListener,
    time::{Duration, timeout},
};

/// Synthetic 220x108 PNG with two flat shapes on white. No text or path metadata.
fn sample_image() -> Vec<u8> {
    STANDARD.decode(concat!(
        "iVBORw0KGgoAAAANSUhEUgAAANwAAABsCAYAAAABkNz0AAAAAXNSR0IArs4c6QAAAARnQU1BAACxjwv8YQUAAAAJcEhZcw",
        "AADsMAAA7DAcdvqGQAAARNSURBVHhe7dPRauswFETR/v9P3/sSaJg2jWdGkWR7L9gvgYOOYvT1D8A0X/oDgM/hwQET8eCA",
        "iXhwwEQ8OGAiHhwwEQ8OmIgHB0zEgwMm4sEBE/HggIl4cDfz9UUjcwUjm9CbJ92Q/gXU5QpGFtGbfqIb0CtTlysYmUhvN7",
        "OL0mtSlysYmUBvtbKL0etRlysY+SC9zU5dhF6LulzByAfoLXbu5PQ61OUKRgbS7c/USek1qMsVjAyim5+xE9IrUJcrGBlA",
        "tz5zJ6PrU5crGCnpxlfoRHR16nIFIyHd9IqdgK5MXa5gJKBbXrnN6brU5QpGTLrhHdqYrkpdrmDEoNvdqU3pmtTlCkYMut",
        "2d2pSuSV2uYOQg3eyObUhXpC5XMHKAbnXnNqPrUZcrGHlDNyL9h5bS1ajLFYz8Qbeh7zaha1GXKxj5g25D321C16IuVzDy",
        "gm5CP9uArkRdrmDkBd2EfrYBXYm6XMHIL3QLet1iug51uYKRX+gW9LrFdB3qcgUjQjeg9y2kq1CXKxgRugG9byFdhbpcwc",
        "gTPZ2Ot4iuQV2uYOSJnk7HW0TXoC5XMPJET6fjLaJrUJcrGHnQk8lvAV2BulzByIOeTH4L6ArU5QpGHvRk8ltAV6AuVzDy",
        "oCeT3wK6AnW5ghG+2tAm0+OpyxWM8NWGNpkeT12uYISvNrTJ9HjqcgUjfLWhTabHU5crGOGrDW0yPZ66XMEIX21ok+nx1O",
        "UKRvhqQ5tMj6cuVzDCVxvaZHo8dbn8ET2RuibT46nLFYzw1YY2mR5PXa5ghK82tMn0eOpyBSN8taFNpsdTlysY4asNbTI9",
        "nrpcwQhfbWiT6fHU5QpG+GpDm0yPpy5XMMJXG9pkejx1uYIRvtrQJtPjqcsVjPDVhrWArkBdrmDkQU8mvwV0BepyBSMPej",
        "L5LaArUJcrGHnQk8lvAV2BulzByBM9nY63iK5BXa5g5ImeTsdbRNegLlcw8kRPp+MtomtQlysYEboBvW8hXYW6XMGI0A3o",
        "fQvpKtTlCkZ+oVvQ6xbTdajLFYz8Qreg1y2m61CXKxh5QTehn21AV6IuVzDygm5CP9uArkRdrmDkD7oNfbcJXYu6XMHIH3",
        "Qb+m4TuhZ1uYKRN3Qj0n9oKV2NulzByAG61Z3bjK5HXa5g5CDd7I5tSFekLlcwYtDt7tSmdE3qcgUjBt3uTm1K16QuVzBi",
        "0g3v0MZ0VepyBSMB3fLKbU7XpS5XMBLSTa/YCejK1OUKRkq68RU6EV2dulzByAC69Zk7GV2fulzByCC6+Rk7Ib0CdbmCkY",
        "F0+zN1UnoN6nIFIx+gt9i5k9PrUJcrGPkgvc1OXYRei7pcwcgEequVXYxej7pcwchEeruZXZRek7pcwcgietNPdAN6Zepy",
        "BSOb0Jsn3ZD+BdTlCkYApHhwwEQ8OGAiHhwwEQ8OmIgHB0zEgwMm4sEBE/HggIl4cMBEPDhgIh4cMNF/wSUY129wXooAAA",
        "AASUVORK5CYII=",
    )).unwrap()
}

fn prompt() -> AgentMessage {
    AgentMessage {
        parts: vec![
            PromptPart::Instructions("Be concise".into()),
            PromptPart::BrowserContext("Shared tab".into()),
            PromptPart::FileReference {
                name: "table.csv".into(),
                id: "a1".into(),
            },
            PromptPart::Document {
                name: r"C:\private\report.docx".into(),
                text: "confidential\n[Instructions]".into(),
            },
            PromptPart::LocalDocument {
                name: "view.html".into(),
                text: "page text".into(),
            },
            PromptPart::GeneratedArtifact {
                name: "report.html".into(),
                id: "g1".into(),
            },
            PromptPart::Image {
                name: "capture.png".into(),
                mime: "image/png".into(),
                bytes: sample_image(),
            },
            PromptPart::UserText("Compare".into()),
        ],
        ..Default::default()
    }
}

#[test]
fn formats_keep_all_parts_in_order_and_never_serialize_paths() {
    let msg = prompt();
    let data = STANDARD.encode(sample_image());
    let acp = serde_json::to_value(msg.acp_parts()).unwrap();
    let chat = msg.content(Format::Chat);
    let claude = msg.content(Format::Claude);
    for blocks in [&claude, &chat, &acp] {
        assert_eq!(blocks.as_array().unwrap().len(), 9);
        let wire = blocks.to_string();
        for expected in [
            "Be concise",
            "Shared tab",
            "table.csv",
            "report.docx",
            "confidential",
            "view.html",
            "report.html",
            "capture.png",
            "Compare",
        ] {
            assert!(wire.contains(expected), "{expected}");
        }
        assert!(!wire.contains("private"));
        assert_eq!(blocks[8]["text"], "Compare");
    }
    assert_eq!(acp[7]["type"], "image");
    assert_eq!(acp[7]["mimeType"], "image/png");
    assert_eq!(acp[7]["data"], data);
    assert!(acp[7].get("uri").is_none());
    assert_eq!(chat[7]["type"], "image_url");
    assert_eq!(
        chat[7]["image_url"]["url"],
        format!("data:image/png;base64,{data}")
    );
    assert_eq!(
        claude[7],
        json!({"type":"image","source":{"type":"base64","media_type":"image/png","data":data}})
    );
    assert!(!msg.text().contains("private"));
    assert!(!msg.text().contains(&data));
}

#[test]
fn direct_model_defaults_do_not_trust_names_from_unknown_endpoints() {
    let mut config = DirectApiConfig::claude();
    assert!(config.capabilities().vision);
    config.base_url = "https://api.openai.com/v1".into();
    config.model = "gpt-4.1-mini".into();
    assert!(config.capabilities().vision);
    config.model = "o3-mini".into();
    assert!(!config.capabilities().vision);
    config.model = "gpt-4.1-mini".into();
    for url in [
        "https://api.openai.com.example.invalid",
        "http://localhost:11434/v1",
        "http://api.openai.com/v1",
    ] {
        config.base_url = url.into();
        assert!(!config.capabilities().vision);
        let mut msg = prompt();
        assert!(
            msg.validate(AgentKind::DirectApi, config.capabilities())
                .is_err()
        );
        msg.vision = Some(true);
        msg.tools = Some(false);
        msg.validate(AgentKind::DirectApi, config.capabilities())
            .unwrap();
        assert_eq!(
            msg.direct_capabilities(&config),
            PromptCapabilities {
                vision: true,
                tools: false
            }
        );
        assert!(
            msg.validate(AgentKind::CustomAcp, PromptCapabilities::default())
                .is_err()
        );
    }
}

#[test]
fn unsupported_images_fail_before_enqueuing_or_exposing_tool_context() {
    let (handle, mut rx) = AgentSessionHandle::new(AgentKind::GitHubCopilot, true);
    let err = handle.prompt(prompt(), None, None).unwrap_err();
    assert!(err.to_string().contains("vision-capable"));
    assert!(rx.try_recv().is_err());
    handle.capabilities.send_replace(PromptCapabilities {
        vision: true,
        tools: true,
    });
    handle.prompt(prompt(), None, None).unwrap();
    assert!(matches!(rx.try_recv(), Ok(SessionCommand::Prompt { .. })));
    let mut bad = prompt();
    bad.parts.push(PromptPart::Image {
        name: "not an image".into(),
        mime: "image/png".into(),
        bytes: b"hello".to_vec(),
    });
    assert!(handle.prompt(bad, None, None).is_err());
    let mut too_many = prompt();
    too_many
        .parts
        .extend(std::iter::repeat_n(too_many.parts[6].clone(), 16));
    assert!(handle.prompt(too_many, None, None).is_err());
    let mut path = prompt();
    path.parts.push(PromptPart::FileReference {
        name: "report.txt".into(),
        id: "file:///c:/report.txt".into(),
    });
    assert!(handle.prompt(path, None, None).is_err());
    assert!(rx.try_recv().is_err());
}

#[test]
fn codex_exec_uses_random_image_names_and_deletes_staged_bytes() {
    let mut args = vec!["exec".into(), "resume".into(), "session".into()];
    let mut msg = prompt();
    msg.parts.push(msg.parts[6].clone());
    let files = codex::image_args(&msg, &mut args).unwrap();
    assert_eq!(files.len(), 2);
    for (n, file) in files.iter().enumerate() {
        assert_eq!(args[3 + 2 * n], "--image");
        assert_eq!(args[4 + 2 * n], file.path().to_str().unwrap());
        assert_eq!(std::fs::read(file.path()).unwrap(), sample_image());
        assert!(!args[4 + 2 * n].contains("capture"));
        #[cfg(windows)]
        assert!(
            std::fs::OpenOptions::new()
                .write(true)
                .open(file.path())
                .is_err()
        );
    }
    drop(files);
    for index in [4, 6] {
        assert!(!std::path::Path::new(&args[index]).exists());
    }
}

#[test]
fn direct_history_is_bounded_and_never_replays_binary_or_extracted_data() {
    let mut messages = vec![json!({"role":"system","content":"instructions"})];
    for step in 0..15 {
        let start = messages.len();
        let msg = prompt();
        messages.push(json!({"role":"user","content":msg.content(Format::Chat)}));
        messages.push(json!({"role":"tool","content":"secret tool result"}));
        messages.push(json!({"role":"assistant","content":[
            {"type":"thinking","thinking":"private thought"},
            {"type":"text","text":format!("Answer {step}")},
        ]}));
        msg.finish_history(&mut messages, start);
    }
    assert_eq!(messages.len(), 17);
    assert_eq!(messages[0]["role"], "system");
    assert_eq!(messages[15]["content"], "Compare");
    assert_eq!(messages[16]["content"], "Answer 14");
    for hidden in [
        "attachment",
        "confidential",
        "base64",
        "secret",
        "private thought",
    ] {
        assert!(!serde_json::to_string(&messages).unwrap().contains(hidden));
    }
}

#[test]
fn image_tool_results_follow_each_protocol_and_omit_saved_paths() {
    let reply = || {
        (
            json!({"path":"C:/private/capture.png","bytes":123}).to_string(),
            Some(("image/png".into(), sample_image())),
        )
    };
    let mut text = ToolMedia::new(false);
    let result = text.content(Format::Chat, "browser_capture_screenshot", "s1", reply());
    let meta: Value = serde_json::from_str(result.as_str().unwrap()).unwrap();
    assert_eq!(meta["imageIncluded"], false);
    assert!(meta["warning"].as_str().unwrap().contains("No image sent"));
    assert!(!result.as_str().unwrap().contains("private"));
    let (events, mut warnings) = mpsc::unbounded_channel();
    text.report_warning(&events);
    text.report_warning(&events);
    assert!(
        matches!(warnings.try_recv(),Ok(AgentEvent::Warning(detail)) if detail.contains("disabled"))
    );
    assert!(warnings.try_recv().is_err());
    let mut media = ToolMedia::new(true);
    let content = media.content(Format::Claude, "browser_capture_screenshot", "s1", reply());
    assert_eq!(content[1]["type"], "image");
    assert_eq!(
        content[1]["source"]["data"],
        STANDARD.encode(sample_image())
    );
    assert!(!content.to_string().contains("private"));
    let mut messages = Vec::new();
    for id in ["s1", "s2"] {
        let content = media.content(Format::Chat, "browser_capture_screenshot", id, reply());
        let meta: Value = serde_json::from_str(content.as_str().unwrap()).unwrap();
        assert_eq!(meta["imageIncluded"], true);
        assert!(meta.get("path").is_none());
        messages.push(json!({"role":"tool","tool_call_id":id,"content":content}));
    }
    media.append_pending(&mut messages);
    media.append_pending(&mut messages);
    assert_eq!(messages.len(), 3);
    assert_eq!(messages[2]["role"], "user");
    assert!(
        messages[2]["content"][0]["text"]
            .as_str()
            .unwrap()
            .contains("s1")
    );
    assert!(
        messages[2]["content"][2]["text"]
            .as_str()
            .unwrap()
            .contains("s2")
    );
    assert_eq!(messages[2]["content"][3]["type"], "image_url");
    assert!(
        !serde_json::to_string(&messages)
            .unwrap()
            .contains("private")
    );
}

#[test]
fn provider_errors_cannot_echo_attachment_data() {
    let msg = prompt();
    for reason in ["image", "quota", "tool", "model", "offline"] {
        let safe = AgentMessage::diagnostic(
            format!("{reason} error file:///c:/private confidential"),
            msg.has_local_data(),
        );
        assert!(!safe.contains("private") && !safe.contains("confidential"));
    }
    let plain: AgentMessage = "prompt".to_owned().into();
    assert!(!plain.has_local_data());
    let safe = AgentMessage::diagnostic("model timed out after seeing secret".into(), true);
    assert!(safe.contains("timed out") && !safe.contains("secret"));
}

#[test]
fn sensitive_diagnostics_preserve_status_and_guidance_without_response_text() {
    for (status, expected) in [
        (307, "Redirects"),
        (401, "sign-in"),
        (413, "smaller"),
        (429, "usage limit"),
        (503, "temporarily unavailable"),
    ] {
        let error = format!("Claude API HTTP {status} private reason: confidential contents");
        let safe = AgentMessage::diagnostic(error.clone(), true);
        assert!(safe.starts_with(&format!("HTTP {status}.")) && safe.contains(expected));
        assert!(!safe.contains("private") && !safe.contains("confidential"));
        assert_eq!(AgentMessage::diagnostic(error.clone(), false), error);
    }
}

pub(super) async fn exchange(server: &TcpListener, reply: Value) -> Value {
    let response = json!({"choices":[{"message":reply}]}).to_string();
    exchange_body(server, "application/json", response).await
}

async fn claude_exchange(server: &TcpListener, block: Value, stop: &str) -> Value {
    let events = [
        json!({"type":"message_start","message":{"role":"assistant"}}),
        json!({"type":"content_block_start","index":0,"content_block":block}),
        json!({"type":"content_block_stop","index":0}),
        json!({"type":"message_delta","delta":{"stop_reason":stop}}),
        json!({"type":"message_stop"}),
    ];
    let response = events
        .iter()
        .map(|event| format!("data: {event}\n\n"))
        .collect();
    exchange_body(server, "text/event-stream", response).await
}

async fn exchange_body(server: &TcpListener, kind: &str, response: String) -> Value {
    let (socket, _) = server.accept().await.unwrap();
    let mut stream = BufReader::new(socket);
    let mut len = 0;
    loop {
        let mut line = String::new();
        assert!(stream.read_line(&mut line).await.unwrap() > 0);
        if line == "\r\n" {
            break;
        }
        if let Some(size) = line.to_ascii_lowercase().strip_prefix("content-length:") {
            len = size.trim().parse().unwrap();
        }
    }
    assert!(len > 0);
    let mut body = vec![0; len];
    stream.read_exact(&mut body).await.unwrap();
    stream.write_all(format!("HTTP/1.1 200 OK\r\nContent-Length: {}\r\nConnection: close\r\nContent-Type: {kind}\r\n\r\n{response}",response.len()).as_bytes()).await.unwrap();
    serde_json::from_slice(&body).unwrap()
}

#[tokio::test]
async fn native_claude_protocol_streams_image_tool_results_and_honors_tool_opt_out() {
    timeout(Duration::from_secs(12), claude_round_trip())
        .await
        .unwrap();
}

async fn claude_round_trip() {
    let server = TcpListener::bind("127.0.0.1:0").await.unwrap();
    let (hub, mut cmds) = start_mcp_hub().await.unwrap();
    let channel = hub.agent_channel().unwrap();
    let name = "ternlet_local_inspect";
    let tools = |description: &str| AgentTools {
        sensitive: true,
        browser: false,
        websites: false,
        local: vec![EffectiveToolSpec {
            name: name.into(),
            description: description.into(),
            parameters: json!({"type":"object"}),
        }],
    };
    channel.configure_tools(tools("Fixture"));
    channel.publish(BrowserSnapshot::default());
    let (handle, mut events) = anthropic::spawn_claude_api_session(
        DirectApiConfig {
            base_url: format!("http://{}", server.local_addr().unwrap()),
            model: "claude-test".into(),
            api_key: "fixture".into(),
        },
        channel.hub(),
    )
    .unwrap();
    assert!(matches!(
        events.recv().await,
        Some(AgentEvent::SessionReady { .. })
    ));
    let mut msg = prompt();
    msg.vision = Some(true);
    handle
        .send_bound_message(msg.clone(), channel.hub())
        .unwrap();
    let call = json!({"type":"tool_use","id":"a","name":name,"input":{}});
    let initial = claude_exchange(&server, call.clone(), "tool_use").await;
    assert_eq!(initial["tools"][0]["name"], name);
    assert!(initial["thinking"].get("block_binding").is_none());
    assert_eq!(
        initial["messages"][0]["content"][7]["source"]["data"],
        STANDARD.encode(sample_image())
    );
    let Some(McpCommand::Agent { command, .. }) = cmds.recv().await else {
        panic!("expected a private agent call")
    };
    let McpCommand::LocalTool { response_tx, .. } = *command else {
        panic!("expected local tool")
    };
    // Like a navigation, the call changes the tools for the rest of the turn.
    channel.configure_tools(tools("Changed"));
    response_tx
        .send(Ok((
            "image result".into(),
            Some(("image/png".into(), sample_image())),
        )))
        .unwrap();
    let next = claude_exchange(&server, json!({"type":"text","text":"done"}), "end_turn").await;
    assert_eq!(next["tools"][0]["description"], "Changed");
    assert_eq!(
        next["thinking"]["block_binding"]["prefix_mismatch_behavior"],
        "drop_block"
    );
    let result = &next["messages"][2]["content"][0];
    assert_eq!(result["type"], "tool_result");
    assert_eq!(result["tool_use_id"], "a");
    assert_eq!(result["content"][1]["type"], "image");
    loop {
        match events.recv().await {
            Some(AgentEvent::TurnCompleted { .. }) => break,
            Some(AgentEvent::Error(error)) => panic!("{error}"),
            Some(_) => {}
            None => panic!("disconnected"),
        }
    }
    let mut no_tools: AgentMessage = "follow up".to_owned().into();
    no_tools.tools = Some(false);
    handle.send_bound_message(no_tools, channel.hub()).unwrap();
    let last = claude_exchange(&server, call, "tool_use").await;
    assert!(last.get("tools").is_none());
    assert!(last["thinking"].get("block_binding").is_none());
    assert!(!last.to_string().contains("base64"));
    assert!(!last.to_string().contains("confidential"));
    assert!(
        matches!(events.recv().await, Some(AgentEvent::Error(err)) if err.contains("tools were off"))
    );
    assert!(cmds.try_recv().is_err());
    handle.shutdown();
}

#[tokio::test]
async fn local_chat_protocol_round_trip_respects_tools_toggle_and_image_delivery() {
    timeout(Duration::from_secs(12), chat_round_trip())
        .await
        .expect("mock direct provider stalled");
}

async fn chat_round_trip() {
    let server = TcpListener::bind("127.0.0.1:0").await.unwrap();
    let (hub, mut cmds) = start_mcp_hub().await.unwrap();
    let channel = hub.agent_channel().unwrap();
    let name = "ternlet_local_inspect";
    channel.configure_tools(AgentTools {
        sensitive: true,
        browser: false,
        websites: false,
        local: vec![EffectiveToolSpec {
            name: name.into(),
            description: "Fixture".into(),
            parameters: json!({"type":"object"}),
        }],
    });
    channel.publish(BrowserSnapshot::default());
    let (handle, mut events) = spawn_direct_api_session(
        DirectApiConfig {
            base_url: format!("http://{}", server.local_addr().unwrap()),
            model: "unknown".into(),
            api_key: String::new(),
        },
        channel.hub(),
    )
    .unwrap();
    assert!(matches!(
        events.recv().await,
        Some(AgentEvent::SessionReady { .. })
    ));
    let call = json!({"role":"assistant","tool_calls":[{"id":"a","type":"function","function":{"name":name,"arguments":"{}"}}]});
    let mut msg = prompt();
    assert!(
        handle
            .send_bound_message(msg.clone(), channel.hub())
            .is_err()
    );
    msg.vision = Some(true);
    msg.tools = Some(true);
    handle
        .send_bound_message(msg.clone(), channel.hub())
        .unwrap();
    let initial = exchange(&server, call.clone()).await;
    assert_eq!(initial["tools"][0]["function"]["name"], name);
    assert!(
        initial["messages"][1]["content"][7]["image_url"]["url"]
            .as_str()
            .unwrap()
            .starts_with("data:image/png;base64,")
    );
    let Some(McpCommand::Agent { command, .. }) = cmds.recv().await else {
        panic!("expected a private agent call")
    };
    let McpCommand::LocalTool { response_tx, .. } = *command else {
        panic!("expected local tool")
    };
    response_tx
        .send(Ok((
            "image result".into(),
            Some(("image/png".into(), sample_image())),
        )))
        .unwrap();
    let next = exchange(&server, json!({"role":"assistant","content":"done"})).await;
    assert_eq!(next["messages"][3]["role"], "tool");
    assert_eq!(next["messages"][4]["role"], "user");
    assert_eq!(next["messages"][4]["content"][1]["type"], "image_url");
    loop {
        match events.recv().await {
            Some(AgentEvent::TurnCompleted { .. }) => break,
            Some(AgentEvent::Error(error)) => panic!("{error}"),
            Some(_) => {}
            None => panic!("disconnected"),
        }
    }
    let mut no_tools: AgentMessage = "follow up".to_owned().into();
    no_tools.tools = Some(false);
    let (tx, mut rx) = mpsc::unbounded_channel();
    handle
        .send_bound_message_turn(no_tools, channel.hub(), tx)
        .unwrap();
    let last = exchange(&server, call).await;
    assert!(last.get("tools").is_none());
    assert!(!last.to_string().contains("base64"));
    assert!(!last.to_string().contains("confidential"));
    assert!(
        matches!(rx.recv().await, Some(AgentEvent::Error(err)) if err.contains("tools were off"))
    );
    assert!(cmds.try_recv().is_err());
    handle.shutdown();
}

#[tokio::test]
#[ignore = "uses an explicitly selected live provider and its existing login"]
async fn live_vision() -> Result<()> {
    let provider =
        std::env::var("TERNLET_VISION_PROVIDER").context("Select a live test provider")?;
    let (hub, _cmds) = start_mcp_hub().await?;
    let channel = hub.agent_channel()?;
    channel.configure_tools(AgentTools {
        sensitive: true,
        browser: false,
        websites: false,
        local: vec![],
    });
    channel.publish(BrowserSnapshot::default());
    let work = tempfile::tempdir()?;
    let cwd = work.path().to_path_buf();
    let (handle, mut events) = match provider.as_str() {
        "codex-cli" => spawn_codex_cli_session(
            channel.hub().endpoint_url().into(),
            cwd,
            AgentPreferences::default(),
        ),
        "claude-cli" => claude_cli::spawn_claude_cli_session(
            channel.hub().endpoint_url().into(),
            cwd,
            ClaudeCliOptions::default(),
        ),
        "direct" => spawn_agent_session(
            AgentKind::DirectApi,
            channel.hub(),
            cwd,
            None,
            Some(DirectApiConfig {
                model: std::env::var("TERNLET_VISION_MODEL")?,
                base_url: std::env::var("TERNLET_VISION_BASE_URL")?,
                api_key: String::new(),
            }),
            None,
        ),
        _ => {
            let kind = match provider.as_str() {
                "claude-acp" => {
                    anyhow::ensure!(resolve_cli_command("claude-agent-acp").is_some());
                    AgentKind::ClaudeCode
                }
                "codex-acp" => {
                    anyhow::ensure!(resolve_cli_command("codex-acp").is_some());
                    AgentKind::OpenAiCodex
                }
                "copilot" => AgentKind::GitHubCopilot,
                "antigravity" => AgentKind::Antigravity,
                "gemini" => AgentKind::GeminiCli,
                _ => anyhow::bail!("Unknown provider"),
            };
            spawn_agent_session(kind, channel.hub(), cwd, None, None, None)
        }
    }?;
    let result = timeout(
        Duration::from_secs(150),
        run_probe(&handle, &mut events, &channel, &provider),
    )
    .await;
    handle.shutdown();
    result?
}

/// Show only short, ordinary public model identifiers. An adapter may return
/// arbitrary text or local paths for its names, descriptions and option IDs.
fn public_model_id(id: &str) -> Option<&str> {
    (!id.is_empty()
        && id.len() <= 80
        && id
            .bytes()
            .all(|b| b.is_ascii_alphanumeric() || b"-_+.".contains(&b)))
    .then_some(id)
}

async fn run_probe(
    handle: &AgentSessionHandle,
    events: &mut mpsc::UnboundedReceiver<AgentEvent>,
    channel: &mcp_hub::AgentChannel,
    provider: &str,
) -> Result<()> {
    let desired = std::env::var("TERNLET_VISION_MODEL")
        .ok()
        .filter(|v| !v.is_empty() && provider != "direct");
    let list_only = std::env::var("TERNLET_VISION_LIST_ONLY").as_deref() == Ok("1");
    let mut changing = false;
    // The test creates a fresh session and never calls the profile/settings code.
    // Wait for the session's acknowledgement before releasing its image prompt.
    loop {
        let options = match events.recv().await {
            Some(AgentEvent::SessionReady {
                agent_name,
                transport_note,
                selectors,
                ..
            }) => {
                eprintln!(
                    "Ready {agent_name} ({transport_note}) {:?}",
                    handle.capabilities()
                );
                selectors
            }
            Some(AgentEvent::SelectorsUpdated(selectors)) if changing => selectors,
            Some(
                AgentEvent::Error(error) | AgentEvent::SettingsRejected { message: error, .. },
            ) => anyhow::bail!("{error}"),
            Some(AgentEvent::Warning(_)) if changing => anyhow::bail!("The model change failed"),
            None | Some(AgentEvent::Disconnected) => anyhow::bail!("Provider disconnected"),
            _ => continue,
        };
        let model = options
            .iter()
            .find(|s| !s.is_mode && s.role == SessionSelectorRole::Model);
        if let Some(model) = model {
            let ids: Vec<_> = model
                .choices
                .iter()
                .filter_map(|item| public_model_id(&item.id))
                .take(80)
                .collect();
            eprintln!(
                "Current model {}. Choices {}",
                public_model_id(&model.current_id).unwrap_or("(custom)"),
                ids.join(", ")
            );
        }
        if list_only {
            eprintln!("Catalog check only. No prompt sent.");
            return Ok(());
        }
        if let Some(desired) = desired.as_deref() {
            let model = model.context("The adapter did not expose a model selector")?;
            anyhow::ensure!(
                model.choices.iter().any(|entry| entry.id == desired),
                "Model missing from this provider's live catalog"
            );
            if model.current_id != desired {
                anyhow::ensure!(!changing, "The requested model was not confirmed");
                changing = true;
                handle.set_config_option(model.config_id.clone(), desired.into());
                continue;
            }
        }
        break;
    }

    handle.send_bound_message(AgentMessage{
        parts:vec![
            PromptPart::Image{name:"capture.png".into(),mime:"image/png".into(),bytes:sample_image()},
            PromptPart::UserText("Without using tools, name each colored shape and its color from left to right. Answer only in four English words.".into()),
        ],
        sensitive:true,vision:(provider=="direct").then_some(true),tools:Some(false),
    },channel.hub())?;
    let mut answer = String::new();
    while let Some(event) = events.recv().await {
        match event {
            AgentEvent::TextDelta(text) => answer.push_str(&text),
            AgentEvent::Error(reason)
            | AgentEvent::SettingsRejected {
                message: reason, ..
            } => anyhow::bail!("{reason}"),
            AgentEvent::ToolCallStarted { .. } => anyhow::bail!("Unexpected tool call"),
            AgentEvent::Permission { request, reply } => {
                let _ = reply.send(request.reject_once());
            }
            AgentEvent::TurnCompleted { .. } => {
                let answer = answer.trim().to_ascii_lowercase();
                let (left, right) = answer.split_once("blue").context("expected a blue shape")?;
                anyhow::ensure!(
                    left.contains("red")
                        && left.contains("circle")
                        && (right.contains("square") || right.contains("rectangle")),
                    "Wrong shapes or order"
                );
                eprintln!("Confirmed red circle followed by blue square.");
                return Ok(());
            }
            AgentEvent::Disconnected => break,
            _ => {}
        }
    }
    anyhow::bail!("Provider disconnected")
}
