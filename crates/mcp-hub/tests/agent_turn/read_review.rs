use super::*;
use tokio::sync::oneshot;
use tokio::task::JoinHandle;

type Job = JoinHandle<Result<String, String>>;
type Decision = oneshot::Sender<Result<(), String>>;

fn request(hub: &McpHubHandle, name: &'static str, args: Value) -> Job {
    let client = hub.clone();
    tokio::spawn(async move { client.execute_tool_direct(name, args).await })
}

async fn next(rx: &mut UnboundedReceiver<McpCommand>) -> (Option<TurnStamp>, McpCommand) {
    loop {
        match timeout(Duration::from_secs(3), rx.recv())
            .await
            .unwrap()
            .unwrap()
        {
            McpCommand::PruneAbandonedApprovals => continue,
            McpCommand::Agent { stamp, command } => return (Some(stamp), *command),
            command => return (None, command),
        }
    }
}

async fn review(
    rx: &mut UnboundedReceiver<McpCommand>,
    expected: &'static str,
    tab: u64,
) -> (Option<TurnStamp>, Decision) {
    let (stamp, command) = next(rx).await;
    assert_eq!(command.embedded_target(), Some(TabId(tab)));
    let McpCommand::ReviewRead {
        tab_id,
        tool_name,
        response_tx,
        ..
    } = command
    else {
        panic!("expected review for {expected}");
    };
    assert_eq!((tab_id, tool_name.as_str()), (TabId(tab), expected));
    (stamp, response_tx)
}

#[tokio::test]
async fn review_shows_the_actual_browser_request_before_dispatch() {
    let (hub, mut rx) = start_mcp_hub().await.unwrap();
    hub.enable_permission_reviews();
    hub.update_snapshot(snapshot(1, &[]));
    for (name, args) in [
        (
            "ternlet_describe",
            json!({"topic":"settings","preview":{"zoom":110}}),
        ),
        (
            "browser_get_page_info",
            json!({"tabId":1,"waitForReady":true}),
        ),
    ] {
        let job = request(&hub, name, args.clone());
        let (_, cmd) = next(&mut rx).await;
        let McpCommand::ReviewRead {
            tool_name,
            arguments,
            response_tx,
            ..
        } = cmd
        else {
            panic!("expected metadata review");
        };
        assert_eq!(tool_name, name);
        assert_eq!(arguments, args);
        response_tx.send(Err("cancelled".to_owned())).unwrap();
        assert_eq!(job.await.unwrap().unwrap_err(), "cancelled");
    }
}

#[tokio::test]
async fn public_metadata_waits_for_permission_and_denial_ends_the_operation() {
    let (hub, mut rx) = start_mcp_hub().await.unwrap();
    hub.enable_permission_reviews();
    hub.update_snapshot(snapshot(1, &[2]));
    for (name, tab) in [
        ("ternlet_describe", 0),
        ("browser_list_tabs", 0),
        ("browser_get_authoring_skill", 1),
        ("browser_get_site_skill", 1),
        ("browser_get_page_info", 1),
    ] {
        let job = request(&hub, name, json!({}));
        let (stamp, decision) = review(&mut rx, name, tab).await;
        assert!(stamp.is_none() && !job.is_finished());
        decision.send(Err("Declined".into())).unwrap();
        assert_eq!(job.await.unwrap().unwrap_err(), "Declined");
        assert!(rx.try_recv().is_err(), "{name} continued after a denial");
    }
    let job = request(&hub, "browser_list_tabs", json!({}));
    let (_, decision) = review(&mut rx, "browser_list_tabs", 0).await;
    decision.send(Ok(())).unwrap();
    assert!(job.await.unwrap().unwrap().contains("Page 1"));
}

#[tokio::test]
async fn private_read_and_follow_up_share_the_turn_and_authorized_target() {
    let (public, mut rx) = start_mcp_hub().await.unwrap();
    let channel = public.agent_channel().unwrap();
    let hub = channel.hub();
    hub.enable_permission_reviews();
    channel.publish(snapshot(1, &[2]));
    for (name, args, tab) in [
        ("browser_get_authoring_skill", json!({}), 1),
        ("browser_get_site_skill", json!({"tabId":2}), 2),
        ("ternlet_describe", json!({"topic":"workspace"}), 0),
        ("ternlet_describe", json!({"topic":"settings","tabId":2}), 0),
        ("ternlet_describe", json!({"topic":"agents","tabId":2}), 0),
        ("ternlet_describe", json!({"topic":"overview","tabId":2}), 0),
        ("ternlet_describe", json!({"topic":"tools","tabId":2}), 2),
    ] {
        let job = request(&hub, name, args.clone());
        let (stamp, decision) = review(&mut rx, name, tab).await;
        assert!(channel.accepts(stamp.unwrap(), TabId(tab)));
        public.update_snapshot(snapshot(3, &[]));
        decision.send(Ok(())).unwrap();
        let (actual, command) = next(&mut rx).await;
        assert_eq!(stamp, actual);
        assert_eq!(command.embedded_target(), Some(TabId(tab)));
        let reply = match command {
            McpCommand::GetAuthoringSkill {
                tab_id,
                response_tx,
            } => {
                assert_eq!(tab_id, Some(TabId(tab)));
                response_tx
            }
            McpCommand::GetSiteSkill {
                tab_id,
                response_tx,
            } => {
                assert_eq!(tab_id, TabId(tab));
                response_tx
            }
            McpCommand::Describe {
                args: received,
                response_tx,
            } => {
                assert_eq!(received, args);
                response_tx
            }
            _ => panic!("unexpected command after {name} approval"),
        };
        reply.send(Ok("allowed".into())).unwrap();
        assert_eq!(job.await.unwrap().unwrap(), "allowed");
    }
}

