use super::*;
use crate::{CustomToolSpec, ToolSource};
use serde_json::json;

const KINETIC: &str = "https://thomasrohde.github.io/kinetic-studio";
const CANVAS: &str = "https://thomasrohde.github.io/ternlet/canvas/";

#[test]
fn application_grants_bind_to_a_project_not_sibling_paths_or_hosts() {
    for url in [
        KINETIC,
        "https://THOMASROHDE.github.io:443/kinetic-studio/",
        "https://thomasrohde.github.io/kinetic-studio/bike/scene?next=/ternlet/#a",
        "https://thomasrohde.github.io/%6Binetic%2dstudio/#/ternlet/canvas",
    ] {
        assert_eq!(application_scope(url).as_deref(), Some(KINETIC), "{url}");
        assert!(same_application(KINETIC, url), "{url}");
        assert!(scope_matches(KINETIC, url), "{url}");
    }
    for other in [
        CANVAS,
        "https://thomasrohde.github.io/",
        "https://thomasrohde.github.io/kinetic-studio-copy/",
        "https://thomasrohde.github.io/Kinetic-studio/",
        "https://thomasrohde.github.io:9443/kinetic-studio/",
        "http://thomasrohde.github.io/kinetic-studio/",
        "https://thomasrohde.github.io.example.com/kinetic-studio/",
        "https://thomasrohde.github.io./kinetic-studio/",
    ] {
        assert!(!scope_matches(KINETIC, other), "{other}");
        assert!(!same_application(KINETIC, other), "{other}");
        // A History API URL change from the sibling to the trusted path
        // does not change the document's controller-recorded application.
        assert!(!same_application(other, KINETIC), "{other}");
    }
    assert_eq!(
        application_scope(CANVAS).unwrap(),
        "https://thomasrohde.github.io/ternlet"
    );
    let origin = origin_scope(KINETIC).unwrap();
    assert!(application_scope(&origin).is_none());
    assert!(!same_application(&origin, &origin));
    assert!(scope_matches(&origin, CANVAS)); // explicit whole-origin choice
}

#[test]
fn shared_hosts_and_account_prefixes_do_not_default_to_origin_wide_trust() {
    for host in [
        "p.github.io",
        "p.gitlab.io",
        "p.codeberg.page",
        "p.atlassian.net",
        "docs.google.com",
        "outlook.office.com",
        "outlook.office365.com",
        "outlook.live.com",
        "google.com",
        "www.google.com",
    ] {
        let root = format!("https://{host}");
        assert!(application_scope(&root).is_none());
        let project = format!("{root}/App");
        assert_eq!(
            application_scope(&format!("{project}/page")).as_ref(),
            Some(&project)
        );
    }
    let docs = "https://docs.google.com/u/2/document";
    assert!(same_application(docs, &format!("{docs}/d/123/edit")));
    assert!(!same_application(
        docs,
        "https://docs.google.com/u/2/spreadsheets"
    ));
    assert!(!same_application(
        docs,
        "https://docs.google.com/u/1/document"
    ));
    for url in ["https://docs.google.com/u", "https://docs.google.com/u/2/"] {
        assert_eq!(application_scope(url), None);
    }
}

#[test]
fn origins_are_canonical_and_manual_path_scopes_are_segment_sensitive() {
    for (url, key) in [
        (
            "HTTPS://EXAMPLE.COM:443/tool?a=2#app",
            "https://example.com",
        ),
        ("http://example.com:80/Example", "http://example.com"),
        ("https://[::1]:9443/A/b", "https://[::1]:9443"),
        ("https://bücher.example/a", "https://xn--bcher-kva.example"),
    ] {
        assert_eq!(origin_scope(url).as_deref(), Some(key));
        assert_eq!(application_scope(url).as_deref(), Some(key));
        assert!(scope_matches(key, url));
    }
    let key = normalize_scope("https://EXAMPLE.com:443/a/B%C3%B8ger/").unwrap();
    assert_eq!(key, "https://example.com/a/B%C3%B8ger");
    assert_eq!(normalize_scope(&key).as_ref(), Some(&key));
    assert!(scope_matches(
        &key,
        "https://example.com/a/Bøger/side#chapter"
    ));
    assert!(scope_matches(&key, "https://example.com/a/B%c3%b8ger"));
    assert!(!scope_matches(&key, "https://example.com/a/bøger/page"));
    assert!(!scope_matches(&key, "https://example.com/a/Bøger2"));
    assert!(!scope_matches(
        "https://example.com/a?b=1",
        "https://example.com/a"
    ));
    assert!(normalize_scope("https://example.com/a#b").is_none());
}

