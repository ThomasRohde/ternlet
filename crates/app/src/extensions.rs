//! Pure package and profile operations. No browser, webview or agent authority.
use crate::storage;
use serde::{Deserialize, Serialize};
use serde_json::Value;
use std::{
    collections::{BTreeMap, BTreeSet},
    fs,
    path::{Path, PathBuf},
};
use uuid::Uuid;
use webmcp_protocol::permissions::{
    application_scope, normalize_scope, origin_scope, scope_matches,
};

mod trusted_reads;
pub use trusted_reads::{ReadTrust, StartRead};

pub type Result<T> = std::result::Result<T, String>;
pub type Data = BTreeMap<String, Value>;
pub type Pins = BTreeMap<String, String>;
const MAX_SOURCE: usize = 512 * 1024;
const MAX_RECORD: usize = 8 * 1024 * 1024;
const MAX_DATA: usize = 512 * 1024;
const MAX_APPS: usize = 64;
const HISTORY: usize = 8;

#[derive(Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Debug, Serialize, Deserialize)]
pub enum Capability {
    #[serde(rename = "storage")]
    Storage,
    #[serde(rename = "tabs.read")]
    Tabs,
    #[serde(rename = "tabs.activate")]
    Activate,
    #[serde(rename = "tabs.open")]
    Open,
    #[serde(rename = "agent.draft")]
    Agent,
}

impl Capability {
    pub fn label(self) -> &'static str {
        match self {
            Self::Storage => "Save settings and data for this extension",
            Self::Tabs => "Read regular web tab titles and addresses",
            Self::Activate => "Switch to a regular web tab",
            Self::Open => "Ask before opening web addresses",
            Self::Agent => "Offer a prompt for you to review and send",
        }
    }
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields, rename_all = "camelCase")]
pub struct Tool {
    pub name: String,
    #[serde(default)]
    pub custom: bool,
    #[serde(default)]
    pub write: bool,
    /// Only these fixed read calls may run without a per-call review.
    #[serde(default)]
    pub reads: Vec<Value>,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields, rename_all = "camelCase")]
pub struct Manifest {
    pub name: String,
    pub description: String,
    #[serde(default)]
    pub scope: Option<String>,
    #[serde(default)]
    pub permissions: BTreeSet<Capability>,
    #[serde(default)]
    pub fields: BTreeMap<String, String>,
    /// CSS selector for links eligible for the public article reader.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub article_links: Option<String>,
    #[serde(default)]
    pub tools: Vec<Tool>,
    #[serde(default)]
    pub toolbar: bool,
    #[serde(default)]
    pub context_menu: bool,
    #[serde(default)]
    pub command: Option<String>,
    #[serde(default = "one")]
    pub data_version: u32,
}
fn one() -> u32 {
    1
}

#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Files {
    pub html: String,
    #[serde(default)]
    pub css: String,
    #[serde(default)]
    pub js: String,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Package {
    pub sdk: u32,
    pub manifest: Manifest,
    pub files: Files,
}

pub fn safe_label(label: &str, max: usize) -> bool {
    !label.trim().is_empty()
        && label.len() <= max
        && !label.chars().any(|c| {
            c.is_control() || matches!(c, '\u{202a}'..='\u{202e}' | '\u{2066}'..='\u{2069}')
        })
}

pub fn regular_url(url: &str) -> bool {
    origin_scope(url).is_some()
        && reqwest::Url::parse(url).ok().is_some_and(|parsed| {
            parsed.host_str().is_some_and(|host| {
                let host = host.trim_end_matches('.');
                host != "ternlet.invalid" && !host.ends_with(".ternlet.invalid")
            })
        })
}

fn site_scope(scope: &str) -> bool {
    normalize_scope(scope).as_deref() == Some(scope)
        && application_scope(scope).is_some_and(|app| scope_matches(&app, scope))
        && regular_url(scope)
        && (scope.starts_with("https://")
            || origin_scope(scope).is_some_and(|o| {
                matches!(
                    o.split("://").nth(1).and_then(|a| a.split(':').next()),
                    Some("127.0.0.1" | "localhost")
                )
            }))
}

