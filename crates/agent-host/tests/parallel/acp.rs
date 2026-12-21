//! The same test executable is also a tiny ACP adapter. It needs no
//! vendor CLI, sign-in or script runtime. Local TCP streams give the parent
//! an independent witness that each process has actually exited.
use super::*;
use agent_host::CustomAgentProfile;
use std::io::{BufRead, Write};

const PEER: &str = "TERNLET_TEST_AGENT_PORT";
const ROLE: &str = "TERNLET_TEST_AGENT_ROLE";
const FIXTURE: &str = "acp::overlapping_adapters_use_only_their_own_events";

fn actor() {
    let port: u16 = std::env::var(PEER).unwrap().parse().unwrap();
    let role = std::env::var(ROLE).unwrap();
    let mut probe = std::net::TcpStream::connect(("127.0.0.1", port)).unwrap();
    probe.write_all(&[1]).unwrap();
    if role == "stalled" {
        use std::process::{Command, Stdio};
        let mut launch = Command::new(std::env::current_exe().unwrap());
        launch
            .args(["--exact", FIXTURE, "--nocapture"])
            .env(ROLE, "leaf")
            .stdin(Stdio::null())
            .stdout(Stdio::null())
            .stderr(Stdio::null());
        #[cfg(windows)]
        {
            use std::os::windows::process::CommandExt;
            launch.creation_flags(windows::Win32::System::Threading::CREATE_NO_WINDOW.0);
        }
        let mut child = launch.spawn().unwrap();
        child.wait().unwrap();
        return;
    }
    if role == "leaf" {
        use std::io::Read;
        probe
            .set_read_timeout(Some(std::time::Duration::from_secs(30)))
            .unwrap();
        let _ = probe.read(&mut [0]);
        return;
    }

    // Separate the test harness banner from the first protocol frame.
    println!();
    let mut prompt = Value::Null;
    let emit = |frame: Value| {
        println!("{frame}");
        std::io::stdout().flush().unwrap();
    };
    let text = |session: &str, body: &str| {
        emit(json!({
            "jsonrpc":"2.0", "method":"session/update",
            "params":{"sessionId":session, "update":{
                "sessionUpdate":"agent_message_chunk", "content":{"type":"text","text":body}
            }}
        }))
    };
    let question = |id, session: &str| {
        emit(
            json!({"jsonrpc":"2.0","id":id,"method":"session/request_permission","params":{
                "sessionId":session,"toolCall":{"toolCallId":"same-id","title":format!("Review {session}")},
                "options":[{"optionId":"allow","kind":"allow_once","name":"Allow once"},
                           {"optionId":"reject","kind":"reject_once","name":"Reject"}]
            }}),
        );
    };
    for line in std::io::stdin().lock().lines().map_while(Result::ok) {
        let request: Value = serde_json::from_str(&line).unwrap();
        let id = &request["id"];
        match request["method"].as_str() {
            Some("initialize") if role == "vision" => {
                emit(json!({"jsonrpc":"2.0","id":id,"result":{
                    "protocolVersion":1,"agentCapabilities":{
                        "mcpCapabilities":{"http":true},"promptCapabilities":{"image":true}
                    }
                }}))
            }
            Some("initialize") => emit(json!({"jsonrpc":"2.0","id":id,"result":{
                "protocolVersion":1,"agentCapabilities":{"mcpCapabilities":{"http":true}}
            }})),
            Some("session/new") => {
                let servers = request["params"]["mcpServers"].as_array().unwrap();
                assert_eq!(servers.len(), 1);
                let expected = std::env::var("TERNLET_TEST_AGENT_ENDPOINT").unwrap();
                if role.starts_with("help-") {
                    // This is the public endpoint. A Help adapter must receive
                    // its own per-turn channel and an empty working directory.
                    assert_ne!(servers[0]["url"], expected);
                    let cwd = std::path::Path::new(request["params"]["cwd"].as_str().unwrap());
                    assert!(cwd.read_dir().unwrap().next().is_none());
                    #[cfg(windows)]
                    assert_eq!(cwd.canonicalize().unwrap(), std::env::current_dir().unwrap().canonicalize().unwrap());
                } else {
                    assert_eq!(servers[0]["url"], expected);
                }
                if role == "rejected" || role == "refreshed" {
                    if role == "rejected" {
                        // The parent enqueues a prompt before allowing the
                        // provider to reveal that the saved model is gone.
                        use std::io::Read;
                        probe.read_exact(&mut [0]).unwrap();
                    }
                    emit(json!({"jsonrpc":"2.0","id":id,"result":{
                        "sessionId":role, "configOptions":[{
                            "type":"select", "id":"model", "name":"Model", "currentValue":"available",
                            "options":[{"value":"available","name":"Available model"}]
                        }]
                    }}));
                } else {
                    emit(json!({"jsonrpc":"2.0","id":id,"result":{"sessionId":role}}));
                }
            }
            Some("session/prompt") => {
                if role.starts_with("help-") {
                    let parts = request["params"]["prompt"].as_array().unwrap();
                    assert_eq!(parts.len(), 2);
                    let instructions = parts[0]["text"].as_str().unwrap();
                    assert!(instructions.contains("ternlet://help/"));
                    assert!(!instructions.contains("private-fixture"));
                    assert_eq!(parts[1]["text"], "permissions");
                    if role == "help-permission" {
                        question(49, &role);
                    } else if role == "help-stall" {
                        probe.write_all(&[2]).unwrap();
                    } else {
                        text(&role, "Help answer");
                        emit(json!({"jsonrpc":"2.0","id":id,"result":{"stopReason":"end_turn"}}));
                    }
                    continue;
                }
                if role == "rejected" {
                    probe.write_all(&[2]).unwrap();
                    return;
                }
                assert_eq!(request["params"]["sessionId"], role);
                assert_eq!(request["params"]["prompt"][0]["text"], role);
                if role == "private-tool" {
                    emit(json!({"jsonrpc":"2.0","id":id,"error":{
                        "code":-32603,"message":"clipboard data from private fixture"
                    }}));
                    continue;
                }
                if role == "vision" {
                    let parts = &request["params"]["prompt"];
                    assert_eq!(parts[2]["type"], "image");
                    assert_eq!(parts[2]["mimeType"], "image/png");
                    assert_eq!(parts[2]["data"], "iVBORw0KGgo=");
                    assert!(parts[2].get("uri").is_none());
                }
                prompt = id.clone();
                text("wrong-session", "never display");
                text(&role, &format!("{role} start"));
                question(48, "wrong-session");
            }
            Some("session/cancel") => {
                text(&role, "cancelled stream");
                emit(json!({"jsonrpc":"2.0","id":prompt,"result":{"stopReason":"cancelled"}}));
            }
            None if id == 48 => {
                assert_eq!(request["result"]["outcome"]["outcome"], "cancelled");
                question(49, &role);
            }
            None if id == 49 && role == "deadline" => {
                assert_eq!(request["result"]["outcome"]["outcome"], "cancelled");
                question(50, &role);
            }
            None if id == 49 || id == 50 => {
                let option = &request["result"]["outcome"]["optionId"];
                if option == "allow" {
                    text(&role, &format!("{role} approved"));
                    emit(json!({"jsonrpc":"2.0","method":"session/update","params":{
                        "sessionId":role,"update":{"sessionUpdate":"usage_update",
                        "used":400,"size":1000,"cost":{"amount":0.04,"currency":"USD"}}
                    }}));
                    emit(json!({"jsonrpc":"2.0","id":prompt,"result":{
                        "stopReason":"end_turn","usage":{"inputTokens":88,"outputTokens":12,"totalTokens":100}
                    }}));
                }
            }
            _ => {}
        }
    }
}

