use super::super::{Access, LocalSession, StoredFiles, Workspace};
use super::{Import, Snapshot, append, cleanup, store_path, validate};
use agent_host::{AgentMessage, PromptPart};
use std::collections::HashSet;
use std::fs;

#[test]
fn copies_are_immutable_bounded_and_only_metadata_is_persisted() {
    let dir = tempfile::tempdir().unwrap();
    let src = dir.path().join("notes.md");
    fs::write(&src, "Private marker 151").unwrap();
    let loaded = Import::Path(src.clone()).load(dir.path(), true).unwrap();
    fs::write(&src, "Updated marker 162").unwrap();
    let stored = serde_json::to_string(&loaded).unwrap();
    assert!(!stored.contains("marker") && !stored.contains("Users"));
    let stub: Snapshot = serde_json::from_str(&stored).unwrap();
    assert!(stub.data.is_none());
    let restored = Import::Restore(stub.clone())
        .load(dir.path(), true)
        .unwrap();
    let section = |i| restored.section(&serde_json::json!({"section":i}));
    assert!(section(1).unwrap().0.contains("151"));
    assert!(section(0).is_err() && section(2).is_err());
    let path = store_path(dir.path(), stub.id);
    fs::write(&path, "Updated marker 162").unwrap();
    assert!(
        Import::Restore(stub.clone())
            .load(dir.path(), true)
            .is_err()
    );
    cleanup(
        dir.path(),
        &HashSet::from([stub.id]),
        &HashSet::from([stub.id]),
    );
    assert!(path.exists());
    cleanup(dir.path(), &HashSet::new(), &HashSet::from([stub.id]));
    assert!(!path.exists() && src.exists());
    assert!(Import::Restore(stub).load(dir.path(), true).is_err());
}

#[test]
fn rejected_or_cancelled_imports_remove_only_their_own_new_copy() {
    let profile = tempfile::tempdir().unwrap();
    let (fresh, guard) =
        Import::Bytes("draft.txt".into(), b"private".to_vec()).stage(profile.path(), true);
    let snap = fresh.unwrap();
    let path = store_path(profile.path(), snap.id);
    assert!(path.exists());
    let (loaded, existing) = Import::Restore(snap).stage(profile.path(), true);
    drop(existing);
    assert!(loaded.is_ok() && path.exists());
    drop(guard);
    assert!(!path.exists());
}

#[test]
fn retry_and_history_leave_credentials_and_permissions_out_of_the_snapshot() {
    let dir = tempfile::tempdir().unwrap();
    let mut session = LocalSession::restore(StoredFiles::default());
    let snapshot = Import::Bytes("draft.txt".into(), b"draft".to_vec())
        .load(dir.path(), false)
        .unwrap();
    session.files.messages.insert(23, vec![snapshot.clone()]);
    session.files.last_submission = Some(23);
    session.files.temporary = true;
    session
        .folders
        .push(Workspace::grant(dir.path(), Access::Ask).unwrap());
    session.recipient = Some("provider-specific".into());
    session.sensitive = true;
    session.recover(23);
    assert!(session.files.last_submission.is_none());
    assert_eq!(session.files.draft[0].id, snapshot.id);
    assert!(session.files.draft[0].data.is_some());
    let restored = LocalSession::restore(session.stored());
    assert!(restored.sensitive);
    assert!(restored.folders.is_empty() && restored.recipient.is_none());
    assert!(restored.managed.is_none() && restored.live.is_none() && restored.turn.is_none());
    assert_ne!(session.key, restored.key);
    assert!(!restored.files.draft[0].retained && restored.files.draft[0].data.is_none());
    assert!(validate(&restored.files.draft, Some(true), true).is_err());
    let grant = session.folders[0].clone();
    session.revoke();
    assert!(!grant.is_active());
    assert!(!dir.path().join("attachments").exists());
}

