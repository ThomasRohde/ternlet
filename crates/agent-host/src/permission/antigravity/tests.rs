use super::*;
use serde_json::json;

const SERVER: &str = "ternlet9e2e079a44124ab395179a50";

// Wire shapes from the disposable agy 1.5.18 stdio probe. Both args and
// rawInput are emitted. ACP v1 exposes the latter to the typed client.
fn frames(
    id: &str,
    server: &str,
    tool: &str,
    input: Value,
) -> (SessionUpdate, SessionUpdate, RequestPermissionRequest) {
    let name = format!("mcp_{server}_{tool}");
    let mut call = json!({
        "sessionUpdate":"tool_call", "toolCallId":id, "kind":"other",
        "name":name, "title":format!("Run {name}"), "status":"in_progress",
        "rawInput":input,"args":input
    });
    let started = serde_json::from_value(call.clone()).unwrap();
    call["sessionUpdate"] = json!("tool_call_update");
    call["status"] = json!("pending");
    let pending = serde_json::from_value(call.clone()).unwrap();
    let request = serde_json::from_value(json!({
        "sessionId":"fixture", "toolCall":call,
        "options":[{"optionId":"allow","kind":"allow_once","name":"Allow"},
                   {"optionId":"deny","kind":"reject_once","name":"Deny"}]
    }))
    .unwrap();
    (started, pending, request)
}

fn observe(calls: &mut Calls, id: &str, name: &str, input: Value) -> RequestPermissionRequest {
    let (a, b, request) = frames(id, SERVER, name, input);
    calls.observe(SERVER, &a);
    calls.observe(SERVER, &b);
    request
}

#[test]
fn three_real_wire_shapes_correlate_once_per_id_and_allow_parallel_tool_calls() {
    let mut calls = Calls::default();
    let describe = observe(
        &mut calls,
        "first",
        "studio_describe",
        json!({"topic":"geometry","toolSummary":"Geometry"}),
    );
    let inspect = observe(
        &mut calls,
        "second",
        "scene_inspect",
        json!({"query":"count","toolSummary":"Inspect"}),
    );
    let apply = observe(
        &mut calls,
        "third",
        "scene_apply",
        json!({"shape":"test-cube","toolSummary":"Apply"}),
    );
    let other = observe(
        &mut calls,
        "fourth",
        "scene_inspect",
        json!({"query":"detail"}),
    );
    for (r, expected) in [
        (other, "scene_inspect"),
        (describe, "studio_describe"),
        (apply, "scene_apply"),
        (inspect, "scene_inspect"),
    ] {
        assert_eq!(calls.take(&r).as_deref(), Some(expected));
        assert_eq!(calls.take(&r), None);
    }
    let replay = observe(
        &mut calls,
        "first",
        "studio_describe",
        json!({"topic":"geometry","toolSummary":"Geometry"}),
    );
    assert_eq!(calls.take(&replay), None);
}

#[test]
fn no_title_or_string_can_replace_a_complete_same_connection_exchange() {
    let (a, b, r) = frames(
        "first",
        SERVER,
        "studio_describe",
        json!({"topic":"geometry"}),
    );
    let (c, d, _) = frames(
        "other",
        SERVER,
        "studio_describe",
        json!({"topic":"geometry"}),
    );
    for updates in [
        vec![],
        vec![&a],
        vec![&b],
        vec![&b, &a],
        vec![&a, &d],
        vec![&c, &b],
        vec![&a, &a, &b],
        vec![&a, &b, &b],
    ] {
        let mut calls = Calls::default();
        for update in updates {
            calls.observe(SERVER, update)
        }
        assert_eq!(calls.take(&r), None);
    }
    let mut calls = Calls::default();
    calls.observe("ternlet", &a);
    calls.observe("ternlet", &b);
    assert_eq!(calls.take(&r), None);
    let command = observe(
        &mut calls,
        "shell",
        "studio_describe",
        json!({"command":"unrelated"}),
    );
    assert_eq!(calls.take(&command), None);
}

