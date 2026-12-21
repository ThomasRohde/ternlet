use super::*;
use serde_json::json;
fn sample() -> Package {
    serde_json::from_value(json!({"sdk":1,"manifest":{"name":"Atlas","description":"An organizer","permissions":["storage"]},"files":{"html":"<main>Reader</main>"}})).unwrap()
}

fn installed_reader(lib: &mut Library) -> (SiteView, ReadTrust) {
    let mut pkg = sample();
    pkg.manifest.scope = Some("https://news.ycombinator.com".into());
    pkg.manifest.tools = serde_json::from_value(json!([
        {"name":"list_stories","custom":true},
        {"name":"get_item","custom":true},
        {"name":"save_item","custom":true,"write":true},
        {"name":"native_read"}
    ]))
    .unwrap();
    let pins: Pins = pkg
        .manifest
        .tools
        .iter()
        .map(|t| (t.name.clone(), format!("pin-{}", t.name)))
        .collect();
    let id = lib.create(pkg).unwrap();
    let view = SiteView { id, version: 1 };
    let trust = ReadTrust {
        tools: pins
            .iter()
            .filter(|(k, _)| matches!(k.as_str(), "list_stories" | "get_item"))
            .map(|(k, v)| (k.clone(), v.clone()))
            .collect(),
        on_open: Some(StartRead {
            tool: "list_stories".into(),
            button: "load".into(),
            label: "Load stories".into(),
            enabled: true,
        }),
    };
    assert!(lib.set_trusted_reads(view, 1, Some(trust.clone())).is_err());
    lib.install(id, 1, 1, pins).unwrap();
    (view, trust)
}

#[test]
fn read_trust_is_private_to_one_installed_revision_and_separate_from_default_view() {
    let profile = tempfile::tempdir().unwrap();
    let mut lib = Library::load(profile.path());
    let (view, trust) = installed_reader(&mut lib);
    let scope = "https://news.ycombinator.com";
    let source = lib.get(view.id).unwrap().find(1).unwrap().package.clone();
    lib.set_default(view, true).unwrap();
    assert_eq!(lib.trusted_reads(view), None);
    lib.set_trusted_reads(view, 2, Some(trust.clone())).unwrap();
    let mut lib = Library::load(profile.path());
    assert_eq!(lib.trusted_reads(view), Some(&trust));
    assert_eq!(lib.default_for(scope), Some(view));
    assert_eq!(lib.trusted_reads(SiteView { version: 2, ..view }), None);
    assert_eq!(
        Library::load(tempfile::tempdir().unwrap().path()).trusted_reads(view),
        None
    );
    assert_eq!(lib.get(view.id).unwrap().find(1).unwrap().package, source);
    let copy = lib.create(source.clone()).unwrap();
    let pins = lib.get(view.id).unwrap().grant.clone().unwrap();
    lib.install(copy, 1, 1, pins.clone()).unwrap();
    assert!(
        lib.trusted_reads(SiteView {
            id: copy,
            version: 1
        })
        .is_none()
    );
    lib.edit(view.id, 2, source).unwrap();
    let mut lib = Library::load(profile.path());
    assert_eq!(lib.trusted_reads(view), Some(&trust));
    assert!(lib.set_trusted_reads(view, 2, None).is_err());
    let mut manual = trust.clone();
    manual.on_open.as_mut().unwrap().enabled = false;
    lib.set_trusted_reads(view, 3, Some(manual.clone()))
        .unwrap();
    let mut lib = Library::load(profile.path());
    assert_eq!(lib.trusted_reads(view), Some(&manual));
    lib.set_trusted_reads(view, 3, None).unwrap();
    let mut lib = Library::load(profile.path());
    assert_eq!(lib.trusted_reads(view), None);
    assert_eq!(lib.default_for(scope), Some(view));
    lib.set_trusted_reads(view, 3, Some(trust)).unwrap();
    lib.install(view.id, 3, 3, pins.clone()).unwrap();
    assert_eq!(
        lib.trusted_reads(SiteView {
            id: view.id,
            version: 3
        }),
        None
    );
    lib.install(view.id, 4, 1, pins).unwrap();
    assert_eq!(Library::load(profile.path()).trusted_reads(view), None);
}