async fn adapter(
    hub: &McpHubHandle,
    listener: &TcpListener,
    role: &str,
) -> (AgentSessionHandle, UnboundedReceiver<AgentEvent>, TcpStream) {
    adapter_with_preferences(hub, listener, role, AgentPreferences::default()).await
}

async fn adapter_with_preferences(
    hub: &McpHubHandle,
    listener: &TcpListener,
    role: &str,
    preferences: AgentPreferences,
) -> (AgentSessionHandle, UnboundedReceiver<AgentEvent>, TcpStream) {
    let profile = CustomAgentProfile {
        command: std::env::current_exe()
            .unwrap()
            .to_string_lossy()
            .to_string(),
        args: format!("--exact {FIXTURE} --nocapture"),
        env_lines: format!(
            "{PEER}={}\n{ROLE}={role}\nTERNLET_TEST_AGENT_ENDPOINT={}",
            listener.local_addr().unwrap().port(),
            hub.endpoint_url()
        ),
        ..Default::default()
    };
    let (handle, events) = spawn_agent_session_with_preferences(
        AgentKind::CustomAcp,
        hub.clone(),
        std::env::temp_dir(),
        Some(profile),
        None,
        None,
        preferences,
    )
    .unwrap();
    let stream = connected(listener).await;
    (handle, events, stream)
}

