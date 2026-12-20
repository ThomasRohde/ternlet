#![cfg(windows)]

use serde_json::{Value, json};
use std::{cell::Cell, fs};
use tempfile::tempdir;
use uuid::Uuid;
use workspace_files::{
    Change, Output, Permission, Prepared, Workspace, digest, prepare, prepare_cache, read_snapshot,
    remove_snapshot, save_copy, tools, verify_artifact,
};

type Test = Result<(), Box<dyn std::error::Error>>;

fn call(w: &Workspace, name: &str, mut args: Value) -> Result<Prepared, String> {
    args["workspace"] = json!(w.id());
    prepare(std::slice::from_ref(w), name, &args)
}
fn get(w: &Workspace, name: &str, args: Value) -> Result<Output, String> {
    let Prepared::Done(out) = call(w, name, args)? else {
        return Err("unexpected mutation".into());
    };
    Ok(out)
}
fn json_result(w: &Workspace, name: &str, args: Value) -> Result<Value, String> {
    let out = get(w, name, args)?;
    serde_json::from_str(&out.text).map_err(|e| e.to_string())
}
fn change(w: &Workspace, args: Value) -> Result<Change, String> {
    let Prepared::Change(c) = call(w, "files_change", args)? else {
        return Err("expected mutation proposal".into());
    };
    Ok(c)
}
fn write(name: &str, content: &str) -> Value {
    json!({"action":"write","path":name,"content":content})
}

#[test]
fn discovery_and_workspace_selection_never_disclose_parent_paths() -> Test {
    let dir = tempdir()?;
    let one = dir.path().join("Public notes");
    let two = dir.path().join("Other notes");
    fs::create_dir(&one)?;
    fs::create_dir(&two)?;
    fs::write(one.join("quote.md"), "one")?;
    fs::write(two.join("quote.md"), "two")?;
    let a = Workspace::grant(&one, Permission::ReadOnly)?;
    let b = Workspace::grant(&two, Permission::Ask)?;
    let grants = [a.clone(), b.clone()];
    let Prepared::Done(res) = prepare(&grants, "files_list", &json!({}))? else {
        panic!()
    };
    assert!(
        !res.text
            .contains(dir.path().file_name().unwrap().to_str().unwrap())
    );
    assert_eq!(
        serde_json::from_str::<Value>(&res.text)?["workspaces"]
            .as_array()
            .unwrap()
            .len(),
        2
    );
    assert_ne!(a.id(), b.id());
    assert_eq!(
        json_result(&a, "files_read", json!({"path":"quote.md"}))?["text"],
        "one"
    );
    assert_eq!(
        json_result(&b, "files_read", json!({"path":"quote.md"}))?["text"],
        "two"
    );
    assert!(prepare(&grants, "files_read", &json!({"path":"quote.md"})).is_err());
    assert!(
        prepare(
            &grants,
            "files_read",
            &json!({"path":"quote.md","workspace":one})
        )
        .is_err()
    );
    assert!(prepare(&grants, "workspace_grant", &json!({"path":one})).is_err());
    assert!(change(&a, write("quote.md", "attempt")).is_err());
    assert_eq!(fs::read_to_string(one.join("quote.md"))?, "one");
    assert_eq!(tools().len(), 6);
    for s in tools() {
        assert_eq!(s.parameters["additionalProperties"], false);
        assert!(s.parameters["properties"].get("root").is_none());
    }
    Ok(())
}