#[tokio::test]
async fn unauthorized_disabled_and_invalid_reads_never_create_cards() {
    let (hub, mut rx) = start_mcp_hub().await.unwrap();
    hub.enable_permission_reviews();
    hub.update_snapshot(snapshot(1, &[2]));
    for name in [
        "browser_get_page_info",
        "browser_get_site_skill",
        "browser_get_authoring_skill",
        "ternlet_describe",
    ] {
        assert!(
            hub.execute_tool_direct(name, json!({"tabId":2}))
                .await
                .is_err()
        );
    }
    assert!(
        hub.execute_tool_direct("browser_get_page_info", json!({"waitForTool":" "}))
            .await
            .is_err()
    );
    assert!(
        hub.execute_tool_direct("ternlet_describe", json!({"topic":"invalid"}))
            .await
            .is_err()
    );
    hub.update_snapshot(BrowserSnapshot::default());
    assert!(
        hub.execute_tool_direct("browser_get_page_info", json!({}))
            .await
            .is_err()
    );
    let channel = hub.agent_channel().unwrap();
    let private = channel.hub();
    private.enable_permission_reviews();
    channel.publish(snapshot(1, &[]));
    channel.configure_tools(mcp_hub::AgentTools {
        browser: false,
        ..Default::default()
    });
    assert!(
        private
            .execute_tool_direct("browser_list_tabs", json!({}))
            .await
            .is_err()
    );
    assert!(rx.try_recv().is_err());
}

#[tokio::test]
async fn reviewing_page_metadata_does_not_grant_private_capabilities() {
    let (public, mut rx) = start_mcp_hub().await.unwrap();
    public.enable_permission_reviews();
    let channel = public.agent_channel().unwrap();
    let private = channel.hub();
    private.enable_permission_reviews();
    let mut snap = snapshot(1, &[]);
    let name = "ternlet_local_files_read";
    snap.active_tools[0].name = name.into();
    snap.all_tab_tools[0].tools[0].name = name.into();
    public.update_snapshot(snap.clone());
    channel.publish(snap);
    for client in [&public, &private] {
        let job = request(client, "browser_get_page_info", json!({}));
        let (_, decision) = review(&mut rx, "browser_get_page_info", 1).await;
        decision.send(Ok(())).unwrap();
        let info = job.await.unwrap().unwrap();
        assert!(!info.contains(name));
        assert!(!client.list_effective_tools().iter().any(|t| t.name == name));
        for alias in [name, "tab1__ternlet_local_files_read"] {
            assert!(client.execute_tool_direct(alias, json!({})).await.is_err());
        }
        assert!(rx.try_recv().is_err());
    }
}

#[tokio::test]
async fn page_read_waits_for_requested_tool_before_reviewing_the_final_snapshot() {
    let (hub, mut rx) = start_mcp_hub().await.unwrap();
    hub.enable_permission_reviews();
    let mut loading = snapshot(1, &[]);
    loading.active_tools.clear();
    hub.update_snapshot(loading);
    let pending = hub.execute_tool_direct("browser_get_page_info", json!({"waitForTool":"lookup"}));
    tokio::pin!(pending);
    tokio::select! {
        biased;
        done = &mut pending => panic!("read too soon: {done:?}"),
        _ = std::future::ready(()) => {}
    }
    assert!(rx.try_recv().is_err());
    hub.update_snapshot(snapshot(1, &[]));
    let (result, ()) = tokio::join!(&mut pending, async {
        let (_, decision) = review(&mut rx, "browser_get_page_info", 1).await;
        decision.send(Ok(())).unwrap();
    });
    assert!(result.unwrap().contains("lookup"));
}

