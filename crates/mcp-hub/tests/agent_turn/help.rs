use super::*;
use mcp_hub::AgentTools;

const SEARCH: &str = "ternlet_help_search";
const READ: &str = "ternlet_help_read";

#[tokio::test]
async fn handbook_names_are_private_and_not_spoofable_by_a_page() {
    let (public, mut commands) = start_mcp_hub().await.unwrap();
    let regular = public.agent_channel().unwrap();
    let mut snap = snapshot(1, &[2]);
    snap.active_tools[0].name = SEARCH.into();
    snap.all_tab_tools[1].tools[0].name = READ.into();
    public.update_snapshot(snap.clone());
    regular.publish(snap);
    for denied in [SEARCH, READ, "tab2__ternlet_help_read"] {
        assert!(
            !public
                .list_effective_tools()
                .iter()
                .any(|t| t.name == denied)
        );
        assert!(
            public
                .execute_tool_direct(denied, json!({"query":"permissions"}))
                .await
                .is_err()
        );
    }

    let agent = regular.hub();
    let inventory = agent.list_effective_tools();
    for name in [SEARCH, READ] {
        assert_eq!(inventory.iter().filter(|t| t.name == name).count(), 1);
    }
    assert!(
        !inventory
            .iter()
            .any(|t| t.name == "tab2__ternlet_help_read")
    );
    let result = agent
        .execute_tool_direct(SEARCH, json!({"query":"permissions"}))
        .await
        .unwrap();
    let result: Value = serde_json::from_str(&result).unwrap();
    assert_eq!(result["version"], env!("CARGO_PKG_VERSION"));
    assert!(!result["results"].as_array().unwrap().is_empty());
    let hit = &result["results"][0];
    for field in ["url", "id"] {
        let body = agent
            .execute_tool_direct(READ, json!({"article":hit[field]}))
            .await
            .unwrap();
        let article: Value = serde_json::from_str(&body).unwrap();
        assert_eq!(article["version"], result["version"]);
        assert_eq!(article["id"], hit["id"]);
        assert_eq!(article["url"], hit["url"]);
        assert_eq!(article["title"], hit["title"]);
        assert!(!article["content"].as_str().unwrap().is_empty());
        assert!(!body.contains("site1.example"));
    }
    regular.configure_tools(AgentTools {
        browser: false,
        ..Default::default()
    });
    assert!(
        !agent
            .list_effective_tools()
            .iter()
            .any(|t| t.name == SEARCH)
    );
    assert!(
        agent
            .execute_tool_direct(SEARCH, json!({"query":"tabs"}))
            .await
            .is_err()
    );
    assert!(commands.try_recv().is_err());
}

#[tokio::test]
async fn ask_channel_is_always_help_only_and_expires() {
    let (public, mut commands) = start_mcp_hub().await.unwrap();
    public.update_snapshot(snapshot(1, &[2]));
    let ask = public.help_channel().unwrap();
    let client = ask.hub();
    // Neither an accidental snapshot update nor mutable tool policy changes
    // may promote a documentation turn to a browser turn.
    ask.publish(snapshot(2, &[1]));
    ask.configure_tools(AgentTools::default());
    let names: Vec<_> = client
        .list_effective_tools()
        .into_iter()
        .map(|t| t.name)
        .collect();
    assert_eq!(names, [SEARCH, READ]);
    for denied in [
        "browser_get_page_info",
        "browser_list_tabs",
        "ternlet_describe",
        "browser_navigate",
        "lookup",
        "tab1__lookup",
        "ternlet_local_clipboard",
    ] {
        assert!(client.execute_tool_direct(denied, json!({})).await.is_err());
    }
    for (name, args) in [
        (SEARCH, json!({"query": "   "})),
        (SEARCH, json!({"query": "x".repeat(513)})),
        (SEARCH, json!({"query":"permissions", "tabId":2})),
        (READ, json!({"article":false})),
        (READ, json!({"article":"https://example.org"})),
        (READ, json!({"article":"../../does-not-exist"})),
    ] {
        assert!(client.execute_tool_direct(name, args).await.is_err());
    }
    let args = json!({"article":"agents/permissions"});
    let answer = client
        .execute_tool_direct(READ, args.clone())
        .await
        .unwrap();
    assert!(answer.contains("ternlet://help/agents/permissions"));
    assert!(!answer.contains("site2.example"));
    drop(ask);
    assert!(client.execute_tool_direct(READ, args).await.is_err());
    assert!(commands.try_recv().is_err());
}
