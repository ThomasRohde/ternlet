use super::*;
use std::time::Duration;

/// The npm .cmd shim cannot be spawned by codex-acp's shell-free app-server launcher.
pub(super) fn binary() -> Option<PathBuf> {
    if let Some(path) = std::env::var_os("CODEX_PATH").filter(|p| !p.is_empty()) {
        return Some(path.into());
    }
    let path = resolve_cli_command("codex")?;
    #[cfg(windows)]
    if path
        .extension()
        .is_some_and(|e| e.eq_ignore_ascii_case("cmd"))
    {
        let arch = std::env::consts::ARCH;
        let package = if arch == "aarch64" { "arm64" } else { "x64" };
        let vendor = path.parent()?.join(format!("node_modules/@openai/codex/node_modules/@openai/codex-win32-{package}/vendor/{arch}-pc-windows-msvc"));
        for bin in ["bin/codex.exe", "codex/codex.exe"] {
            let native = vendor.join(bin);
            if native.is_file() {
                return Some(native);
            }
        }
    }
    Some(path)
}

async fn probe(bin: &PathBuf, args: &[&str]) -> Option<String> {
    let args = args.iter().map(|s| s.to_string()).collect::<Vec<_>>();
    let mut cmd = make_tokio_command(bin, &args);
    let (child, _job) = process::spawn(
        cmd.stdin(Stdio::null())
            .stdout(Stdio::piped())
            .stderr(Stdio::piped()),
    )
    .ok()?;
    let output = tokio::time::timeout(Duration::from_secs(8), child.wait_with_output())
        .await
        .ok()?
        .ok()?;
    if !output.status.success() {
        return None;
    }
    Some(format!(
        "{}{}",
        String::from_utf8_lossy(&output.stdout),
        String::from_utf8_lossy(&output.stderr)
    ))
}

pub(super) async fn describe(bin: &PathBuf) -> Option<String> {
    let version = probe(bin, &["--version"]).await?;
    let version = version.lines().find_map(|s| s.strip_prefix("codex-cli "))?;
    let status = probe(bin, &["login", "status"])
        .await
        .unwrap_or_default()
        .to_lowercase();
    let auth = if status.contains("chatgpt") {
        "ChatGPT"
    } else if status.contains("api key") {
        "API key"
    } else {
        "check login"
    };
    Some(format!("Codex {version} · {auth}"))
}

pub(super) fn message(raw: &str) -> String {
    let body = raw
        .find('{')
        .and_then(|i| serde_json::from_str::<Value>(&raw[i..]).ok());
    let reason = body
        .as_ref()
        .and_then(|v| v.pointer("/error/message").or_else(|| v.get("message")))
        .and_then(Value::as_str)
        .unwrap_or(raw)
        .trim();
    if raw.contains("model_not_found")
        || raw.contains("model_not_in_accessible_catalog")
        || (reason.contains("model") && reason.contains("not supported"))
    {
        return format!(
            "Model unavailable. {reason} Choose another Codex model or check your login, then resend."
        );
    }
    reason.to_string()
}

pub(super) fn failure(meta: Option<&serde_json::Map<String, Value>>) -> Option<&Value> {
    meta?.get("jetbrains")?.pointer("/air/sessionFailure")
}

pub(super) fn invalid_model(selectors: &[SessionSelector]) -> Option<String> {
    let s = selectors
        .iter()
        .find(|s| s.role == SessionSelectorRole::Model)?;
    if s.current_name().is_none() {
        Some(format!(
            "Model '{}' is unavailable. Choose a listed Codex model and resend.",
            s.current_id
        ))
    } else {
        None
    }
}

/// The exec fallback exposes a model only. If an ACP session saved an
/// effort choice, don't silently drop it and send the queued turn.
pub(super) fn restore_model(
    selectors: &mut [SessionSelector],
    preferences: &AgentPreferences,
) -> Result<()> {
    if let Some(saved) = preferences.requested(selectors, SessionSelectorRole::Model)? {
        if let Some(model) = selectors
            .iter_mut()
            .find(|s| s.role == SessionSelectorRole::Model)
        {
            model.current_id.clone_from(&saved.current_id);
        }
    }
    preferences.requested(selectors, SessionSelectorRole::ThinkingLevel)?;
    Ok(())
}