#[tokio::test]
async fn snapshot_changes_and_restoration_cannot_reuse_old_reviews() {
    let (hub, mut rx) = start_mcp_hub().await.unwrap();
    hub.enable_permission_reviews();
    hub.update_snapshot(snapshot(1, &[2]));
    for (name, tab) in [
        ("browser_list_tabs", 0),
        ("ternlet_describe", 0),
        ("browser_get_page_info", 1),
    ] {
        let job = request(&hub, name, json!({}));
        let (_, mut decision) = review(&mut rx, name, tab).await;
        // A changed registration matters even when name and address are identical.
        let mut next = snapshot(1, &[2]);
        next.active_tools[0].registration_id = "another registration".to_string();
        hub.update_snapshot(next);
        hub.update_snapshot(snapshot(1, &[2]));
        timeout(Duration::from_secs(2), decision.closed())
            .await
            .unwrap();
        assert!(decision.send(Ok(())).is_err());
        assert!(job.await.unwrap().is_err());
    }
    // A snapshot can change after the approval but before the UI lookup returns.
    let job = request(&hub, "browser_get_site_skill", json!({}));
    let (_, decision) = review(&mut rx, "browser_get_site_skill", 1).await;
    decision.send(Ok(())).unwrap();
    let (
        _,
        McpCommand::GetSiteSkill {
            mut response_tx, ..
        },
    ) = next(&mut rx).await
    else {
        panic!()
    };
    hub.update_snapshot(snapshot(2, &[1]));
    timeout(Duration::from_secs(2), response_tx.closed())
        .await
        .unwrap();
    assert!(response_tx.send(Ok("new site skill".into())).is_err());
    assert!(job.await.unwrap().is_err());
}

#[tokio::test]
async fn only_changes_to_the_approved_tab_invalidate_a_targeted_review() {
    let (public, mut rx) = start_mcp_hub().await.unwrap();
    let channel = public.agent_channel().unwrap();
    let hub = channel.hub();
    hub.enable_permission_reviews();
    channel.publish(snapshot(1, &[2, 3]));
    let job = request(&hub, "browser_get_page_info", json!({"tabId":2}));
    let (_, decision) = review(&mut rx, "browser_get_page_info", 2).await;
    channel.invalidate_tab(TabId(3));
    channel.publish(snapshot(1, &[2]));
    decision.send(Ok(())).unwrap();
    let body = job.await.unwrap().unwrap();
    assert!(body.contains("Page 2") && !body.contains("Page 1"));

    let job = request(&hub, "browser_get_page_info", json!({"tabId":2}));
    let (_, decision) = review(&mut rx, "browser_get_page_info", 2).await;
    channel.invalidate_tab(TabId(2));
    channel.publish(snapshot(1, &[2]));
    assert!(job.await.unwrap().is_err());
    assert!(decision.send(Ok(())).is_err());
}

#[tokio::test]
async fn stopped_or_disabled_channels_and_parked_stale_replies_stay_closed() {
    let (public, mut rx) = start_mcp_hub().await.unwrap();
    let channel = public.agent_channel().unwrap();
    let hub = channel.hub();
    hub.enable_permission_reviews();
    channel.publish(snapshot(1, &[]));
    let name = "browser_list_tabs";
    let job = request(&hub, name, json!({}));
    let (_, decision) = review(&mut rx, name, 0).await;
    channel.set_parked(true);
    decision.send(Ok(())).unwrap();
    tokio::task::yield_now().await;
    channel.publish(snapshot(1, &[2]));
    channel.set_parked(false);
    assert!(job.await.unwrap().is_err());

    let job = request(&hub, name, json!({}));
    let (_, decision) = review(&mut rx, name, 0).await;
    channel.configure_tools(mcp_hub::AgentTools {
        browser: false,
        ..Default::default()
    });
    channel.configure_tools(Default::default());
    assert!(job.await.unwrap().is_err());
    assert!(decision.send(Ok(())).is_err());
    let job = request(&hub, name, json!({}));
    let (_, decision) = review(&mut rx, name, 0).await;
    drop(channel);
    assert!(job.await.unwrap().is_err());
    assert!(decision.send(Ok(())).is_err());
}

#[tokio::test]
async fn navigation_and_reviews_honor_the_user_deadline() {
    let (hub, mut rx) = start_mcp_hub().await.unwrap();
    hub.enable_permission_reviews();
    hub.set_approval_timeout(Some(Duration::from_secs(1)));
    hub.update_snapshot(snapshot(1, &[]));
    let read = request(&hub, "browser_list_tabs", json!({}));
    let (_, card) = review(&mut rx, "browser_list_tabs", 0).await;
    let navigation = request(
        &hub,
        "browser_navigate",
        json!({"url":"https://example.test/"}),
    );
    let (_, McpCommand::Navigate { response_tx, .. }) = next(&mut rx).await else {
        panic!()
    };
    for job in [read, navigation] {
        let err = timeout(Duration::from_secs(3), job)
            .await
            .unwrap()
            .unwrap()
            .unwrap_err();
        assert!(err.contains("1s"), "{err}");
    }
    assert!(card.is_closed() && response_tx.is_closed());
}