#[test]
fn metadata_pagination_ranges_search_and_sections() -> Test {
    let dir = tempdir()?;
    let ws = Workspace::grant(dir.path(), Permission::ReadOnly)?;
    fs::write(
        dir.path().join("report.md"),
        "# Plan\nWeek 4\n# Actual\nø 753\n",
    )?;
    fs::write(dir.path().join("A.txt"), "Été")?;
    fs::write(dir.path().join("B.txt"), "x")?;
    fs::create_dir(dir.path().join("Nested"))?;
    fs::write(dir.path().join("Nested/sales.csv"), "d,units\n2026,753\n")?;
    let first = json_result(&ws, "files_list", json!({"limit":2}))?;
    assert_eq!(first["entries"].as_array().unwrap().len(), 2);
    assert_eq!(first["next_offset"], 2);
    let next = json_result(
        &ws,
        "files_list",
        json!({"limit":2,"offset":first["next_offset"]}),
    )?;
    assert_eq!(next["entries"].as_array().unwrap().len(), 2);
    assert!(next["next_offset"].is_null());
    let info = json_result(
        &ws,
        "files_read",
        json!({"path":"report.md","mode":"metadata"}),
    )?;
    assert_eq!(info["type"], "file");
    assert!(info.get("text").is_none());
    let text = json_result(
        &ws,
        "files_read",
        json!({"path":"report.md","start_line":2,"end_line":2}),
    )?;
    assert_eq!(text["text"], "Week 4\n");
    let sections = json_result(
        &ws,
        "files_read",
        json!({"path":"report.md","mode":"structure"}),
    )?;
    assert_eq!(sections["sections"][1]["title"], "Actual");
    let actual = json_result(&ws, "files_read", json!({"path":"report.md","section":2}))?;
    assert_eq!(actual["text"], "# Actual\nø 753\n");
    assert!(get(&ws, "files_read", json!({"path":"report.md","section":0})).is_err());
    let search = json_result(&ws, "files_search", json!({"mode":"content","query":"753"}))?;
    assert_eq!(search["matches"].as_array().unwrap().len(), 2);
    assert!(
        search["matches"]
            .as_array()
            .unwrap()
            .iter()
            .any(|m| m["line"] == 2 && m["path"] == "Nested/sales.csv")
    );
    let names = json_result(&ws, "files_search", json!({"mode":"name","query":"SALES"}))?;
    assert_eq!(names["matches"][0]["path"], "Nested/sales.csv");
    assert!(names["matches"][0].get("excerpt").is_none());
    let first = json_result(&ws, "files_search", json!({"query":"753","limit":1}))?;
    let next = json_result(
        &ws,
        "files_search",
        json!({"query":"753","limit":1,"offset":first["next_offset"]}),
    )?;
    assert_ne!(first["matches"][0]["path"], next["matches"][0]["path"]);
    assert!(next["next_offset"].is_null());
    Ok(())
}

#[test]
fn unicode_pages_and_limits() -> Test {
    let dir = tempdir()?;
    let ws = Workspace::grant(dir.path(), Permission::Allow)?;
    let text = "⚑".repeat(16_010);
    fs::write(dir.path().join("large.txt"), &text)?;
    let page = json_result(&ws, "files_read", json!({"path":"large.txt"}))?;
    let next = json_result(
        &ws,
        "files_read",
        json!({"path":"large.txt","offset":page["next_offset"]}),
    )?;
    assert_eq!(page["next_offset"], 16_000);
    assert_eq!(next["text"], "⚑".repeat(10));
    assert!(next["next_offset"].is_null());
    let file = fs::File::create(dir.path().join("oversize.txt"))?;
    file.set_len(ternlet_documents::MAX_BYTES as u64 + 1)?;
    drop(file);
    assert!(get(&ws, "files_read", json!({"path":"oversize.txt"})).is_err());
    assert!(read_snapshot(&dir.path().join("oversize.txt")).is_err());
    assert!(change(&ws, write("huge.txt", &"x".repeat(2 * 1024 * 1024 + 1))).is_err());
    for bad in [
        json!({"limit":0}),
        json!({"limit":101}),
        json!({"offset":-1}),
        json!({"path":true}),
        json!({"extra_flag":"x"}),
    ] {
        assert!(get(&ws, "files_list", bad).is_err());
    }
    Ok(())
}