#[test]
fn endpoint_changes_retire_shared_access_without_losing_a_draft_import() {
    let profile = tempfile::tempdir().unwrap();
    let mut local = LocalSession::restore(StoredFiles::default());
    assert!(!local.bind("provider-a".into()));
    let grant = Workspace::grant(profile.path(), Access::ReadOnly).unwrap();
    local.folders.push(grant.clone());
    let token = uuid::Uuid::new_v4();
    local.processing.push((token, "draft.md".into()));
    let before = (local.key, local.output_key);
    assert!(local.bind("provider-b".into()));
    assert!(!grant.is_active());
    assert_eq!(local.key, before.0);
    assert_ne!(local.output_key, before.1);
    assert_eq!(local.processing[0].0, token);
    let groups = super::ToolGroups {
        browser: false,
        ..Default::default()
    };
    local.options = Some(groups);
    assert!(!local.bind("provider-b".into()));
    assert!(!local.options.unwrap().browser);
}

#[test]
fn repeated_receipts_count_distinct_allocations_and_keep_shared_data() {
    let profile = tempfile::tempdir().unwrap();
    let mut session = LocalSession::restore(StoredFiles::default());
    let first = Import::Bytes("draft.txt".into(), b"draft".to_vec())
        .load(profile.path(), true)
        .unwrap();
    let mut stub = first.clone();
    stub.data = None;
    let reloaded = Import::Restore(stub).load(profile.path(), true).unwrap();
    session.files.messages.insert(1, vec![first]);
    session.files.messages.insert(2, vec![reloaded.clone()]);
    session.files.messages.insert(3, vec![reloaded]);
    session.trim_files_to(5);
    assert!(session.files.messages[&1][0].data.is_none());
    assert!(session.files.messages[&2][0].data.is_some());
    assert!(session.files.messages[&3][0].data.is_some());
}

#[test]
fn references_resolve_only_inside_the_current_turn() {
    let dir = tempfile::tempdir().unwrap();
    let load = || {
        Import::Bytes("draft.md".into(), b"signed".to_vec())
            .load(dir.path(), false)
            .unwrap()
    };
    let files = [load(), load()];
    let id = files[0].reference();
    assert_eq!(super::resolve(&files, &id).unwrap().id, files[0].id);
    assert_eq!(super::resolve(&files[..1], "").unwrap().id, files[0].id);
    assert!(super::resolve(&files, "draft.md").is_err());
    assert!(super::resolve(&files, "").is_err());
    assert!(super::resolve(&files[1..], &id).is_err());
    assert!(super::resolve(&files, "../draft.md").is_err());
}

#[test]
fn large_documents_use_section_reads_and_unsupported_vision_fails_before_submit() {
    let dir = tempfile::tempdir().unwrap();
    let snap = Import::Bytes("study.txt".into(), "Ω".repeat(35000).into_bytes())
        .load(dir.path(), false)
        .unwrap();
    assert!(validate(std::slice::from_ref(&snap), Some(true), false).is_err());
    let section = snap
        .section(&serde_json::json!({"section":1,"offset":1000}))
        .unwrap();
    let value: serde_json::Value = serde_json::from_str(&section.0).unwrap();
    assert_eq!(value["nextOffset"], 17000);
    let mut message = AgentMessage {
        parts: vec![],
        sensitive: true,
        vision: None,
        tools: None,
    };
    append(&mut message, std::slice::from_ref(&snap), true).unwrap();
    assert!(
        matches!(message.parts.as_slice(),[PromptPart::FileReference{..},PromptPart::Document{text,..}] if text.contains("Excerpt"))
    );
    let mut image = snap;
    image.data = Some(std::sync::Arc::new(super::Content {
        document: ternlet_documents::Document {
            sections: vec![],
            image: Some(ternlet_documents::Image {
                mime: "image/png".into(),
                bytes: vec![0, 255],
            }),
        },
        thumbnail: None,
    }));
    assert!(
        validate(std::slice::from_ref(&image), Some(false), true)
            .unwrap_err()
            .contains("Vision")
    );
    assert!(validate(std::slice::from_ref(&image), Some(true), false).is_ok());
}