#[test]
fn invalid_or_revoked_script_trust_cannot_return_after_restart() {
    let profile = tempfile::tempdir().unwrap();
    let mut lib = Library::load(profile.path());
    let (view, trust) = installed_reader(&mut lib);
    let pins = lib.get(view.id).unwrap().grant.clone().unwrap();
    for (name, pin) in [
        ("save_item", "pin-save_item"),
        ("native_read", "pin-native_read"),
        ("missing", "x"),
        ("get_item", "wrong"),
    ] {
        let mut bad = trust.clone();
        bad.tools.insert(name.into(), pin.into());
        assert!(lib.set_trusted_reads(view, 2, Some(bad)).is_err());
    }
    let mut bad = trust.clone();
    bad.on_open.as_mut().unwrap().button = "body button".into();
    assert!(lib.set_trusted_reads(view, 2, Some(bad)).is_err());
    let mut bad = trust.clone();
    bad.on_open.as_mut().unwrap().tool = "save_item".into();
    assert!(lib.set_trusted_reads(view, 2, Some(bad)).is_err());
    lib.set_trusted_reads(view, 2, Some(trust.clone())).unwrap();
    let path = lib
        .root
        .join("preferences/reads")
        .join(format!("{}.json", view.id));
    let stale = fs::read(&path).unwrap();
    fs::write(&path, "{").unwrap();
    let recovered = Library::load(profile.path());
    assert!(recovered.trusted_reads(view).is_none());
    assert!(recovered.get(view.id).unwrap().enabled);
    lib.access(view.id, 2, false, false).unwrap();
    lib.access(view.id, 3, true, false).unwrap();
    fs::write(&path, &stale).unwrap();
    let mut lib = Library::load(profile.path());
    assert_eq!(lib.trusted_reads(view), None);
    lib.set_trusted_reads(view, 4, Some(trust.clone())).unwrap();
    lib.access(view.id, 4, false, true).unwrap();
    lib.install(view.id, 5, 1, pins.clone()).unwrap();
    assert_eq!(Library::load(profile.path()).trusted_reads(view), None);
    lib.set_trusted_reads(view, 6, Some(trust.clone())).unwrap();
    let mut updated = pins;
    updated.insert("get_item".into(), "another-script".into());
    lib.install(view.id, 6, 1, updated).unwrap();
    fs::write(&path, stale).unwrap();
    let mut lib = Library::load(profile.path());
    assert!(lib.trusted_reads(view).is_none());
    assert!(lib.set_trusted_reads(view, 7, Some(trust)).is_err());
    lib.remove(view.id, 7, true).unwrap();
    assert_eq!(Library::load(profile.path()).trusted_reads(view), None);
}

fn install_for_site(lib: &mut Library, scope: &str) -> SiteView {
    let mut pkg = sample();
    pkg.manifest.scope = Some(scope.into());
    let id = lib.create(pkg).unwrap();
    let view = SiteView { id, version: 1 };
    assert!(
        lib.set_default(view, true).is_err(),
        "drafts cannot auto-start"
    );
    lib.install(id, 1, 1, Pins::new()).unwrap();
    view
}