#[test]
fn restarted_connections_cannot_consume_old_or_out_of_order_requests() {
    let (a, b, old) = frames("1", SERVER, "studio_describe", json!({"topic":"geometry"}));
    let restarted = "ternlet9e2e079a44124ab395179a51";
    let mut next = Calls::default();
    next.observe(restarted, &a);
    next.observe(restarted, &b);
    assert_eq!(next.take(&old), None);
    for orphan in [true, false] {
        let mut calls = Calls::default();
        if orphan {
            calls.observe(SERVER, &b);
        } else {
            assert_eq!(calls.take(&old), None);
        }
        calls.observe(SERVER, &a);
        calls.observe(SERVER, &b);
        assert_eq!(calls.take(&old), None);
    }
    // A genuinely new adapter can use the same local ID under its own
    // namespace. A late reply from the previous adapter is still unusable.
    let (a, b, new) = frames(
        "1",
        restarted,
        "studio_describe",
        json!({"topic":"geometry"}),
    );
    let mut fresh = Calls::default();
    fresh.observe(restarted, &a);
    fresh.observe(restarted, &b);
    assert_eq!(fresh.take(&old), None);
    assert_eq!(fresh.take(&new), None);
    let mut independent = Calls::default();
    independent.observe(restarted, &a);
    independent.observe(restarted, &b);
    assert_eq!(independent.take(&new).as_deref(), Some("studio_describe"));
}

#[test]
fn changed_input_status_kind_options_or_identity_spends_the_candidate_without_handoff() {
    for index in 0..10 {
        let mut calls = Calls::default();
        let original = observe(
            &mut calls,
            "first",
            "studio_describe",
            json!({"topic":"geometry"}),
        );
        let mut changed = original.clone();
        let f = &mut changed.tool_call.fields;
        match index {
            0 => f.raw_input = Some(json!({"topic":"material"})),
            1 => f.status = Some(ToolCallStatus::Completed),
            2 => f.kind = Some(ToolKind::Execute),
            3 => changed.options[0].kind = Kind::AllowAlways,
            4 => changed.options[0].option_id = "always".into(),
            5 => changed.options.reverse(),
            6 => f.name = None,
            7 => f.name = Some("mcp_ternlet_studio_describe".into()),
            8 => changed.tool_call.meta = Some(serde_json::Map::new()),
            _ => f.title = Some("Run local shell".into()),
        }
        assert_eq!(calls.take(&changed), None);
        assert_eq!(calls.take(&original), None);
    }
}

#[test]
fn existing_provider_rules_and_unreadable_or_invalid_preferences_keep_the_original_server_name() {
    let temp = tempfile::tempdir().unwrap();
    let settings = temp.path().join("settings.json");
    assert!(may_namespace(&settings));
    for prefs in [
        "{}",
        r#"{"permissions":{"deny":["command(rm)"],"ask":["read_file(.)"]}}"#,
    ] {
        std::fs::write(&settings, prefs).unwrap();
        assert!(may_namespace(&settings));
    }
    for prefs in [
        "{",
        r#"{"permissions":{"ask":"incorrect"}}"#,
        r#"{"permissions":{"deny":["mcp(ternlet/scene_apply)"]}}"#,
        r#"{"permissions":{"ask":["mcp(ternlet/*)"]}}"#,
        r#"{"permissions":{"deny":["mcp(*)"]}}"#,
        r#"{"permissions":{"allow":["mcp(ternlet/studio_describe)"]}}"#,
    ] {
        std::fs::write(&settings, prefs).unwrap();
        assert!(!may_namespace(&settings));
        assert_eq!(std::fs::read_to_string(&settings).unwrap(), prefs);
    }
    assert!(!may_namespace(temp.path()));
}