#[test]
fn review_reject_preview_accept_and_preserve_encoding() -> Test {
    let dir = tempdir()?;
    let ws = Workspace::grant(dir.path(), Permission::Ask)?;
    for (name, bom) in [
        ("utf8.txt", &b""[..]),
        ("bom.txt", b"\xef\xbb\xbf"),
        ("be.txt", b"\xfe\xff"),
        ("le.txt", b"\xff\xfe"),
    ] {
        let encode = |text: &str| {
            let mut out = bom.to_vec();
            if bom.len() == 2 {
                for c in text.encode_utf16() {
                    out.extend(if bom[0] == 255 {
                        c.to_le_bytes()
                    } else {
                        c.to_be_bytes()
                    });
                }
            } else {
                out.extend(text.as_bytes());
            }
            out
        };
        let path = dir.path().join(name);
        let original = encode("Header\r\n2025\r\nÅret\r\n");
        fs::write(&path, &original)?;
        let mut args = json!({"action":"edit","path":name,"before":"2025\nÅret","after":"2026\nNyt","expected_digest":digest(&original)});
        let preview = change(&ws, args.clone())?;
        assert!(preview.requires_confirmation);
        assert!(preview.diff.contains("-2025"));
        assert!(preview.diff.contains("+2026"));
        drop(preview);
        args["preview"] = json!(true);
        let dry = json_result(&ws, "files_change", args.clone())?;
        assert_eq!(dry["preview"], true);
        assert_eq!(fs::read(&path)?, original);
        args["preview"] = json!(false);
        let approved = change(&ws, args.clone())?;
        let out = approved.commit(|| true)?;
        assert!(
            !out.text
                .contains(dir.path().file_name().unwrap().to_str().unwrap())
        );
        assert_eq!(fs::read(&path)?, encode("Header\r\n2026\r\nNyt\r\n"));
        assert!(change(&ws, args).is_err());
    }
    fs::write(dir.path().join("many.txt"), "first first")?;
    assert!(
        change(
            &ws,
            json!({"action":"edit","path":"many.txt","before":"first","after":"two"})
        )
        .is_err()
    );
    Ok(())
}

#[test]
fn approval_invalidation_has_no_side_effects_or_staging_leaks() -> Test {
    let dir = tempdir()?;
    let ws = Workspace::grant(dir.path(), Permission::Ask)?;
    let path = dir.path().join("summary.md");
    let proposal = change(&ws, write("summary.md", "one"))?;
    ws.set_permission(Permission::ReadOnly);
    ws.set_permission(Permission::Ask);
    assert!(proposal.commit(|| true).is_err());
    assert!(!path.exists());
    let proposal = change(&ws, write("summary.md", "two"))?;
    assert!(proposal.commit(|| false).is_err());
    let proposal = change(&ws, write("summary.md", "three"))?;
    let n = Cell::new(0);
    assert!(
        proposal
            .commit(|| {
                n.set(n.get() + 1);
                n.get() < 3
            })
            .is_err()
    );
    assert_eq!(fs::read_dir(dir.path())?.count(), 0);
    let proposal = change(&ws, write("summary.md", "four"))?;
    ws.clone().revoke();
    ws.set_permission(Permission::Allow);
    assert!(!ws.is_active());
    assert!(proposal.commit(|| true).is_err());
    assert!(get(&ws, "files_list", json!({})).is_err());
    assert!(!path.exists());
    Ok(())
}

#[test]
fn concurrent_replacement_or_modified_content_cannot_reuse_a_proposal() -> Test {
    let dir = tempdir()?;
    let root = dir.path().join("Project");
    fs::create_dir(&root)?;
    let ws = Workspace::grant(&root, Permission::Ask)?;
    let path = root.join("summary.md");
    let creation = change(&ws, write("summary.md", "agent"))?;
    fs::write(&path, "user")?;
    assert!(creation.commit(|| true).is_err());
    let edit = change(&ws, write("summary.md", "agent"))?;
    fs::write(&path, "other")?;
    assert!(edit.commit(|| true).is_err());
    assert_eq!(fs::read_to_string(&path)?, "other");
    let delete = change(&ws, json!({"action":"delete","path":"summary.md"}))?;
    fs::rename(&path, root.join("before.md"))?;
    fs::write(&path, "other")?;
    assert!(delete.commit(|| true).is_err());
    let pending = change(&ws, write("summary.md", "agent"))?;
    fs::rename(&root, dir.path().join("Original"))?;
    fs::create_dir(&root)?;
    fs::write(&path, "other")?;
    assert!(pending.commit(|| true).is_err());
    assert!(get(&ws, "files_read", json!({"path":"summary.md"})).is_err());
    assert_eq!(fs::read_to_string(&path)?, "other");
    Ok(())
}