impl Package {
    pub fn validate(&self) -> Result<()> {
        let m = &self.manifest;
        if self.sdk != 1 || m.data_version == 0 {
            return Err("Use SDK 1 and a positive dataVersion.".into());
        }
        if !safe_label(&m.name, 64)
            || !safe_label(&m.description, 320)
            || m.command.as_deref().is_some_and(|s| !safe_label(s, 80))
        {
            return Err("Provide a short name (64 bytes), description (320) and optional command (80), each on one line.".into());
        }
        if self.files.html.trim().is_empty() || size(self)? > MAX_SOURCE {
            return Err("Include HTML and keep the package below 512 KiB.".into());
        }
        if let Some(scope) = &m.scope {
            if scope.len() > 512 || !site_scope(scope) {
                return Err("Use the exact HTTPS application scope or local loopback origin, without a trailing slash, query or fragment.".into());
            }
            if m.permissions.iter().any(|p| {
                matches!(
                    p,
                    Capability::Tabs | Capability::Activate | Capability::Open
                )
            }) {
                return Err("A site companion cannot request browser-wide tab access.".into());
            }
        } else if !m.fields.is_empty() || !m.tools.is_empty() || m.article_links.is_some() {
            return Err("Website fields and tools need a site scope.".into());
        }
        if m.article_links.as_ref().is_some_and(|s| !safe_label(s, 240)) {
            return Err("Choose a short selector for article links.".into());
        }
        if m.fields.len() > 32 || m.fields.iter().any(|(k, v)| !key(k) || !safe_label(v, 240)) {
            return Err("Use up to 32 named text fields with short CSS selectors.".into());
        }
        let mut names = BTreeSet::new();
        if m.tools.len() > 16
            || m.tools.iter().any(|t| {
                !key(&t.name)
                    || !names.insert(&t.name)
                    || t.reads.len() > 8
                    || (!t.reads.is_empty() && (t.write || t.custom))
                    || t.reads
                        .iter()
                        .any(|args| !args.is_object() || args.to_string().len() > 1024)
            })
        {
            return Err("Use up to 16 unique tools. Only native reads can declare fixed argument objects (up to 8 per tool).".into());
        }
        Ok(())
    }

    pub fn parse(json: &str) -> Result<Self> {
        if json.len() > MAX_SOURCE * 2 {
            return Err("Package is too large.".into());
        }
        let pkg: Self = serde_json::from_str(json).map_err(|e| format!("Invalid package: {e}"))?;
        pkg.validate()?;
        Ok(pkg)
    }

    pub fn change(&self, changes: &Value) -> Result<Self> {
        let mut after = self.clone();
        let edits = changes
            .as_array()
            .filter(|a| (1..=24).contains(&a.len()))
            .ok_or("Supply 1–24 edits.")?;
        for edit in edits {
            let value = edit["text"].as_str().ok_or("Each edit requires text.")?;
            let src = match edit["file"].as_str() {
                Some("html") => &mut after.files.html,
                Some("css") => &mut after.files.css,
                Some("js") => &mut after.files.js,
                Some("manifest") if edit.get("find").is_none() => {
                    after.manifest = serde_json::from_str(value)
                        .map_err(|e| format!("Invalid manifest: {e}"))?;
                    continue;
                }
                _ => return Err("Choose html, css, js or a full manifest.".into()),
            };
            if let Some(find) = edit.get("find") {
                let needle = find
                    .as_str()
                    .filter(|s| !s.is_empty())
                    .ok_or("Provide a nonempty exact match.")?;
                if src.matches(needle).take(2).count() != 1 {
                    return Err("The edit must match once. Read the current source.".into());
                }
                *src = src.replacen(needle, value, 1);
            } else {
                *src = value.to_owned();
            }
            if src.len() > MAX_SOURCE {
                return Err("Source is too large.".into());
            }
        }
        after.validate()?;
        Ok(after)
    }
}

pub fn key(k: &str) -> bool {
    (1..=100).contains(&k.len())
        && k.bytes()
            .all(|c| c.is_ascii_alphanumeric() || b"._-".contains(&c))
        && !matches!(k, "__proto__" | "prototype" | "constructor")
}
fn size(t: &impl Serialize) -> Result<usize> {
    serde_json::to_vec(t)
        .map(|v| v.len())
        .map_err(|_| "Cannot encode this value.".into())
}

#[derive(Clone, Debug, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Snapshot {
    pub revision: u64,
    pub package: Package,
}