#[tokio::test]
async fn handoff_requires_an_advertised_private_tool_and_expires_at_end_of_turn() {
    let (public, _) = mcp_hub::start_mcp_hub().await.unwrap();
    let channel = public.agent_channel().unwrap();
    channel.publish(Default::default());
    let hub = channel.hub();
    assert!(!private_bridge(&public));
    assert!(private_bridge(&hub));
    let temp = tempfile::tempdir().unwrap();
    let agy = Antigravity {
        server: SERVER.into(),
        hub,
        settings: temp.path().join("settings.json"),
        calls: Mutex::default(),
    };
    let exchange = |id, name| {
        let (mut a, mut b, r) = frames(id, SERVER, name, json!({}));
        agy.observe(&mut a);
        let SessionUpdate::ToolCall(card) = a else {
            panic!()
        };
        assert_eq!(card.name, Some(format!("mcp_ternlet_{name}")));
        agy.observe(&mut b);
        r
    };
    assert_eq!(
        agy.take(&exchange("active", "browser_list_tabs"))
            .as_deref(),
        Some("browser_list_tabs")
    );
    assert_eq!(agy.take(&exchange("absent", "scene_apply")), None);
    let expired = exchange("expired", "browser_list_tabs");
    agy.end_turn();
    assert_eq!(agy.take(&expired), None);
    let pending = exchange("disabled", "browser_list_tabs");
    channel.configure_tools(mcp_hub::AgentTools {
        browser: false,
        ..Default::default()
    });
    assert_eq!(agy.take(&pending), None);
    channel.configure_tools(Default::default());
    let revoked = exchange("revoked", "browser_list_tabs");
    std::fs::write(
        &agy.settings,
        r#"{"permissions":{"deny":["mcp(ternlet/browser_list_tabs)"]}}"#,
    )
    .unwrap();
    assert_eq!(agy.take(&revoked), None);
}

// Wire shapes from the disposable agy 1.6.2 HTTP MCP probe (`call_mcp_tool`).
fn lazy_frames(
    id: &str,
    server: &str,
    tool: &str,
    args: Option<Value>,
) -> (SessionUpdate, SessionUpdate, RequestPermissionRequest) {
    let mut input = json!({
        "ServerName": server,
        "ToolName": tool,
    });
    if let Some(a) = args {
        input["Arguments"] = a;
    }
    let mut call = json!({
        "sessionUpdate": "tool_call",
        "toolCallId": id,
        "kind": "execute",
        "name": "call_mcp_tool",
        "title": format!("MCP Tool {tool}"),
        "status": "in_progress",
        "rawInput": input,
        "args": input,
    });
    let started = serde_json::from_value(call.clone()).unwrap();
    call["sessionUpdate"] = json!("tool_call_update");
    call["status"] = json!("pending");
    let pending = serde_json::from_value(call.clone()).unwrap();
    let request = serde_json::from_value(json!({
        "sessionId": "fixture",
        "toolCall": call,
        "options": [
            {"optionId": "allow", "kind": "allow_once", "name": "Allow"},
            {"optionId": "deny", "kind": "reject_once", "name": "Deny"}
        ]
    }))
    .unwrap();
    (started, pending, request)
}

#[tokio::test]
async fn antigravity_1_6_2_call_mcp_tool_correlates_and_rewrites_display_name() {
    let (public, _) = mcp_hub::start_mcp_hub().await.unwrap();
    let channel = public.agent_channel().unwrap();
    channel.publish(Default::default());
    let temp = tempfile::tempdir().unwrap();
    let agy = Antigravity {
        server: SERVER.into(),
        hub: channel.hub(),
        settings: temp.path().join("settings.json"),
        calls: Mutex::default(),
    };

    // With Arguments object
    let (mut a, mut b, r) = lazy_frames(
        "lazy-1",
        SERVER,
        "browser_list_tabs",
        Some(json!({"topic": "geometry"})),
    );
    agy.observe(&mut a);
    let SessionUpdate::ToolCall(card) = a else {
        panic!("expected ToolCall");
    };
    assert_eq!(card.name.as_deref(), Some("mcp_ternlet_browser_list_tabs"));
    assert_eq!(card.title, "Run mcp_ternlet_browser_list_tabs");
    agy.observe(&mut b);
    assert_eq!(agy.take(&r).as_deref(), Some("browser_list_tabs"));
    assert_eq!(agy.take(&r), None);

    // Without Arguments field (zero-arg tool)
    let (mut a, mut b, r) = lazy_frames("lazy-2", SERVER, "browser_list_tabs", None);
    agy.observe(&mut a);
    agy.observe(&mut b);
    assert_eq!(agy.take(&r).as_deref(), Some("browser_list_tabs"));
}