#[tokio::test]
async fn negotiated_image_input_belongs_to_one_adapter_connection() {
    use agent_host::{AgentMessage, PromptPart};
    timeout(Duration::from_secs(15), async {
        let (hub, _commands) = start_mcp_hub().await.unwrap();
        let listener = TcpListener::bind("127.0.0.1:0").await.unwrap();
        for role in ["vision", "text-only"] {
            let channel = hub.agent_channel().unwrap();
            channel.publish(BrowserSnapshot::default());
            let (handle, mut events, process) = adapter(&channel.hub(), &listener, role).await;
            assert!(matches!(event(&mut events).await, AgentEvent::SessionReady { .. }));
            let supports_images = role == "vision";
            assert_eq!(handle.capabilities().vision, supports_images);
            let message = AgentMessage {
                parts: vec![
                    PromptPart::UserText(role.into()),
                    PromptPart::Image {
                        name: "capture.png".into(), mime: "image/png".into(),
                        bytes: b"\x89PNG\r\n\x1a\n".to_vec(),
                    },
                ],
                // An override for an HTTP model must not override ACP negotiation.
                vision: Some(true),
                ..Default::default()
            };
            let sent = handle.send_bound_message(message, channel.hub());
            if supports_images {
                sent.unwrap();
                assert!(matches!(event(&mut events).await, AgentEvent::TextDelta(text) if text == "vision start"));
            } else {
                assert!(sent.unwrap_err().to_string().contains("image input"));
            }
            handle.shutdown();
            exited(process).await;
        }
    }).await.expect("ACP image capability fixture stalled");
}

#[tokio::test]
async fn sensitive_acp_prompt_protects_tool_only_diagnostics() {
    use agent_host::AgentMessage;
    timeout(Duration::from_secs(10), async {
        let (hub, _commands) = start_mcp_hub().await.unwrap();
        let listener = TcpListener::bind("127.0.0.1:0").await.unwrap();
        let channel = hub.agent_channel().unwrap();
        channel.publish(BrowserSnapshot::default());
        let (handle, mut events, process) =
            adapter(&channel.hub(), &listener, "private-tool").await;
        assert!(matches!(
            event(&mut events).await,
            AgentEvent::SessionReady { .. }
        ));
        let mut message = AgentMessage::from("private-tool".to_owned());
        message.sensitive = true;
        handle.send_bound_message(message, channel.hub()).unwrap();
        assert!(matches!(events.recv().await, Some(AgentEvent::Error(error))
            if !error.contains("clipboard") && !error.contains("private fixture")));
        handle.shutdown();
        exited(process).await;
    })
    .await
    .expect("ACP diagnostics fixture stalled");
}