/// Models in the same CLI can have different input modalities.
#[derive(Default)]
pub(super) struct VisionModels(std::collections::HashSet<String>);

impl VisionModels {
    fn record(&mut self, model: &str, details: &Value) {
        // Codex documents text+image as the compatibility default when an
        // older model/list entry omits inputModalities. An unavailable catalog
        // or a malformed field does not confer any capability.
        if details.get("inputModalities").is_none_or(|value| {
            value
                .as_array()
                .is_some_and(|items| items.iter().any(|m| m == "image"))
        }) {
            self.0.insert(model.into());
        }
    }

    pub(super) fn capabilities(&self, selectors: &[SessionSelector]) -> PromptCapabilities {
        PromptCapabilities {
            vision: selectors
                .first()
                .is_some_and(|s| self.0.contains(&s.current_id)),
            tools: true,
        }
    }
}

/// exec has no selector protocol. Query the same binary's app server before the first turn.
pub(super) async fn models(
    bin: &PathBuf,
    cwd: &PathBuf,
) -> Option<(Vec<SessionSelector>, VisionModels)> {
    use serde_json::json;
    use tokio::io::AsyncWriteExt;
    let (mut child, _job) = process::spawn(
        make_tokio_command(bin, &["app-server".into()])
            .current_dir(cwd)
            .stdin(Stdio::piped())
            .stdout(Stdio::piped())
            .stderr(Stdio::null()),
    )
    .ok()?;
    let mut input = child.stdin.take()?;
    let mut lines = BufReader::new(child.stdout.take()?).lines();
    let mut choices = Vec::new();
    let mut vision = VisionModels::default();
    let mut default = None;
    let mut configured = None;
    let mut cursor = Value::Null;
    let mut id = 0;
    loop {
        let request = match id {
            0 => {
                json!({"id":0,"method":"initialize","params":{"clientInfo":{"name":"ternlet","version":env!("CARGO_PKG_VERSION")}}})
            }
            1 => {
                input
                    .write_all(b"{\"method\":\"initialized\"}\n")
                    .await
                    .ok()?;
                json!({"id":1,"method":"config/read","params":{"cwd":cwd}})
            }
            _ => json!({"id":id,"method":"model/list","params":{"cursor":cursor}}),
        };
        input
            .write_all(format!("{request}\n").as_bytes())
            .await
            .ok()?;
        let response = loop {
            let line = lines.next_line().await.ok()??;
            let response = serde_json::from_str::<Value>(&line).ok()?;
            if response["id"] == id {
                break response;
            }
        };
        let result = response.get("result")?;
        if id == 1 {
            configured = result
                .pointer("/config/model")
                .and_then(Value::as_str)
                .map(str::to_owned);
        } else if id >= 2 {
            for entry in result["data"].as_array()? {
                let name = entry["model"].as_str()?;
                vision.record(name, entry);
                if entry["isDefault"] == true {
                    default = Some(name.to_string());
                }
                choices.push(SessionOptionChoice {
                    id: name.into(),
                    name: entry["displayName"].as_str().unwrap_or(name).into(),
                });
            }
            cursor = result["nextCursor"].clone();
            if cursor.is_null() {
                break;
            }
        }
        id += 1;
    }
    if choices.is_empty() {
        return None;
    }
    Some((
        vec![SessionSelector {
            config_id: "model".into(),
            label: "Model".into(),
            role: SessionSelectorRole::Model,
            is_mode: false,
            current_id: configured.or(default)?,
            choices,
        }],
        vision,
    ))
}