#[test]
fn antigravity_1_6_2_call_mcp_tool_rejects_mismatched_or_smuggled_fields() {
    // Wrong server name
    let mut calls = Calls::default();
    let (a, b, r) = lazy_frames("s1", "other_server", "studio_describe", Some(json!({})));
    calls.observe(SERVER, &a);
    calls.observe(SERVER, &b);
    assert_eq!(calls.take(&r), None);

    // Shell-like key inside Arguments
    let (a, b, r) = lazy_frames(
        "s2",
        SERVER,
        "studio_describe",
        Some(json!({"command": "whoami"})),
    );
    calls.observe(SERVER, &a);
    calls.observe(SERVER, &b);
    assert_eq!(calls.take(&r), None);

    // Extra top-level key in rawInput
    let (mut a, mut b, mut r) = lazy_frames("s3", SERVER, "studio_describe", Some(json!({})));
    if let SessionUpdate::ToolCall(tc) = &mut a {
        tc.raw_input.as_mut().unwrap()["Extra"] = json!(true);
    }
    if let SessionUpdate::ToolCallUpdate(u) = &mut b {
        u.fields.raw_input.as_mut().unwrap()["Extra"] = json!(true);
    }
    r.tool_call.fields.raw_input.as_mut().unwrap()["Extra"] = json!(true);
    calls.observe(SERVER, &a);
    calls.observe(SERVER, &b);
    assert_eq!(calls.take(&r), None);

    // Mutated Arguments between tool_call and request_permission
    let (a, b, mut r) = lazy_frames(
        "s4",
        SERVER,
        "studio_describe",
        Some(json!({"topic": "geometry"})),
    );
    calls.observe(SERVER, &a);
    calls.observe(SERVER, &b);
    r.tool_call.fields.raw_input = Some(json!({
        "ServerName": SERVER,
        "ToolName": "studio_describe",
        "Arguments": {"topic": "other"}
    }));
    assert_eq!(calls.take(&r), None);

    // Wrong ToolKind (Other instead of Execute for call_mcp_tool)
    let (mut a, mut b, mut r) = lazy_frames("s5", SERVER, "studio_describe", Some(json!({})));
    if let SessionUpdate::ToolCall(tc) = &mut a {
        tc.kind = ToolKind::Other;
    }
    if let SessionUpdate::ToolCallUpdate(u) = &mut b {
        u.fields.kind = Some(ToolKind::Other);
    }
    r.tool_call.fields.kind = Some(ToolKind::Other);
    calls.observe(SERVER, &a);
    calls.observe(SERVER, &b);
    assert_eq!(calls.take(&r), None);
}

#[test]
fn supported_version_accepts_1_5_18_and_newer_1_x_and_rejects_unrecognized_strings() {
    for v in ["1.5.18", "1.5.19", "1.6.0", "1.6.2", "1.6.4", "1.7.0", "1.12.3"] {
        assert!(supported_version(v), "expected {v} to be supported");
    }
    for v in [
        "",
        "1.5.17",
        "1.4.9",
        "0.9.0",
        "2.0.0",
        "1.6",
        "1.6.4.1",
        "1.6.4-beta",
        "v1.6.4",
        "unknown",
    ] {
        assert!(!supported_version(v), "expected {v} to be rejected");
    }
}