#[tokio::test]
async fn rejected_settings_return_the_live_catalog_without_releasing_an_early_prompt() {
    timeout(Duration::from_secs(15), async {
        let (hub, _commands) = start_mcp_hub().await.unwrap();
        let listener = TcpListener::bind("127.0.0.1:0").await.unwrap();
        let channel = hub.agent_channel().unwrap();
        let (old, mut events, mut process) = adapter_with_preferences(
            &channel.hub(), &listener, "rejected", saved_model("retired"),
        ).await;
        old.send_bound_prompt("never send".into(), channel.hub()).unwrap();
        process.write_u8(1).await.unwrap();
        let AgentEvent::SettingsRejected { message, selectors } = event(&mut events).await else {
            panic!("expected terminal rejection instead of readiness");
        };
        assert!(message.contains("retired"));
        assert_eq!(selectors.len(), 1);
        assert_eq!(selectors[0].current_name(), Some("Available model"));
        assert!(matches!(events.recv().await, Some(AgentEvent::Disconnected)));
        assert!(events.recv().await.is_none());
        assert!(old.send_prompt("late".into()).is_err());
        exited(process).await;

        // A fresh connection can use the returned menu. Only a new
        // explicit send may start the next turn.
        let fresh = hub.agent_channel().unwrap();
        let (new, mut events, process) = adapter_with_preferences(
            &fresh.hub(), &listener, "refreshed", AgentPreferences::from_selectors(&selectors),
        ).await;
        assert!(matches!(event(&mut events).await, AgentEvent::SessionReady { .. }));
        new.send_bound_prompt("refreshed".into(), fresh.hub()).unwrap();
        assert!(matches!(event(&mut events).await, AgentEvent::TextDelta(text) if text == "refreshed start"));
        new.shutdown();
        exited(process).await;
    }).await.expect("rejected settings should retire the original adapter");
}

async fn connected(listener: &TcpListener) -> TcpStream {
    let (mut stream, _) = listener.accept().await.unwrap();
    assert_eq!(stream.read_u8().await.unwrap(), 1);
    stream
}

#[tokio::test]
async fn help_adapter_is_isolated_rejects_independent_permissions_and_exits_on_stop() {
    use agent_host::help::{Provider, Reply};
    timeout(Duration::from_secs(20), async {
        let (hub, mut commands) = start_mcp_hub().await.unwrap();
        hub.update_snapshot(BrowserSnapshot {
            active_title: "private-fixture".into(),
            ..Default::default()
        });
        let listener = TcpListener::bind("127.0.0.1:0").await.unwrap();
        for role in ["help-plain", "help-permission", "help-stall"] {
            let custom = CustomAgentProfile {
                command: std::env::current_exe().unwrap().to_string_lossy().to_string(),
                args: format!("--exact {FIXTURE} --nocapture"),
                env_lines: format!(
                    "{PEER}={}\n{ROLE}={role}\nTERNLET_TEST_AGENT_ENDPOINT={}",
                    listener.local_addr().unwrap().port(), hub.endpoint_url()
                ),
                system_context: "private-fixture".into(),
                ..Default::default()
            };
            let provider = Provider {
                kind: AgentKind::CustomAcp,
                custom: Some(custom),
                direct: None,
                claude: Default::default(),
                preferences: Default::default(),
                model_tools: None,
            };
            let (tx, mut replies) = mpsc::channel(16);
            let job = tokio::spawn(provider.ask(hub.clone(), "permissions".into(), tx));
            let mut probe = connected(&listener).await;
            match role {
                "help-plain" => {
                    assert!(matches!(replies.recv().await, Some(Reply::Delta(text)) if text == "Help answer"));
                    assert!(matches!(replies.recv().await, Some(Reply::Done { sources, .. }) if !sources.is_empty()));
                    job.await.unwrap();
                }
                "help-permission" => {
                    assert!(matches!(replies.recv().await, Some(Reply::Error(text)) if text.contains("requested access")));
                    job.await.unwrap();
                }
                _ => {
                    assert_eq!(probe.read_u8().await.unwrap(), 2);
                    job.abort();
                    assert!(job.await.unwrap_err().is_cancelled());
                }
            }
            exited(probe).await;
            assert!(replies.recv().await.is_none());
            assert!(commands.try_recv().is_err());
        }
    }).await.expect("Help ACP fixture stalled");
}