/// Codex exec accepts files, not image bytes. Pass only random staging names.
/// The handles survive for the lifetime of the CLI turn, including cancellation.
/// Windows deletes the files on last close, even if Ternlet exits abruptly.
pub(super) fn image_args(
    message: &AgentMessage,
    args: &mut Vec<String>,
) -> std::io::Result<Vec<tempfile::NamedTempFile>> {
    use std::io::Write;
    let mut staged = Vec::new();
    for (mime, bytes) in message.images() {
        let suffix = match mime {
            "image/png" => ".png",
            "image/jpeg" => ".jpg",
            "image/webp" => ".webp",
            _ => return Err(std::io::ErrorKind::InvalidInput.into()),
        };
        let mut file = tempfile::Builder::new()
            .prefix("ternlet-input-")
            .suffix(suffix)
            .rand_bytes(16)
            // Windows deletes the opened file by handle. Avoid a second,
            // path-based unlink after the handle has already been closed.
            .disable_cleanup(cfg!(windows))
            .make(|path| {
                let mut options = std::fs::OpenOptions::new();
                #[cfg(windows)]
                {
                    use std::os::windows::fs::OpenOptionsExt;
                    use windows::Win32::Storage::FileSystem::{
                        FILE_ATTRIBUTE_NOT_CONTENT_INDEXED, FILE_ATTRIBUTE_TEMPORARY,
                        FILE_FLAG_DELETE_ON_CLOSE, FILE_FLAG_OPEN_REPARSE_POINT, FILE_SHARE_READ,
                    };
                    options
                        .share_mode(FILE_SHARE_READ.0)
                        .attributes(
                            FILE_ATTRIBUTE_TEMPORARY.0 | FILE_ATTRIBUTE_NOT_CONTENT_INDEXED.0,
                        )
                        .custom_flags(FILE_FLAG_DELETE_ON_CLOSE.0 | FILE_FLAG_OPEN_REPARSE_POINT.0);
                }
                #[cfg(unix)]
                {
                    use std::os::unix::fs::OpenOptionsExt;
                    options.mode(0o600);
                }
                options.write(true).create_new(true).open(path)
            })?;
        // The CLI splits a single flag on commas, so reject ambiguous temp paths.
        let path = file
            .path()
            .to_str()
            .filter(|p| !p.contains(','))
            .ok_or(std::io::ErrorKind::InvalidInput)?
            .to_owned();
        file.write_all(bytes)?;
        file.flush()?;
        args.extend(["--image".into(), path]);
        staged.push(file);
    }
    Ok(staged)
}