#[test]
fn site_views_are_native_profile_choices_and_scopes_do_not_expand() {
    let profile = tempfile::tempdir().unwrap();
    let mut lib = Library::load(profile.path());
    let browser = lib.create(sample()).unwrap();
    lib.install(browser, 1, 1, Pins::new()).unwrap();
    assert!(
        lib.set_default(
            SiteView {
                id: browser,
                version: 1
            },
            true
        )
        .is_err()
    );
    let root = "https://example.org";
    let section = "https://example.org/read";
    let first = install_for_site(&mut lib, root);
    let another = install_for_site(&mut lib, root);
    let nested = install_for_site(&mut lib, section);
    let source = fs::read(lib.path(first.id)).unwrap();
    assert!(lib.matching_view(|_| true).is_none());
    lib.set_default(first, true).unwrap();
    lib.set_default(nested, true).unwrap();
    assert_eq!(fs::read(lib.path(first.id)).unwrap(), source);
    let mut lib = Library::load(profile.path());
    let lookup = |url: &str| lib.matching_view(|s| scope_matches(s, url));
    assert_eq!(
        lookup("https://example.org/read/22?mode=test"),
        Some(nested)
    );
    assert_eq!(lookup("https://example.org/reader"), Some(first));
    assert_eq!(lookup("https://example.org.example.com/read"), None);
    assert_eq!(lookup("http://example.org/read"), None);
    lib.set_default(another, true).unwrap();
    assert!(lib.set_default(first, false).is_err());
    assert_eq!(lib.default_for(root), Some(another));
    lib.set_default(another, false).unwrap();
    let lib = Library::load(profile.path());
    assert_eq!(lib.default_for(root), None);
    assert_eq!(lib.default_for(section), Some(nested));
    let other = tempfile::tempdir().unwrap();
    assert!(
        Library::load(other.path())
            .matching_view(|_| true)
            .is_none()
    );
}

#[test]
fn drafts_keep_the_installed_view_but_rollback_and_reenabling_do_not_revive_it() {
    let profile = tempfile::tempdir().unwrap();
    let mut lib = Library::load(profile.path());
    let scope = "https://news.ycombinator.com";
    let view = install_for_site(&mut lib, scope);
    let id = view.id;
    lib.set_default(view, true).unwrap();
    let mut next = lib.get(id).unwrap().find(1).unwrap().package.clone();
    next.files.html.push_str("<footer>Version two</footer>");
    lib.edit(id, 2, next).unwrap();
    let mut lib = Library::load(profile.path());
    assert_eq!(lib.default_for(scope), Some(view));
    assert!(lib.set_default(SiteView { id, version: 3 }, true).is_err());
    lib.install(id, 3, 3, Pins::new()).unwrap();
    assert_eq!(lib.default_for(scope), None);
    assert!(lib.set_default(view, true).is_err());
    lib.install(id, 4, 1, Pins::new()).unwrap();
    assert_eq!(lib.default_for(scope), None);
    lib.set_default(view, true).unwrap();
    lib.access(id, 5, false, false).unwrap();
    assert!(lib.set_default(view, true).is_err());
    lib.access(id, 6, true, false).unwrap();
    assert_eq!(lib.default_for(scope), None);
    lib.set_default(view, true).unwrap();
    lib.access(id, 7, false, true).unwrap();
    assert_eq!(lib.default_for(scope), None);
    lib.install(id, 8, 1, Pins::new()).unwrap();
    lib.set_default(view, true).unwrap();
    lib.remove(id, 9, true).unwrap();
    assert_eq!(lib.default_for(scope), None);
    assert_eq!(Library::load(profile.path()).default_for(scope), None);
}