#[test]
fn direct_permission_still_requires_deliberate_destructive_approval() -> Test {
    let dir = tempdir()?;
    let ws = Workspace::grant(dir.path(), Permission::Allow)?;
    let create = change(&ws, write("draft.html", "<p>New</p>"))?;
    assert!(!create.requires_confirmation);
    create.commit(|| true)?;
    let edit = change(
        &ws,
        json!({"action":"edit","path":"draft.html","before":"New","after":"Updated"}),
    )?;
    assert!(!edit.requires_confirmation);
    edit.commit(|| true)?;
    assert!(change(&ws, write("draft.html", "replace everything"))?.requires_confirmation);
    change(&ws, json!({"action":"mkdir","path":"archive"}))?.commit(|| true)?;
    let mv = change(
        &ws,
        json!({"action":"move","path":"draft.html","to":"archive/report.html"}),
    )?;
    assert!(mv.requires_confirmation);
    let moved = mv.commit(|| true)?.artifact.unwrap();
    assert_eq!(moved.relative, "archive/report.html");
    assert_eq!(fs::read_to_string(&moved.path)?, "<p>Updated</p>");
    let delete = change(&ws, json!({"action":"delete","path":moved.relative}))?;
    assert!(delete.requires_confirmation && delete.diff.contains("Permanently"));
    delete.commit(|| true)?;
    assert!(!moved.path.exists());
    assert!(change(&ws, json!({"action":"delete","path":"archive"})).is_err());
    assert_eq!(
        json_result(&ws, "artifacts_list", json!({}))?["artifacts"],
        json!([])
    );
    Ok(())
}

#[test]
fn generated_dashboard_versions_user_controlled_reopening_and_card_restore() -> Test {
    let dir = tempdir()?;
    let root = dir.path().join("profile").join("artifacts").join("chat");
    let ws = Workspace::managed(&root)?;
    let Prepared::Change(create) = prepare(
        std::slice::from_ref(&ws),
        "files_change",
        &write("dashboard.html", "<h1>One</h1>"),
    )?
    else {
        panic!()
    };
    let art = create.commit(|| true)?.artifact.unwrap();
    assert_eq!(art.workspace, "artifacts");
    assert_eq!(art.path, root.join("dashboard.html"));
    assert!(!art.request_open);
    assert_eq!(verify_artifact(&art)?, b"<h1>One</h1>");
    let open = get(&ws, "artifacts_open", json!({"path":"dashboard.html"}))?;
    assert!(open.artifact.unwrap().request_open);
    let listing = json_result(&ws, "artifacts_list", json!({}))?;
    assert_eq!(listing["artifacts"][0]["digest"], art.digest);
    let mut latest = art.clone();
    for value in ["Two", "Three", "Four", "Five"] {
        let edit = change(&ws, write("dashboard.html", &format!("<h1>{value}</h1>")))?;
        assert!(!edit.requires_confirmation);
        latest = edit.commit(|| true)?.artifact.unwrap();
        assert_eq!(
            fs::read_to_string(&latest.path)?,
            format!("<h1>{value}</h1>")
        );
        assert!(verify_artifact(&art).is_err());
    }
    let destination = dir.path().join("saved.html");
    save_copy(&destination, &verify_artifact(&latest)?)?;
    assert!(save_copy(&destination, b"overwriting").is_err());
    assert_eq!(fs::read_to_string(&destination)?, "<h1>Five</h1>");
    ws.revoke();
    assert!(latest.path.exists());
    let other = Workspace::managed(&dir.path().join("other"))?;
    assert!(other.restore_artifact(&latest).is_err());
    let reopened = Workspace::managed(&root)?;
    assert!(
        get(
            &reopened,
            "artifacts_open",
            json!({"path":"dashboard.html"})
        )
        .is_err()
    );
    reopened.restore_artifact(&latest)?;
    assert!(
        get(
            &reopened,
            "artifacts_open",
            json!({"path":"dashboard.html"})
        )?
        .artifact
        .unwrap()
        .request_open
    );
    fs::write(&latest.path, "User changes")?;
    assert!(
        get(
            &reopened,
            "artifacts_open",
            json!({"path":"dashboard.html"})
        )
        .is_err()
    );
    assert!(reopened.restore_artifact(&latest).is_err());
    assert_eq!(fs::read_dir(&root)?.count(), 1);
    Ok(())
}

