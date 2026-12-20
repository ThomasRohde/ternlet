use super::*;

fn question(provider: AgentKind, options: &[(&str, &str)]) -> ProviderPermission {
    let options: Vec<_> = options
        .iter()
        .map(|(id, kind)| json!({"optionId": id, "kind": kind, "name": "Untrusted suggestion"}))
        .collect();
    let request = serde_json::from_value(json!({
        "sessionId":"fixture",
        "toolCall":{"toolCallId":"1", "name":"example", "kind":"other",
            "rawInput":{"topic":"geometry","api_key":"do-not-display","child":[{"Authorization":"Bearer abc"}]}},
        "options": options,
        "_meta": {"is_mcp_tool_approval": true}
    })).unwrap();
    ProviderPermission::new(provider, request, None, "")
}

async fn answer(
    request: ProviderPermission,
    f: impl FnOnce(&ProviderPermission) -> PermissionReply,
) -> Value {
    let (events, mut rx) = mpsc::unbounded_channel();
    let (response, ()) = tokio::join!(permission_response(request, &events), async {
        let Some(AgentEvent::Permission { request, reply }) = rx.recv().await else {
            panic!("missing card")
        };
        reply.send(f(&request)).unwrap();
    });
    serde_json::to_value(response).unwrap()["outcome"].clone()
}

#[tokio::test]
async fn codex_supports_explicit_mcp_session_choice_without_saving_provider_rules() {
    let request = question(
        AgentKind::OpenAiCodex,
        &[
            ("allow_once", "allow_once"),
            ("allow_session", "allow_always"),
            ("allow_always", "allow_always"),
            ("cancel", "reject_once"),
        ],
    );
    let response = answer(request, |r| {
        assert!(r.can_allow_once());
        assert_eq!(r.handoff_tool(), None);
        assert_eq!(r.acp().options.len(), 4);
        let options = r.choices();
        assert_eq!(options.len(), 1);
        assert_eq!(options[0].0, "Allow tool for Codex session");
        options[0].1
    })
    .await;
    assert_eq!(response["optionId"], "allow_session");
}

#[tokio::test]
async fn codex_sandbox_profile_never_masquerades_as_one_command() {
    let request = question(
        AgentKind::OpenAiCodex,
        &[
            ("allow_permissions_turn", "allow_once"),
            ("allow_permissions_turn_strict_auto_review", "allow_once"),
            ("allow_permissions_session", "allow_always"),
            ("reject_permissions", "reject_once"),
        ],
    );
    let response = answer(request, |r| {
        assert!(!r.can_allow_once());
        assert_eq!(r.choices().len(), 2);
        r.choices()[1].1
    })
    .await;
    assert_eq!(
        response["optionId"],
        "allow_permissions_turn_strict_auto_review"
    );
}

#[tokio::test]
async fn gemini_session_choice_requires_structured_mcp_target_and_excludes_server_and_save() {
    let mut request = question(
        AgentKind::GeminiCli,
        &[
            ("proceed_always_server", "allow_always"),
            ("proceed_always_tool", "allow_always"),
            ("proceed_always_and_save", "allow_always"),
            ("proceed_once", "allow_once"),
            ("cancel", "reject_once"),
        ],
    );
    assert!(request.choices().is_empty());
    let mut metadata =
        json!({"gemini-cli":{"mcp":{"server_name":"unrelated","tool_name":"studio_describe"}}});
    request.acp.tool_call.meta = metadata.as_object().cloned();
    assert!(request.choices().is_empty());
    metadata["gemini-cli"]["mcp"]["server_name"] = json!("ternlet");
    request.acp.tool_call.meta = metadata.as_object().cloned();
    let response = answer(request, |r| {
        assert_eq!(r.choices().len(), 1);
        r.choices()[0].1
    })
    .await;
    assert_eq!(response["optionId"], "proceed_always_tool");
}

#[tokio::test]
async fn unknown_durable_ids_ambiguous_one_shots_and_missing_ids_never_select_a_grant() {
    for options in [
        vec![("allow_session", "allow_always"), ("deny", "reject_always")],
        vec![("allow", "allow_once"), ("another", "allow_once")],
    ] {
        let request = question(AgentKind::CustomAcp, &options);
        assert!(request.choices().is_empty());
        assert!(!request.can_allow_once());
        assert_eq!(
            answer(request, ProviderPermission::allow_once).await["outcome"],
            "cancelled"
        );
    }
    for options in [
        vec![],
        vec![("", "allow_once")],
        vec![("x", "allow_once"), ("x", "reject_once")],
    ] {
        let request = question(AgentKind::CustomAcp, &options);
        let (events, mut rx) = mpsc::unbounded_channel();
        let response = permission_response(request, &events).await;
        assert!(matches!(response.outcome, Outcome::Cancelled));
        assert!(rx.try_recv().is_err());
    }
}

#[tokio::test]
async fn a_selection_cannot_be_replayed_across_identical_requests_or_expanded_by_id() {
    let request = || {
        question(
            AgentKind::CustomAcp,
            &[
                ("id", "allow_once"),
                ("unused", "allow_always"),
                ("decline", "reject_once"),
            ],
        )
    };
    let borrowed = request().allow_once();
    assert_eq!(
        answer(request(), |_| borrowed).await["outcome"],
        "cancelled"
    );
    assert_eq!(
        answer(request(), |r| r.reply(Some(1))).await["outcome"],
        "cancelled"
    );
    assert_eq!(
        answer(request(), ProviderPermission::allow_once).await["optionId"],
        "id"
    );
}

#[test]
fn structured_request_keeps_private_fields_out_of_diagnostics_and_masks_credentials_on_the_card() {
    let request = question(AgentKind::CustomAcp, &[("id", "allow_once")]);
    assert_eq!(request.title, "example");
    assert!(request.details().contains("geometry"));
    assert_eq!(
        request.acp().tool_call.fields.raw_input.as_ref().unwrap()["api_key"],
        "do-not-display"
    );
    for secret in ["do-not-display", "Bearer abc"] {
        assert!(!request.details().contains(secret));
    }
    assert!(!format!("{request:?}").contains("geometry"));
    let mut acp = request.acp;
    acp.tool_call.fields.title = Some("Run /mcp/capability-key".into());
    acp.tool_call.fields.raw_input =
        Some(json!({"route":"capability-key","image":"data:image/png;base64,test"}));
    let safe = ProviderPermission::new(
        AgentKind::Antigravity,
        acp,
        None,
        "http://127.0.0.1/mcp/capability-key",
    );
    assert!(!safe.title.contains("capability-key"));
    assert!(!safe.details().contains("capability-key"));
    assert!(!safe.details().contains("base64"));
}
