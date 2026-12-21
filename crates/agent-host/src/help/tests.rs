use super::*;
use crate::multimodal_tests::exchange;
use mcp_hub::{BrowserSnapshot, start_mcp_hub};
use tokio::{net::TcpListener, time::timeout};

#[test]
fn provider_failures_have_help_specific_hints_without_echoing_input() {
    let denied = failure("HTTP 401. private-fixture-token");
    assert!(denied.contains("sign-in"));
    assert!(!denied.contains("private-fixture-token"));
    let outage = failure("HTTP 503. The provider is temporarily unavailable.");
    assert!(outage.contains("offline search"));
    assert!(!failure("adapter sent private-fixture-token").contains("private-fixture-token"));
}

fn provider(server: &TcpListener, tools: bool) -> Provider {
    Provider {
        kind: AgentKind::DirectApi,
        direct: Some(DirectApiConfig {
            base_url: format!("http://{}", server.local_addr().unwrap()),
            api_key: String::new(),
            model: "fixture".into(),
        }),
        custom: None,
        claude: Default::default(),
        preferences: Default::default(),
        model_tools: Some(tools),
    }
}

#[tokio::test]
async fn help_uses_fresh_private_provider_turns_and_returns_verified_sources() {
    timeout(Duration::from_secs(15), async {
        let server = TcpListener::bind("127.0.0.1:0").await.unwrap();
        let (hub, mut commands) = start_mcp_hub().await.unwrap();
        hub.update_snapshot(BrowserSnapshot {
            active_title: "private-page-marker".into(),
            active_url: "https://private.example/".into(),
            ..Default::default()
        });
        let (tx, mut replies) = mpsc::channel(16);
        let job = tokio::spawn(provider(&server, true).ask(hub.clone(), "permissions".into(), tx));
        let call = |name: &str, args: Value| {
            json!({"role":"assistant","tool_calls":[{
                "id":name,"type":"function","function":{"name":name,"arguments":args.to_string()}
            }]})
        };
        let first = exchange(&server, call("browser_list_tabs", json!({}))).await;
        assert_eq!(first["messages"].as_array().unwrap().len(), 2);
        assert!(!first.to_string().contains("private-page-marker"));
        assert!(!first.to_string().contains("private.example"));
        assert!(
            first["messages"][1]["content"]
                .as_str()
                .unwrap()
                .contains("ternlet://help/")
        );
        let names = first["tools"]
            .as_array()
            .unwrap()
            .iter()
            .map(|t| t["function"]["name"].as_str().unwrap())
            .collect::<Vec<_>>();
        assert_eq!(names, ["ternlet_help_search", "ternlet_help_read"]);
        let denied = exchange(
            &server,
            call("ternlet_help_search", json!({"query":"permissions"})),
        )
        .await;
        assert!(
            denied["messages"][3]["content"]
                .as_str()
                .unwrap()
                .starts_with("Error:")
        );
        assert!(!denied.to_string().contains("private.example"));
        let searched = exchange(
            &server,
            call("ternlet_help_read", json!({"article":"agents/permissions"})),
        )
        .await;
        let matches: Value =
            serde_json::from_str(searched["messages"][5]["content"].as_str().unwrap()).unwrap();
        assert!(matches["results"][0]["id"].is_string());
        let reply = "fixture-answer-marker\nternlet://help/agents/permissions";
        let last = exchange(&server, json!({"role":"assistant","content":reply})).await;
        let doc: Value =
            serde_json::from_str(last["messages"][7]["content"].as_str().unwrap()).unwrap();
        assert_eq!(doc["url"], "ternlet://help/agents/permissions");
        assert_eq!(doc["version"], env!("CARGO_PKG_VERSION"));
        assert!(matches!(replies.recv().await, Some(Reply::Delta(text)) if text == reply));
        let Some(Reply::Done { text, sources }) = replies.recv().await else {
            panic!("no answer")
        };
        assert_eq!(text, reply);
        assert!((1..=3).contains(&sources.len()));
        for source in sources {
            assert_eq!(
                source["url"],
                format!("ternlet://help/{}", source["id"].as_str().unwrap())
            );
        }
        job.await.unwrap();

        let (tx, mut replies) = mpsc::channel(16);
        let next = tokio::spawn(provider(&server, false).ask(hub, "local files".into(), tx));
        let plain = exchange(&server, json!({"role":"assistant","content":"new answer"})).await;
        assert!(plain.get("tools").is_none());
        assert!(!plain.to_string().contains("fixture-answer-marker"));
        assert!(
            plain["messages"][1]["content"]
                .as_str()
                .unwrap()
                .contains("ternlet://help/")
        );
        assert!(matches!(replies.recv().await, Some(Reply::Delta(text)) if text == "new answer"));
        assert!(matches!(replies.recv().await, Some(Reply::Done { .. })));
        next.await.unwrap();
        assert!(commands.try_recv().is_err());
    })
    .await
    .unwrap();
}

#[tokio::test]
async fn stop_closes_pending_response_and_invalid_configuration_stays_offline() {
    timeout(Duration::from_secs(12), async {
        let server = TcpListener::bind("127.0.0.1:0").await.unwrap();
        let (hub, _commands) = start_mcp_hub().await.unwrap();
        for question in ["", "permissions"] {
            let (tx, mut replies) = mpsc::channel(16);
            let mut missing = provider(&server, true);
            missing.direct.as_mut().unwrap().model.clear();
            missing.ask(hub.clone(), question.into(), tx).await;
            assert!(matches!(replies.recv().await, Some(Reply::Error(_))));
        }
        let (tx, mut replies) = mpsc::channel(16);
        let job = tokio::spawn(provider(&server, true).ask(hub, "permissions".into(), tx));
        let (_pending, _) = server.accept().await.unwrap();
        job.abort();
        assert!(job.await.unwrap_err().is_cancelled());
        assert!(replies.recv().await.is_none());
    })
    .await
    .unwrap();
}