#[test]
fn opaque_snapshot_cache_and_documents_remain_independent() -> Test {
    let dir = tempdir()?;
    let cache = dir.path().join("Profile/Attachments");
    prepare_cache(&cache)?;
    let id = Uuid::new_v4();
    let path = cache.join(format!("{id}.snapshot"));
    let source = dir.path().join("customer.md");
    fs::write(&source, b"first")?;
    save_copy(&path, &read_snapshot(&source)?)?;
    fs::write(&source, b"later")?;
    assert_eq!(read_snapshot(&path)?, b"first");
    remove_snapshot(&cache, id)?;
    remove_snapshot(&cache, id)?;
    assert!(!path.exists());
    assert_eq!(fs::read(&source)?, b"later");
    assert!(save_copy(&cache.join("wrong.snapshot"), b"test").is_err());
    assert!(save_copy(&cache.join("run.exe"), b"MZ").is_err());
    Ok(())
}

#[test]
fn same_length_updates_publish_a_distinct_stamp_for_the_file_watcher() -> Test {
    let dir = tempdir()?;
    let ws = Workspace::managed(dir.path())?;
    let mut previous = None;
    for i in 0..12 {
        let html = format!("<main>Revision {i:03}</main>");
        let item = change(&ws, write("report.html", &html))?
            .commit(|| true)?
            .artifact
            .unwrap();
        let meta = fs::metadata(&item.path)?;
        let stamp = (meta.modified()?, meta.len());
        assert_ne!(
            previous,
            Some(stamp),
            "automatic reload would miss revision {i}"
        );
        previous = Some(stamp);
        assert_eq!(fs::read_to_string(&item.path)?, html);
    }
    Ok(())
}

#[test]
fn previews_and_artifact_receipts_omit_machine_local_paths() -> Test {
    let dir = tempdir()?;
    let root = dir.path().join("Reports");
    fs::create_dir(&root)?;
    let w = Workspace::grant(&root, Permission::Ask)?;
    let alias = Workspace::grant(&dir.path().join("reports"), Permission::ReadOnly)?;
    assert!(w.same_root(&alias));
    let mut args = write("revenue.md", "Summary");
    args["preview"] = json!(true);
    let preview = get(&w, "files_change", args)?;
    let marker = dir.path().file_name().unwrap().to_str().unwrap();
    assert!(!preview.text.contains(marker));
    let approved = change(&w, write("revenue.md", "Summary"))?.commit(|| true)?;
    let item = approved.artifact.unwrap();
    assert!(!approved.text.contains(marker));
    assert!(!serde_json::to_string(&item)?.contains(marker));
    assert!(!format!("{item:?}").contains(marker));
    Ok(())
}

#[test]
fn overlapping_replacements_and_existing_destination_are_ambiguous() -> Test {
    let dir = tempdir()?;
    let w = Workspace::grant(dir.path(), Permission::Allow)?;
    fs::write(dir.path().join("old.txt"), "øøø")?;
    fs::write(dir.path().join("new.txt"), "unchanged")?;
    assert!(
        change(
            &w,
            json!({"action":"edit","path":"old.txt","before":"øø","after":"one"})
        )
        .is_err()
    );
    assert!(change(&w, json!({"action":"move","path":"old.txt","to":"new.txt"})).is_err());
    assert!(
        change(
            &w,
            json!({"action":"create","path":"new.txt","content":"new"})
        )
        .is_err()
    );
    assert_eq!(fs::read_to_string(dir.path().join("old.txt"))?, "øøø");
    assert_eq!(fs::read_to_string(dir.path().join("new.txt"))?, "unchanged");
    Ok(())
}