#[derive(Clone, Debug, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Record {
    pub id: Uuid,
    pub revision: u64,
    pub draft: Option<Snapshot>,
    pub installed: Option<Snapshot>,
    pub history: Vec<Snapshot>,
    pub enabled: bool,
    pub grant: Option<Pins>,
    pub retained: Option<String>,
    pub data_version: Option<u32>,
}

impl Record {
    pub fn latest(&self) -> Option<&Snapshot> {
        self.draft.as_ref().or(self.installed.as_ref())
    }
    pub fn find(&self, revision: u64) -> Result<&Snapshot> {
        self.draft
            .iter()
            .chain(self.installed.iter())
            .chain(self.history.iter())
            .find(|s| s.revision == revision)
            .ok_or_else(|| "This version changed. Open the extension again.".to_string())
    }
    pub fn name(&self) -> &str {
        self.latest()
            .map(|s| s.package.manifest.name.as_str())
            .or(self.retained.as_deref())
            .unwrap_or("Extension")
    }
    fn check(&self) -> Result<()> {
        let mut revs = BTreeSet::new();
        if self.history.len() > HISTORY
            || self.revision == 0
            || self.latest().is_some() == self.retained.is_some()
            || self.installed.is_none()
                && (self.grant.is_some() || self.enabled || !self.history.is_empty())
        {
            return Err("Invalid extension record.".into());
        }
        for s in self
            .installed
            .iter()
            .chain(self.draft.iter())
            .chain(self.history.iter())
        {
            s.package.validate()?;
            if !revs.insert(s.revision) || s.revision == 0 || s.revision > self.revision {
                return Err("Invalid version.".into());
            }
        }
        if let Some(installed) = &self.installed {
            if self.data_version != Some(installed.package.manifest.data_version) {
                return Err("Data version mismatch.".into());
            }
            if let Some(grant) = &self.grant
                && !valid_grant(&installed.package, grant)
            {
                return Err("Incomplete tool signatures.".into());
            }
        }
        Ok(())
    }
}

fn valid_grant(package: &Package, pins: &Pins) -> bool {
    pins.len() == package.manifest.tools.len()
        && package
            .manifest
            .tools
            .iter()
            .all(|t| pins.get(&t.name).is_some_and(|s| !s.is_empty()))
}

/// A presentation preference, never a grant. Only native UI can write it.
/// Keep it out of package sources, exported data and old installation records.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct SiteView {
    pub id: Uuid,
    pub version: u64,
}

// Bind to the record as well as the installed version. If a preference write
// fails after a revoke or a rollback, its stale file cannot re-enable startup.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
struct SavedView {
    view: SiteView,
    revision: u64,
}

impl Record {
    fn site_view(&self) -> Option<(&str, SavedView)> {
        let installed = self.installed.as_ref()?;
        if !self.enabled || self.grant.is_none() {
            return None;
        }
        Some((
            installed.package.manifest.scope.as_deref()?,
            SavedView {
                view: SiteView {
                    id: self.id,
                    version: installed.revision,
                },
                revision: self.revision,
            },
        ))
    }
}

#[derive(Default)]
pub struct Library {
    root: PathBuf,
    pub items: BTreeMap<Uuid, Record>,
    pub damaged: usize,
    site_views: BTreeMap<String, SavedView>,
    pub damaged_views: bool,
    trusted_reads: BTreeMap<Uuid, trusted_reads::SavedReads>,
}

fn load_json<T: serde::de::DeserializeOwned>(path: &Path, limit: usize) -> Result<T> {
    let bad = "Cannot read this extension file. The original is untouched.";
    if fs::metadata(path).map_err(|_| bad)?.len() > limit as u64 {
        return Err(bad.into());
    }
    let bytes = fs::read(path).map_err(|_| bad)?;
    serde_json::from_slice(&bytes).map_err(|_| bad.into())
}