pub(super) fn prompt_result(resp: agent_client_protocol::v1::schema::PromptResponse) -> AgentEvent {
    if let Some(f) = failure(resp.meta.as_ref()).filter(|f| f["severity"] == "error") {
        AgentEvent::Error(message(f["title"].as_str().unwrap_or("Codex turn failed")))
    } else {
        AgentEvent::TurnCompleted {
            stop_reason: format!("{:?}", resp.stop_reason),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    #[test]
    fn image_capability_follows_the_selected_model_from_the_live_catalog() {
        let mut vision = VisionModels::default();
        vision.record("view", &json!({"inputModalities":["text","image"]}));
        vision.record("text", &json!({"inputModalities":["text"]}));
        vision.record("legacy", &json!({}));
        vision.record("unknown", &json!({"inputModalities": null}));
        let mut selectors = [SessionSelector {
            config_id: "model".into(),
            label: "Model".into(),
            role: SessionSelectorRole::Model,
            is_mode: false,
            current_id: "view".into(),
            choices: vec![],
        }];
        assert!(vision.capabilities(&selectors).vision);
        selectors[0].current_id = "legacy".into();
        assert!(vision.capabilities(&selectors).vision);
        for id in ["text", "unknown", "missing"] {
            selectors[0].current_id = id.into();
            assert!(!vision.capabilities(&selectors).vision);
        }
        assert!(!vision.capabilities(&[]).vision);
    }

    #[test]
    fn exec_rechecks_saved_model_and_never_ignores_an_acp_effort() {
        let mut selectors = [SessionSelector {
            role: SessionSelectorRole::Model,
            config_id: "model".into(),
            label: "Model".into(),
            is_mode: false,
            current_id: "chosen".into(),
            choices: vec![SessionOptionChoice {
                id: "chosen".into(),
                name: "Chosen".into(),
            }],
        }];
        let saved = AgentPreferences::from_selectors(&selectors);
        selectors[0].current_id = "other".into();
        restore_model(&mut selectors, &saved).unwrap();
        assert_eq!(selectors[0].current_id, "chosen");
        assert!(restore_model(&mut [], &saved).is_err());
        let mut effort = selectors[0].clone();
        effort.role = SessionSelectorRole::ThinkingLevel;
        effort.config_id = "effort".into();
        let from_acp = AgentPreferences::from_selectors(&[selectors[0].clone(), effort]);
        assert!(restore_model(&mut selectors, &from_acp).is_err());
    }

    #[test]
    fn unavailable_model_blocks_dispatch_until_changed() {
        let mut selectors = [SessionSelector {
            role: SessionSelectorRole::Model,
            config_id: "model".into(),
            label: "Model".into(),
            is_mode: false,
            current_id: "missing".into(),
            choices: vec![SessionOptionChoice {
                id: "available".into(),
                name: "Available".into(),
            }],
        }];
        assert!(invalid_model(&selectors).unwrap().contains("missing"));
        selectors[0].current_id = "available".into();
        assert_eq!(invalid_model(&selectors), None);
    }

    #[test]
    fn adapter_failure_overrides_end_turn_without_leaking_json() {
        let raw = json!({"status":400,"error":{"code":"model_not_found","message":"Model X is unavailable."}});
        let resp = serde_json::from_value(json!({"stopReason":"end_turn",
            "_meta":{"jetbrains":{"air":{"version":1,"sessionFailure":{
                "severity":"error","title":raw.to_string()
            }}}}
        }))
        .unwrap();
        let AgentEvent::Error(error) = prompt_result(resp) else {
            panic!("false success")
        };
        assert!(
            error.contains("Model X") && error.contains("Choose another") && !error.contains('{')
        );
    }

    #[test]
    fn adapter_warning_is_not_an_assistant_message() {
        let (tx, mut rx) = mpsc::unbounded_channel();
        let event = serde_json::from_value(json!({"sessionUpdate":"session_info_update",
            "_meta":{"jetbrains":{"air":{"sessionFailure":{"severity":"warning","title":"Missing metadata"}}}}
        })).unwrap();
        forward_session_update(&tx, event, false, "");
        assert!(matches!(rx.try_recv(), Ok(AgentEvent::Warning(w)) if w == "Missing metadata"));
    }

    #[test]
    fn partial_text_does_not_hide_failure_or_incomplete_exit() {
        let (tx, mut rx) = mpsc::unbounded_channel();
        let mut turn = CodexTurn::default();
        for event in [
            json!({"type":"item.completed","item":{"type":"agent_message","text":"partial"}}),
            json!({"type":"turn.failed","error":{"message":"quota exceeded"}}),
        ] {
            parse_codex_jsonl_event(&event, &tx, &mut None, &mut turn);
        }
        assert!(matches!(rx.try_recv(), Ok(AgentEvent::TextDelta(_))));
        assert!(matches!(turn.finish(Ok(true), ""), AgentEvent::Error(e) if e == "quota exceeded"));
        for status in [
            Ok(false),
            Ok(true),
            Err(std::io::Error::other("wait failed")),
        ] {
            assert!(matches!(
                CodexTurn::default().finish(status, ""),
                AgentEvent::Error(_)
            ));
        }
        let mut turn = CodexTurn::default();
        parse_codex_jsonl_event(&json!({"type":"turn.completed"}), &tx, &mut None, &mut turn);
        assert!(matches!(turn.finish(Ok(false), ""), AgentEvent::Error(_)));
    }

    #[tokio::test]
    async fn permission_requires_explicit_one_time_consent() {
        for decision in [None, Some(false), Some(true)] {
            let (tx, mut rx) = mpsc::unbounded_channel();
            let request = serde_json::from_value(json!({
                "sessionId":"s","toolCall":{"toolCallId":"t","title":"Run","rawInput":{"command":"example"}},
                "options":[
                    {"kind":"allow_always","optionId":"always","name":"Always"},
                    {"kind":"allow_once","optionId":"once","name":"Once"},
                    {"kind":"reject_once","optionId":"no","name":"Deny"}
                ]
            })).unwrap();
            let request = ProviderPermission::new(AgentKind::OpenAiCodex, request, None, "");
            let (response, ()) = tokio::join!(permission_response(request, &tx, None), async {
                let Some(AgentEvent::Permission { request, reply }) = rx.recv().await else {
                    panic!()
                };
                assert_eq!(request.title, "Run");
                assert!(request.details().contains("example"));
                if let Some(allow) = decision {
                    reply
                        .send(if allow {
                            request.allow_once()
                        } else {
                            request.reject_once()
                        })
                        .unwrap();
                }
            });
            assert_eq!(
                serde_json::to_value(response).unwrap()["outcome"]["optionId"],
                if decision == Some(true) { "once" } else { "no" }
            );
        }
    }
}