#[test]
fn blocks_survive_ambiguous_suffixes_without_extending_grants() {
    let origin = "https://thomasrohde.github.io";
    for path in [
        "/kinetic-studio/report;v=1",
        "/kinetic-studio//report",
        "/%6binetic-studio/50%25",
        "/kinetic-studio/bad%xx",
        "/kinetic-studio/%2Fpath",
        "/kinetic-studio%2fother",
        "/kinetic-studio;v=1",
        "//kinetic-studio",
    ] {
        let url = format!("{origin}{path}");
        assert!(denial_matches(KINETIC, &url), "{url}");
        assert!(denial_matches(origin, &url), "{url}");
        assert!(!scope_matches(KINETIC, &url), "{url}");
    }
    let directory = format!("{KINETIC}/reports");
    for target in [
        "https://THOMASROHDE.github.io:443/kinetic-studio/reports?x=3#page",
        "https://user@thomasrohde.github.io/kinetic-studio/reports/",
        "https://thomasrohde.github.io/kinetic-studio/%72eports//item",
    ] {
        assert!(denial_matches(&directory, target), "{target}");
    }
    for other in [
        CANVAS,
        KINETIC,
        "https://thomasrohde.github.io/ternlet//other",
        "https://thomasrohde.github.io/kinetic-studio/Reports//other",
        "https://thomasrohde.github.io/kinetic-studio/reports-copy/bad%xx",
        "https://thomasrohde.github.io:9443/kinetic-studio/reports//other",
        "https://thomasrohde.github.io.example.com/kinetic-studio/reports/",
        "http://thomasrohde.github.io/kinetic-studio/reports/",
    ] {
        assert!(!denial_matches(&directory, other), "{other}");
    }
}

#[test]
fn invalid_scopes_never_fall_back_to_broader_grants() {
    for raw in [
        "file:///C:/workspace/report.html",
        "about:blank",
        "data:text/plain,abc",
        "https:///example.com",
        "//example.com/path",
        "https://user@example.com/",
        "https://user:pass@example.com/",
        " https://example.com/",
        "https://@example.com",
        "http://example.com:99999/",
        "https://example.com\\path",
        "https://example.com/a\nb",
    ] {
        assert!(origin_scope(raw).is_none(), "{raw}");
        assert!(normalize_scope(raw).is_none(), "{raw}");
        assert!(!scope_matches(raw, raw), "{raw}");
    }
    for suffix in [
        "/..", "/.", "/%2E.", "/%2e%2E/", "/%2E", "/a/../", "//", "/a//b", "/a%2fb", "/%5C",
        "/%252F", "/%23", "/%3f", "/%00", "/a%0Ab", "/%ff", "/%c0%af", "/a%", "/%1", "/%xx",
        "/path;x",
    ] {
        let url = format!("{KINETIC}{suffix}");
        assert!(normalize_scope(&url).is_none(), "{url}");
        assert!(application_scope(&url).is_none(), "{url}");
        assert!(!scope_matches(KINETIC, &url), "{url}");
        assert!(!scope_matches(&url, KINETIC), "{url}");
    }
}

fn descriptor() -> ToolDescriptor {
    serde_json::from_value(json!({
        "name":"scene_apply",
        "description":"Edit a scene",
        "source":"imperativeDocument",
        "inputSchema":{"type":"object","properties":{"op":{"type":"string","enum":["a","b"]}}},
        "outputSchema":{"type":"object"},
        "annotations":{"readOnlyHint":false,"destructiveHint":false},
        "registrationId":"0123456789abcdef0123456789abcdef:1"
    }))
    .unwrap()
}

#[test]
fn durable_fingerprints_are_stable_across_rescan_and_document_but_cover_the_definition() {
    let original = descriptor();
    let fingerprint = tool_identity(&original, None);
    assert_eq!(fingerprint.len(), 64);
    let mut next = original.clone();
    next.origin = "https://other.invalid".into();
    next.registration_id = "0123456789abcdef0123456789abcdef:2".into();
    next.input_schema =
        json!({"properties":{"op":{"enum":["a","b"],"type":"string"}},"type":"object"});
    assert_ne!(next, original);
    assert_eq!(tool_identity(&next, None), fingerprint);
    let changes: &[fn(&mut ToolDescriptor)] = &[
        |d| d.name.push('_'),
        |d| d.description.clear(),
        |d| d.source = ToolSource::ImperativeNavigatorLegacy,
        |d| d.input_schema["properties"]["op"]["enum"] = json!(["b", "a"]),
        |d| d.output_schema = None,
        |d| d.annotations.destructive_hint = Some(true),
        |d| d.annotations.open_world_hint = Some(true),
        |d| d.annotations.read_only_hint = Some(true),
        |d| d.auto_submit = true,
    ];
    for change in changes {
        let mut edited = original.clone();
        change(&mut edited);
        assert_ne!(tool_identity(&edited, None), fingerprint);
    }
}

#[test]
fn document_ids_and_custom_code_bind_live_registrations() {
    let mut tool = descriptor();
    let document = "0123456789abcdef0123456789abcdef";
    assert!(tool.belongs_to_document(document));
    assert!(!tool.belongs_to_document("0123456789abcdef0123456789abcdeb"));
    for suffix in ["", "0", "00001", "+1", "-1", "1:2", "18446744073709551616"] {
        tool.registration_id = format!("{document}:{suffix}");
        assert!(!tool.belongs_to_document(document));
    }
    let mut spec = CustomToolSpec {
        name: "inspect".into(),
        description: "Inspect".into(),
        input_schema: json!({"type":"object"}),
        annotations: Default::default(),
        code: "return document.title".into(),
    };
    let a = spec.to_descriptor(KINETIC);
    assert_eq!(a.registration_id, tool_identity(&a, Some(&spec.code)));
    assert_eq!(a, spec.to_descriptor(KINETIC));
    assert!(!a.belongs_to_document(document));
    spec.code = "return document.body.innerText".into();
    let b = spec.to_descriptor(KINETIC);
    assert_ne!(a, b);
    assert_ne!(a.registration_id, b.registration_id);
    assert!(!serde_json::to_string(&b).unwrap().contains(&spec.code));
}