impl Library {
    pub fn load(profile: &Path) -> Self {
        let mut lib = Self {
            root: profile.join("extensions"),
            ..Self::default()
        };
        if let Ok(entries) = fs::read_dir(&lib.root) {
            for file in entries.flatten().take(MAX_APPS * 2) {
                let path = file.path();
                if path.extension().and_then(|s| s.to_str()) != Some("json") {
                    continue;
                }
                match load_json::<Record>(&path, MAX_RECORD) {
                    Ok(r)
                        if path == lib.path(r.id)
                            && r.check().is_ok()
                            && lib.items.len() < MAX_APPS =>
                    {
                        lib.items.insert(r.id, r);
                    }
                    _ => lib.damaged += 1,
                }
            }
        }
        let path = lib.site_views_path();
        if path.try_exists().unwrap_or(true) {
            match load_json::<BTreeMap<String, SavedView>>(&path, 64 * 1024) {
                Ok(mut views) if views.len() <= MAX_APPS => {
                    // A missing installation, stale revision or scope mismatch
                    // must never start an extension on a different document.
                    views.retain(|scope, saved| {
                        lib.items.get(&saved.view.id).and_then(Record::site_view)
                            == Some((scope.as_str(), *saved))
                    });
                    lib.site_views = views;
                }
                _ => lib.damaged_views = true,
            }
        }
        lib.load_trusted_reads();
        lib
    }
    fn site_views_path(&self) -> PathBuf {
        self.root.join("preferences").join("site-views.json")
    }
    pub fn default_for(&self, scope: &str) -> Option<SiteView> {
        self.site_views.get(scope).map(|saved| saved.view)
    }
    pub fn matching_view(&self, matches: impl Fn(&str) -> bool) -> Option<SiteView> {
        self.site_views
            .iter()
            .filter(|(scope, _)| matches(scope))
            .max_by_key(|(scope, _)| scope.len())
            .map(|(_, saved)| saved.view)
    }
    fn save_views(&mut self, views: BTreeMap<String, SavedView>) -> Result<()> {
        if self.damaged_views {
            return Err(
                "Cannot read the site view preferences. The original file is untouched.".into(),
            );
        }
        let bytes = serde_json::to_vec(&views).map_err(|_| "Cannot save site views.")?;
        storage::write_profile_file(&self.site_views_path(), bytes)
            .map_err(|_| "Could not save your site view preference.")?;
        self.site_views = views;
        Ok(())
    }
    pub fn set_default(&mut self, view: SiteView, enable: bool) -> Result<()> {
        let (scope, saved) = self
            .get(view.id)?
            .site_view()
            .filter(|(_, current)| current.view == view)
            .ok_or("Open an enabled, installed site extension first.")?;
        let mut next = self.site_views.clone();
        if enable {
            next.insert(scope.into(), saved);
        } else if next.remove(scope) != Some(saved) {
            return Err("The default changed. Reopen this extension.".into());
        }
        self.save_views(next)
    }
    fn path(&self, id: Uuid) -> PathBuf {
        self.root.join(format!("{id}.json"))
    }
    fn data_path(&self, id: Uuid) -> PathBuf {
        self.root.join("data").join(format!("{id}.json"))
    }
    pub fn get(&self, id: Uuid) -> Result<&Record> {
        self.items
            .get(&id)
            .ok_or_else(|| "Extension no longer available.".into())
    }
    fn save(&mut self, record: Record) -> Result<()> {
        record.check()?;
        let path = self.path(record.id);
        let bytes = serde_json::to_vec(&record).map_err(|_| "Cannot save extension.")?;
        if bytes.len() > MAX_RECORD {
            return Err("Extension history is too large.".into());
        }
        storage::write_profile_file(&path, bytes)
            .map_err(|_| "Could not save this change. Your previous version is intact.")?;
        // Never block a disable, revoke or removal on writing preferences.
        // Editing a draft leaves the installed version and grant unchanged.
        if self.site_views.values().any(|v| v.view.id == record.id) {
            let mut next = self.site_views.clone();
            next.retain(|_, v| v.view.id != record.id);
            if let Some((scope, saved)) = record.site_view()
                && self.default_for(scope) == Some(saved.view)
                && self
                    .items
                    .get(&record.id)
                    .is_some_and(|r| r.grant == record.grant)
            {
                next.insert(scope.to_owned(), saved);
            }
            if self.save_views(next).is_err() {
                self.site_views.retain(|_, v| v.view.id != record.id);
            }
        }
        self.update_trusted_reads(&record);
        self.items.insert(record.id, record);
        Ok(())
    }
    fn next(&self, id: Uuid, expected: u64) -> Result<Record> {
        let mut next = self.get(id)?.clone();
        if next.revision != expected {
            return Err("Another edit was saved. Inspect the new revision first.".into());
        }
        next.revision = expected.checked_add(1).ok_or("Version limit reached.")?;
        Ok(next)
    }
    pub fn create(&mut self, package: Package) -> Result<Uuid> {
        if self.items.len() >= MAX_APPS {
            return Err("Remove an unused extension before creating another.".into());
        }
        let id = Uuid::new_v4();
        self.save(Record {
            id,
            revision: 1,
            draft: Some(Snapshot {
                revision: 1,
                package,
            }),
            installed: None,
            history: vec![],
            enabled: false,
            grant: None,
            retained: None,
            data_version: None,
        })?;
        Ok(id)
    }
    pub fn edit(&mut self, id: Uuid, expected: u64, package: Package) -> Result<()> {
        let mut r = self.next(id, expected)?;
        r.latest().ok_or("This extension has been removed.")?;
        r.draft = Some(Snapshot {
            revision: r.revision,
            package,
        });
        self.save(r)
    }
    pub fn install(&mut self, id: Uuid, expected: u64, version: u64, pins: Pins) -> Result<()> {
        let mut r = self.next(id, expected)?;
        let snap = r.find(version)?.clone();
        if r.data_version
            .is_some_and(|v| v != snap.package.manifest.data_version)
        {
            return Err("This version uses a different data format. Duplicate it to start with separate data.".into());
        }
        if !valid_grant(&snap.package, &pins) {
            return Err("Review the current tools before installing.".into());
        }
        r.data_version = Some(snap.package.manifest.data_version);
        if r.draft.as_ref().is_some_and(|s| s.revision == version) {
            r.draft = None;
        }
        r.history.retain(|s| s.revision != version);
        if let Some(old) = r.installed.replace(snap)
            && old.revision != version
        {
            r.history.insert(0, old);
            r.history.truncate(HISTORY);
        }
        r.enabled = true;
        r.grant = Some(pins);
        self.save(r)
    }
    pub fn access(&mut self, id: Uuid, expected: u64, enabled: bool, revoke: bool) -> Result<()> {
        let mut r = self.next(id, expected)?;
        if enabled && (revoke || r.grant.is_none()) {
            return Err("Review access before enabling this extension.".into());
        }
        r.enabled = enabled;
        if revoke {
            r.grant = None;
        }
        self.save(r)
    }
    pub fn remove(&mut self, id: Uuid, expected: u64, erase: bool) -> Result<()> {
        let mut r = self.next(id, expected)?;
        let data = self.data_path(id);
        if r.retained.is_none() {
            r.retained = Some(r.name().into());
            r.enabled = false;
            r.grant = None;
            r.installed = None;
            r.history.clear();
            r.draft = None;
            self.save(r)?;
        }
        if erase
            && data
                .try_exists()
                .map_err(|_| "Cannot access retained data.")?
        {
            fs::remove_file(&data)
                .map_err(|_| "The app was removed, but data could not be erased.")?;
        }
        if !data
            .try_exists()
            .map_err(|_| "Cannot check retained data.")?
        {
            fs::remove_file(self.path(id)).map_err(|_| "Could not clear the library entry.")?;
            self.items.remove(&id);
        }
        Ok(())
    }
    pub fn read_data(&self, id: Uuid) -> Result<Data> {
        let path = self.data_path(id);
        if path
            .try_exists()
            .map_err(|_| "Cannot access your saved data.")?
        {
            load_json(&path, MAX_DATA)
        } else {
            Ok(Data::new())
        }
    }
    pub fn store(&self, id: Uuid, data: &Data) -> Result<()> {
        let r = self.get(id)?;
        if !r.enabled
            || r.grant.is_none()
            || r.installed.as_ref().is_none_or(|s| {
                !s.package
                    .manifest
                    .permissions
                    .contains(&Capability::Storage)
            })
        {
            return Err("Storage access was revoked.".into());
        }
        let bytes = serde_json::to_vec(data).map_err(|_| "Cannot save this value.")?;
        if bytes.len() > MAX_DATA || data.len() > 128 || !data.keys().all(|k| key(k)) {
            return Err("Use up to 128 short keys and 512 KiB of data.".into());
        }
        storage::write_profile_file(&self.data_path(id), bytes)
            .map_err(|_| "Storage unavailable. Previous data preserved.".into())
    }
}

#[cfg(test)]
mod tests;