#[test]
fn stale_or_unwritable_site_view_preferences_never_block_revocation() {
    let profile = tempfile::tempdir().unwrap();
    let mut lib = Library::load(profile.path());
    let scope = "https://example.org";
    let view = install_for_site(&mut lib, scope);
    lib.set_default(view, true).unwrap();
    let path = lib.site_views_path();
    let stale = fs::read(&path).unwrap();
    fs::remove_file(&path).unwrap();
    fs::create_dir(&path).unwrap();
    assert!(lib.set_default(view, false).is_err());
    lib.access(view.id, 2, false, true).unwrap();
    assert_eq!(lib.default_for(scope), None);
    lib.install(view.id, 3, 1, Pins::new()).unwrap();
    fs::remove_dir(&path).unwrap();
    fs::write(&path, stale).unwrap();
    assert_eq!(Library::load(profile.path()).default_for(scope), None);
    fs::write(&path, "{").unwrap();
    let mut lib = Library::load(profile.path());
    assert!(lib.damaged_views);
    assert_eq!(lib.damaged, 0);
    assert!(lib.set_default(view, true).is_err());
    lib.access(view.id, 4, false, true).unwrap();
    assert_eq!(fs::read_to_string(path).unwrap(), "{");
}

#[test]
fn scoped_packages_validate_sources_and_capabilities() {
    let mut p = sample();
    p.manifest.fields.insert("title".into(), "h1".into());
    assert!(p.validate().is_err());
    for scope in [
        "https://a.github.io",
        "http://example.org",
        "https://u:pw@example.org",
        "file:///D:/books",
        "https://canvas.ternlet.invalid",
        "https://a.github.io/books/..",
        "https://a.github.io/books?user=1",
    ] {
        p.manifest.scope = Some(scope.into());
        assert!(p.validate().is_err(), "{scope}");
    }
    for scope in [
        "https://a.github.io/books",
        "http://127.0.0.1:3123",
        "https://example.org",
    ] {
        p.manifest.scope = Some(scope.into());
        p.validate().unwrap();
    }
    p.manifest.permissions.insert(Capability::Tabs);
    assert!(p.validate().is_err());
    assert!(Package::parse(r#"{"sdk":1,"grant":{},"manifest":{"name":"Bad","description":"bad"},"files":{"html":"hi"}}"#).is_err());
}

#[test]
fn drafts_revisions_and_restart_keep_data_apart() {
    let profile = tempfile::tempdir().unwrap();
    let mut lib = Library::load(profile.path());
    let p = sample();
    let id = lib.create(p.clone()).unwrap();
    let data = Data::from([("shortlist".into(), json!([42]))]);
    assert!(lib.store(id, &data).is_err());
    lib.install(id, 1, 1, Pins::new()).unwrap();
    lib.store(id, &data).unwrap();
    let next = p
        .change(&json!([{"file":"html","find":"Reader","text":"Atlas"}]))
        .unwrap();
    assert!(
        p.change(&json!([{"file":"html","find":"a","text":"!"}]))
            .is_err()
    );
    assert!(lib.edit(id, 1, next.clone()).is_err());
    lib.edit(id, 2, next.clone()).unwrap();
    assert_eq!(lib.get(id).unwrap().installed.as_ref().unwrap().package, p);
    lib.install(id, 3, 3, Pins::new()).unwrap();
    let mut lib = Library::load(profile.path());
    assert_eq!(lib.read_data(id).unwrap(), data);
    assert_eq!(
        lib.get(id).unwrap().installed.as_ref().unwrap().package,
        next
    );
    lib.install(id, 4, 1, Pins::new()).unwrap();
    assert_eq!(lib.get(id).unwrap().installed.as_ref().unwrap().package, p);
    lib.access(id, 5, false, true).unwrap();
    assert!(lib.access(id, 6, true, false).is_err());
    assert!(lib.store(id, &Data::new()).is_err());
    let remix = lib.create(p.clone()).unwrap();
    assert_eq!(lib.read_data(remix).unwrap(), Data::new());
    let mut incompatible = p;
    incompatible.manifest.data_version = 2;
    lib.edit(id, 6, incompatible).unwrap();
    assert!(lib.install(id, 7, 7, Pins::new()).is_err());
    assert_eq!(lib.read_data(id).unwrap(), data);
    lib.remove(id, 7, false).unwrap();
    let mut lib = Library::load(profile.path());
    assert!(lib.get(id).unwrap().latest().is_none());
    assert_eq!(lib.read_data(id).unwrap(), data);
    lib.remove(id, 8, true).unwrap();
    assert!(lib.get(id).is_err());
    assert!(lib.read_data(id).unwrap().is_empty());
}

#[test]
fn failures_do_not_publish_changes() {
    let profile = tempfile::tempdir().unwrap();
    let mut lib = Library::load(profile.path());
    let id = lib.create(sample()).unwrap();
    let path = lib.path(id);
    fs::write(&path, "{").unwrap();
    let broken = Library::load(profile.path());
    assert_eq!(broken.damaged, 1);
    assert!(broken.get(id).is_err());
    assert_eq!(fs::read_to_string(&path).unwrap(), "{");
    lib.root = path;
    assert!(lib.install(id, 1, 1, Pins::new()).is_err());
    assert_eq!(lib.get(id).unwrap().revision, 1);
    assert!(lib.get(id).unwrap().installed.is_none());
}

fn shipped(folder: &str) -> Package {
    let path = Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("../../examples/extensions")
        .join(folder);
    let source = |file: &str| fs::read_to_string(path.join(file)).unwrap();
    Package {
        sdk: 1,
        manifest: serde_json::from_str(&source("manifest.json")).unwrap(),
        files: Files {
            html: source("panel.html"),
            css: source("panel.css"),
            js: source("panel.js"),
        },
    }
}

#[test]
fn shipped_examples_use_the_portable_contract() {
    for folder in ["studio", "workspace", "property"] {
        let package = shipped(folder);
        let exported = serde_json::to_string(&package).unwrap();
        assert_eq!(Package::parse(&exported).unwrap(), package);
        let root = tempfile::tempdir().unwrap();
        let mut library = Library::load(root.path());
        let id = library.create(package).unwrap();
        let imported = library.get(id).unwrap();
        assert!(
            imported.draft.is_some() && imported.installed.is_none() && imported.grant.is_none()
        );
        assert!(library.read_data(id).unwrap().is_empty());
    }
}

#[test]
fn startup_loads_installed_sources_independently_of_private_data() {
    let dir = tempfile::tempdir().unwrap();
    let mut lib = Library::load(dir.path());
    for count in 0..=2 {
        // Time just the library path, apart from process and renderer startup.
        // Record an observation without imposing a machine-dependent time limit.
        let mut elapsed = Vec::new();
        for _ in 0..21 {
            let start = std::time::Instant::now();
            let loaded = Library::load(dir.path());
            elapsed.push(start.elapsed());
            assert_eq!(loaded.items.len(), count);
            assert_eq!(loaded.damaged, 0);
            assert!(
                loaded
                    .items
                    .values()
                    .all(|r| r.enabled && r.grant.is_some())
            );
        }
        elapsed.sort();
        eprintln!("Library::load, {count} installed, median {:?}", elapsed[10]);
        if let Some(name) = ["property", "workspace"].get(count) {
            let id = lib.create(shipped(name)).unwrap();
            lib.install(id, 1, 1, Pins::new()).unwrap();
            lib.store(id, &Data::new()).unwrap();
            fs::write(lib.data_path(id), b"{incomplete").unwrap();
            assert!(lib.read_data(id).is_err());
        }
    }
    for id in lib.items.keys() {
        assert_eq!(fs::read(lib.data_path(*id)).unwrap(), b"{incomplete");
    }
}

#[test]
fn updates_never_borrow_grants_and_failed_migrations_leave_installed_version() {
    let root = tempfile::tempdir().unwrap();
    let mut lib = Library::load(root.path());
    let mut package = sample();
    package.manifest.scope = Some("https://example.org".into());
    let id = lib.create(package.clone()).unwrap();
    lib.install(id, 1, 1, Pins::new()).unwrap();
    let data = Data::from([("notes".into(), json!("keep private"))]);
    lib.store(id, &data).unwrap();
    package.manifest.tools.push(Tool {
        name: "inspect".into(),
        custom: false,
        write: false,
        reads: vec![json!({})],
    });
    lib.edit(id, 2, package.clone()).unwrap();
    assert!(lib.install(id, 3, 3, Pins::new()).is_err());
    let pins = Pins::from([("inspect".into(), "reviewed-identity".into())]);
    lib.install(id, 3, 3, pins.clone()).unwrap();
    let export =
        serde_json::to_string(&lib.get(id).unwrap().installed.as_ref().unwrap().package).unwrap();
    assert!(!export.contains("keep private") && !export.contains("reviewed-identity"));
    package.manifest.data_version = 2;
    lib.edit(id, 4, package).unwrap();
    assert!(lib.install(id, 5, 5, pins).is_err());
    let mut lib = Library::load(root.path());
    assert_eq!(lib.read_data(id).unwrap(), data);
    assert_eq!(lib.get(id).unwrap().installed.as_ref().unwrap().revision, 3);
    lib.access(id, 5, false, false).unwrap();
    assert!(lib.store(id, &Data::new()).is_err());
    lib.access(id, 6, true, false).unwrap();
    lib.store(id, &data).unwrap();
    lib.access(id, 7, false, true).unwrap();
    assert!(lib.store(id, &Data::new()).is_err());
    assert_eq!(lib.read_data(id).unwrap(), data);
}

#[test]
fn profiles_storage_limits_and_tombstones_are_independent() {
    let (a, b) = (tempfile::tempdir().unwrap(), tempfile::tempdir().unwrap());
    let mut first = Library::load(a.path());
    let id = first.create(sample()).unwrap();
    first.install(id, 1, 1, Pins::new()).unwrap();
    let data = Data::from([("private".into(), json!(true))]);
    first.store(id, &data).unwrap();
    let other = Library::load(b.path());
    assert!(other.get(id).is_err() && other.read_data(id).unwrap().is_empty());
    for candidate in [
        Data::from([("__proto__".into(), json!(null))]),
        Data::from([("large".into(), json!("x".repeat(MAX_DATA)))]),
        (0..129).map(|i| (i.to_string(), json!(1))).collect(),
    ] {
        assert!(first.store(id, &candidate).is_err());
    }
    assert_eq!(first.read_data(id).unwrap(), data);
    first.remove(id, 2, false).unwrap();
    let mut first = Library::load(a.path());
    let saved = first.get(id).unwrap();
    assert!(saved.latest().is_none() && !saved.enabled && saved.grant.is_none());
    assert_eq!(first.read_data(id).unwrap(), data);
    first.remove(id, 3, true).unwrap();
    assert!(!first.data_path(id).exists() && !first.path(id).exists());
}

#[test]
fn malformed_edits_and_broad_tool_reads_are_rejected() {
    let mut p = sample();
    assert!(
        p.change(&json!([{"file":"css","text":"h2{}"},{"file":"js","find":"absent","text":"bad"}]))
            .is_err()
    );
    assert!(p.files.css.is_empty());
    assert!(p.change(&json!([{"file":"html","text":""}])).is_err());
    p.manifest.scope = Some("https://example.org".into());
    let mut t = Tool {
        name: "inspect".into(),
        reads: vec![json!({"page":1})],
        write: false,
        custom: false,
    };
    p.manifest.tools = vec![t.clone()];
    p.validate().unwrap();
    t.custom = true;
    p.manifest.tools = vec![t.clone()];
    assert!(p.validate().is_err());
    t.custom = false;
    t.write = true;
    p.manifest.tools = vec![t.clone()];
    assert!(p.validate().is_err());
    t.reads.clear();
    p.manifest.tools = vec![t.clone(), t];
    assert!(p.validate().is_err());
    p.manifest.tools.clear();
    p.files.css = "x".repeat(MAX_SOURCE);
    assert!(p.validate().is_err());
}