async fn exited(mut stream: TcpStream) {
    use std::io::ErrorKind;
    match stream.read(&mut [0]).await {
        Ok(0) => {}
        Err(err)
            if matches!(
                err.kind(),
                ErrorKind::ConnectionReset | ErrorKind::ConnectionAborted
            ) => {}
        result => panic!("unexpected adapter result {result:?}"),
    }
}

async fn event(events: &mut UnboundedReceiver<AgentEvent>) -> AgentEvent {
    loop {
        match events.recv().await.expect("ACP event") {
            AgentEvent::Status(_) => continue,
            AgentEvent::Error(message) => panic!("ACP error: {message}"),
            other => return other,
        }
    }
}

#[tokio::test]
async fn expiring_a_provider_card_cancels_only_its_request_and_respects_never() {
    timeout(Duration::from_secs(20), async {
        let (hub, _commands) = start_mcp_hub().await.unwrap();
        let listener = TcpListener::bind("127.0.0.1:0").await.unwrap();
        let channel = hub.agent_channel().unwrap();
        channel.publish(BrowserSnapshot::default());
        let hub = channel.hub();
        let (agent, mut events, process) = adapter(&hub, &listener, "deadline").await;
        assert!(matches!(event(&mut events).await, AgentEvent::SessionReady { .. }));
        hub.set_approval_timeout(Some(Duration::from_secs(1)));
        agent.send_bound_prompt("deadline".into(), hub.clone()).unwrap();
        assert!(matches!(event(&mut events).await, AgentEvent::TextDelta(_)));
        let AgentEvent::Permission { request: old, reply: late } = event(&mut events).await else {
            panic!("expected first approval")
        };
        // The configured wait is captured per question. Disable the timer
        // for the next one, which deliberately reuses the ACP tool call ID.
        hub.set_approval_timeout(None);
        assert!(matches!(event(&mut events).await, AgentEvent::PermissionExpired { id } if id == old.id()));
        assert!(late.is_closed());
        assert!(late.send(old.allow_once()).is_err());
        let AgentEvent::Permission { request, reply } = event(&mut events).await else {
            panic!("expected second approval")
        };
        assert_ne!(request.id(), old.id());
        assert_eq!(request.acp().tool_call.tool_call_id, old.acp().tool_call.tool_call_id);
        assert!(timeout(Duration::from_millis(1200), events.recv()).await.is_err());
        reply.send(request.allow_once()).unwrap();
        assert!(matches!(event(&mut events).await, AgentEvent::TextDelta(t) if t == "deadline approved"));
        assert!(matches!(event(&mut events).await, AgentEvent::Usage { .. }));
        assert!(matches!(event(&mut events).await, AgentEvent::TurnCompleted { .. }));
        agent.shutdown();
        exited(process).await;
    }).await.expect("stalled ACP approval expiry");
}

