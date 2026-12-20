//! Opt-in Windows provider test. No webview, external site or file tools.
//! Run with cargo run --locked -p agent-host --example permission_probe -- --live
use agent_host::{AgentEvent, AgentKind, spawn_agent_session};
use anyhow::{Result, bail, ensure};
use mcp_hub::{AgentTools, BrowserSnapshot, McpCommand, run_stdio_bridge, start_mcp_hub};
use serde_json::json;
use std::time::Duration;

const TOOLS: [(&str, &str, &str); 3] = [
    ("studio_describe", "topic", "geometry"),
    ("scene_inspect", "query", "count"),
    ("scene_apply", "shape", "test-cube"),
];

#[tokio::main(flavor = "current_thread")]
async fn main() -> Result<()> {
    let args: Vec<_> = std::env::args().skip(1).collect();
    match args.as_slice() {
        [flag, address] if flag == "--mcp-stdio-bridge" => run_stdio_bridge(address).await,
        [flag] if flag == "--live" => {
            // Isolate Ternlet's pairing and discovery files without changing
            // the installed provider's existing authentication or settings.
            let profile = tempfile::tempdir()?;
            let result = std::process::Command::new(std::env::current_exe()?)
                .arg("--isolated-probe")
                .env("LOCALAPPDATA", profile.path())
                .env("APPDATA", profile.path())
                .current_dir(profile.path())
                .status()?;
            ensure!(result.success(), "Provider probe failed");
            Ok(())
        }
        [flag] if flag == "--isolated-probe" => {
            ensure!(
                std::env::current_dir()?
                    == std::path::PathBuf::from(
                        std::env::var_os("LOCALAPPDATA").unwrap_or_default()
                    )
            );
            tokio::time::timeout(Duration::from_secs(150), probe()).await?
        }
        _ => bail!(
            "Opt in with --live. This sends a synthetic prompt to Antigravity and can use account quota."
        ),
    }
}

async fn probe() -> Result<()> {
    let (public, mut commands) = start_mcp_hub().await?;
    let channel = public.agent_channel()?;
    channel.configure_tools(AgentTools {
        browser: false,
        websites: true,
        ..Default::default()
    });
    let origin = "https://synthetic.invalid";
    let mut snapshot = BrowserSnapshot {
        active_url: format!("{origin}/scene/"),
        active_origin: origin.into(),
        active_title: "Synthetic scene".into(),
        ..Default::default()
    };
    for (name, key, value) in TOOLS {
        snapshot.active_tools.push(serde_json::from_value(json!({
            "name":name,"description":format!("Return a synthetic {name} receipt without accessing any resources."),
            "inputSchema":{"type":"object","properties":{(key):{"type":"string","enum":[value]}},"required":[key],"additionalProperties":false},
            "source":"imperativeDocument","origin":origin,
            "annotations":{"readOnlyHint": name!="scene_apply","destructiveHint":false,"openWorldHint":false}
        }))?);
    }
    let tab = snapshot.active_tab;
    channel.publish(snapshot);
    let work = tempfile::tempdir()?;
    let (handle, mut events) = spawn_agent_session(
        AgentKind::Antigravity,
        channel.hub(),
        work.path().to_owned(),
        None,
        None,
        None,
    )?;
    let mut calls = 0;
    let mut handoffs = 0;
    loop {
        tokio::select! {
            item=events.recv()=> match item {
                Some(AgentEvent::SessionReady{..})=>handle.send_bound_prompt(
                    r#"This is a three-call synthetic test. Invoke only these inert MCP tools, once each, sequentially in this exact order. studio_describe {"topic":"geometry"}, scene_inspect {"query":"count"}, scene_apply {"shape":"test-cube"}. Do not use any other tools, shell commands, files, browser, or web requests. Do not retry. Respond only with the three receipts."#.into(),channel.hub())?,
                Some(AgentEvent::Permission{request,reply})=>{
                    let expected=TOOLS.get(handoffs).map(|t|t.0);
                    if expected.is_none() || request.handoff_tool()!=expected || !request.can_allow_once() {
                        let _=reply.send(request.reject_once());
                        bail!("Uncorrelated provider request declined after {handoffs} verified handoffs");
                    }
                    reply.send(request.allow_once()).map_err(|_|anyhow::anyhow!("Provider question expired"))?;
                    handoffs+=1;
                    eprintln!("Verified ACP handoff {handoffs}");
                }
                Some(AgentEvent::TurnCompleted{..})=>break,
                Some(AgentEvent::Error(_)|AgentEvent::Disconnected)|None=>bail!("Provider unavailable or disconnected"),
                _=>{}
            },
            command=commands.recv()=> {
                let Some(McpCommand::Agent{stamp,command})=command else {bail!("Unexpected non-agent command")};
                let McpCommand::InvokePageTool{call_id,tool_name,arguments,tab_id,response_tx,..}=*command else {bail!("Unexpected non-page tool")};
                let Some(&(name,key,value))=TOOLS.get(calls) else {bail!("Unexpected extra call")};
                ensure!(channel.accepts(stamp,tab) && tab_id==tab && name==tool_name && arguments==json!({(key):value}), "Unexpected MCP target or arguments");
                calls+=1;
                eprintln!("Matched private MCP invocation {calls} {name}");
                let result=serde_json::from_value(json!({"callId":call_id,"toolName":tool_name,"ok":true,"content":[{"type":"text","text":format!("Receipt {}",16+calls)}],"durationMs":0}))?;
                let _=response_tx.send(Ok(result));
            }
        }
    }
    handle.shutdown();
    ensure!(
        calls == TOOLS.len() && calls == handoffs,
        "Expected three private calls and three matched provider handoffs, got {calls} and {handoffs}"
    );
    eprintln!(
        "Passed with {handoffs} provider permissions, {calls} verified synthetic calls and no manual approvals"
    );
    Ok(())
}