#[tokio::test]
async fn overlapping_adapters_use_only_their_own_events() {
    if std::env::var_os(PEER).is_some() {
        actor();
        return;
    }

    timeout(Duration::from_secs(20), async {
        let (hub, _commands) = start_mcp_hub().await.unwrap();
        let listener = TcpListener::bind("127.0.0.1:0").await.unwrap();
        let ch_a = hub.agent_channel().unwrap();
        let ch_b = hub.agent_channel().unwrap();
        ch_a.publish(BrowserSnapshot::default());
        ch_b.publish(BrowserSnapshot::default());
        let (a, mut a_events, a_life) = adapter(&ch_a.hub(), &listener, "first").await;
        let (b, mut b_events, b_life) = adapter(&ch_b.hub(), &listener, "second").await;
        assert!(a.fixed_endpoint() && b.fixed_endpoint());
        for (events, name) in [(&mut a_events, "first"), (&mut b_events, "second")] {
            assert!(matches!(event(events).await, AgentEvent::SessionReady {session_id,..} if session_id == name));
        }
        let (tx, _) = mpsc::unbounded_channel();
        assert!(a.send_bound_turn("wrong".into(), ch_b.hub(), tx).is_err());
        a.send_bound_prompt("first".into(), ch_a.hub()).unwrap();
        b.send_bound_prompt("second".into(), ch_b.hub()).unwrap();
        let mut approvals = vec![];
        for (events, name) in [(&mut a_events, "first"), (&mut b_events, "second")] {
            assert!(matches!(event(events).await, AgentEvent::TextDelta(t) if t == format!("{name} start")));
            let AgentEvent::Permission { request, reply } = event(events).await else { panic!("approval") };
            assert_eq!(request.title, format!("Review {name}"));
            assert_eq!(request.handoff_tool(), None);
            approvals.push((reply, request.allow_once()));
        }

        // Two separate ACP permission waits must not inhibit an API call.
        let api = TcpListener::bind("127.0.0.1:0").await.unwrap();
        let (direct, _root) = open(&hub, &api, "another-model").await;
        let (_cap, mut turn) = send(&hub, &direct, "third");
        let (socket, _) = request(&api).await;
        reply(socket, "200 OK", answer("done")).await;
        completed(&mut turn, "done").await;

        let (reply, decision) = approvals.remove(0);
        reply.send(decision).unwrap();
        assert!(matches!(event(&mut a_events).await, AgentEvent::TextDelta(t) if t == "first approved"));
        assert!(matches!(event(&mut a_events).await, AgentEvent::Usage {
            input_tokens: 88, output_tokens: 12, cost_usd: Some(0.04)
        }));
        assert!(matches!(event(&mut a_events).await, AgentEvent::TurnCompleted {stop_reason} if stop_reason == "EndTurn"));
        assert!(!approvals[0].0.is_closed() && b_events.try_recv().is_err());

        b.cancel_turn();
        assert!(matches!(event(&mut b_events).await, AgentEvent::TurnCompleted {stop_reason} if stop_reason == "Cancelled"));
        let (mut stale, decision) = approvals.pop().unwrap();
        stale.closed().await;
        assert!(stale.send(decision).is_err());
        a.shutdown();
        drop(b);
        assert!(matches!(event(&mut a_events).await, AgentEvent::Disconnected));
        assert!(matches!(event(&mut b_events).await, AgentEvent::Disconnected));
        exited(a_life).await;
        exited(b_life).await;
    }).await.expect("stalled ACP interaction");
}

#[cfg(windows)]
#[tokio::test]
async fn shutdown_interrupts_the_handshake_and_reaps_only_its_own_tree() {
    timeout(Duration::from_secs(15), async {
        let (hub, _commands) = start_mcp_hub().await.unwrap();
        let listener = TcpListener::bind("127.0.0.1:0").await.unwrap();
        let (one, mut first, root) = adapter(&hub, &listener, "stalled").await;
        let leaf = connected(&listener).await;
        let (two, mut second, peer) = adapter(&hub, &listener, "stalled").await;
        let peer_leaf = connected(&listener).await;
        let other_handle = one.clone();
        drop(one);
        assert_eq!(
            root.try_read(&mut [0]).unwrap_err().kind(),
            std::io::ErrorKind::WouldBlock
        );
        other_handle.shutdown();
        assert!(matches!(event(&mut first).await, AgentEvent::Disconnected));
        exited(root).await;
        exited(leaf).await;
        for stream in [&peer, &peer_leaf] {
            assert_eq!(
                stream.try_read(&mut [0]).unwrap_err().kind(),
                std::io::ErrorKind::WouldBlock
            );
        }
        drop(two);
        assert!(matches!(event(&mut second).await, AgentEvent::Disconnected));
        exited(peer).await;
        exited(peer_leaf).await;
    })
    .await
    .expect("shutdown left a provider or a descendant running");
}
