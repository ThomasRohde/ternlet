//! Conversation-scoped local file tools for Ternlet's embedded agents.
//!
//! The browser owns the grants and is the only party that may create them.
//! Model arguments contain opaque workspace IDs and relative paths. A change
//! never runs until its caller commits it in a still-authorized turn.
#![cfg(windows)]

mod changes;
mod disk;
mod paths;
mod query;
mod tools;

pub use changes::Change;
pub use tools::{Tool, prepare, tools};

use std::{
    collections::BTreeMap,
    path::{Path, PathBuf},
    sync::{Arc, Mutex, MutexGuard},
};

use disk::{Access, Directory, Identity};
use serde::{Deserialize, Serialize};
use sha2::{Digest, Sha256};
use ternlet_documents::MAX_BYTES;
use uuid::Uuid;

pub enum Prepared {
    Done(Output),
    Change(Change),
}

/// Only text and image go to the provider. Keep any accompanying card inside
/// the native app, where the user can choose what to do with it.
pub struct Output {
    pub text: String,
    pub image: Option<(String, Vec<u8>)>,
    pub artifact: Option<Artifact>,
}

impl Output {
    fn json(value: serde_json::Value) -> Self {
        Self {
            text: value.to_string(),
            image: None,
            artifact: None,
        }
    }
}

type Result<T> = std::result::Result<T, String>;
const NO_GRANT: &str =
    "Workspace access was revoked or changed. Ask the user to confirm the workspace.";
const NOT_FOUND: &str = "File not found. Check the workspace and relative path.";
const CONFLICT: &str =
    "File or folder changed since the proposal. Read it again before submitting a new change.";
const GENERATED: &str = "artifacts";

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Permission {
    #[default]
    ReadOnly,
    Ask,
    Allow,
}

impl Permission {
    pub fn label(self) -> &'static str {
        match self {
            Self::ReadOnly => "Read only",
            Self::Ask => "Ask before changes",
            Self::Allow => "Allow changes",
        }
    }
}

#[derive(Clone, Serialize, Deserialize, PartialEq, Eq)]
pub struct Artifact {
    pub workspace: String,
    pub relative: String,
    /// Never serialize this field to a model, tool log, or chat export.
    #[serde(skip)]
    pub path: PathBuf,
    pub bytes: u64,
    pub request_open: bool,
    pub digest: String,
}

impl std::fmt::Debug for Artifact {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("Artifact")
            .field("bytes", &self.bytes)
            .field("request_open", &self.request_open)
            .finish_non_exhaustive()
    }
}

struct State {
    epoch: u64,
    permission: Permission,
    revoked: bool,
    inventory: BTreeMap<String, Artifact>,
    created_dirs: usize,
}

struct Grant {
    id: String,
    label: String,
    root: PathBuf,
    identity: Identity,
    state: Mutex<State>,
}

/// Clones share a single revocable grant. This type intentionally cannot be
/// deserialized or restored from a chat.
#[derive(Clone)]
pub struct Workspace(Arc<Grant>);

impl Workspace {
    pub fn grant(root: &Path, permission: Permission) -> Result<Self> {
        Self::new(root, permission, false)
    }

    /// The caller selects an application-owned directory unique to this chat.
    pub fn managed(root: &Path) -> Result<Self> {
        Self::new(root, Permission::Allow, true)
    }

    fn new(root: &Path, permission: Permission, managed: bool) -> Result<Self> {
        let root = paths::absolute(root)?;
        let name = root
            .file_name()
            .and_then(|v| v.to_str())
            .ok_or("Select a folder, not an entire drive.")?;
        let dir = Directory::pin(&root, managed)?;
        let (id, label) = if managed {
            (GENERATED.to_owned(), "Generated files".to_owned())
        } else {
            (
                format!("folder-{}", Uuid::new_v4().simple()),
                name.to_owned(),
            )
        };
        Ok(Self(Arc::new(Grant {
            id,
            label,
            root,
            identity: dir.identity,
            state: Mutex::new(State {
                epoch: 0,
                permission,
                revoked: false,
                inventory: BTreeMap::new(),
                created_dirs: 0,
            }),
        })))
    }

    pub fn id(&self) -> &str {
        &self.0.id
    }
    pub fn label(&self) -> &str {
        &self.0.label
    }
    pub fn root(&self) -> &Path {
        &self.0.root
    }
    /// Compare the opened directory objects, including case-variant spellings.
    pub fn same_root(&self, other: &Workspace) -> bool {
        self.0.identity == other.0.identity
    }

    pub fn permission(&self) -> Permission {
        self.state().permission
    }
    pub fn is_active(&self) -> bool {
        !self.state().revoked
    }

    pub fn revoke(&self) {
        let mut state = self.state();
        state.revoked = true;
        state.epoch += 1;
    }

    pub fn set_permission(&self, permission: Permission) {
        let mut state = self.state();
        if !state.revoked && state.permission != permission {
            state.permission = permission;
            state.epoch += 1;
        }
    }

    fn state(&self) -> MutexGuard<'_, State> {
        self.0.state.lock().expect("workspace state poisoned")
    }

    fn check(&self, epoch: u64) -> Result<MutexGuard<'_, State>> {
        let state = self.state();
        if state.revoked || state.epoch != epoch {
            return Err(NO_GRANT.into());
        }
        Ok(state)
    }

    fn directory(&self, relative: &str) -> Result<Directory> {
        let dir = Directory::pin(&self.0.root, false)?;
        if dir.identity != self.0.identity {
            return Err(
                "Workspace folder replaced. Revoke it and select the intended folder again.".into(),
            );
        }
        dir.descend(relative)
    }

    /// Re-index a retained card only within the same, separately authorized
    /// directory and only while it still points at identical content.
    pub fn restore_artifact(&self, item: &Artifact) -> Result<()> {
        let epoch = self.state().epoch;
        drop(self.check(epoch)?);
        self.validate_artifact(item)?;
        let mut card = item.clone();
        card.request_open = false;
        self.check(epoch)?
            .inventory
            .insert(item.relative.clone(), card);
        Ok(())
    }

    fn validate_artifact(&self, item: &Artifact) -> Result<()> {
        let relative = paths::relative(&item.relative, false)?;
        if item.workspace != self.id() || relative != item.relative || !paths::editable(&relative) {
            return Err(NO_GRANT.into());
        }
        let (parent, name) = paths::parent_name(&relative);
        let dir = self.directory(parent)?;
        if item.path != dir.path.join(name) {
            return Err(NO_GRANT.into());
        }
        let bytes = dir
            .workspace_leaf(name, Access::Read)?
            .ok_or(NOT_FOUND)?
            .read(MAX_BYTES)?;
        check_artifact(item, &bytes)
    }
}

pub fn digest(bytes: &[u8]) -> String {
    use std::fmt::Write as _;
    let mut hex = String::with_capacity(64);
    for byte in Sha256::digest(bytes) {
        let _ = write!(hex, "{byte:02x}");
    }
    hex
}

/// User-selected local file import. No parent directory capability survives.
pub fn read_snapshot(path: &Path) -> Result<Vec<u8>> {
    let path = paths::absolute(path)?;
    let dir = Directory::pin(path.parent().ok_or(NOT_FOUND)?, false)?;
    let name = path.file_name().and_then(|v| v.to_str()).ok_or(NOT_FOUND)?;
    dir.leaf(name, Access::Read)?
        .ok_or(NOT_FOUND)?
        .read(MAX_BYTES)
}

fn check_artifact(item: &Artifact, bytes: &[u8]) -> Result<()> {
    if item.bytes != bytes.len() as u64 || item.digest != digest(bytes) {
        return Err(
            "This artifact changed on disk. Inspect the new version before using it.".into(),
        );
    }
    Ok(())
}

/// For an explicit UI action on a retained card. Tool requests must instead
/// resolve through Workspace::validate_artifact and a current grant.
pub fn verify_artifact(item: &Artifact) -> Result<Vec<u8>> {
    let bytes = read_snapshot(&item.path)?;
    check_artifact(item, &bytes)?;
    Ok(bytes)
}

/// Create missing directories for the profile's attachment cache.
pub fn prepare_cache(dir: &Path) -> Result<()> {
    Directory::pin(dir, true).map(drop)
}

/// Delete a single UUID-named snapshot, never a user-supplied filename.
pub fn remove_snapshot(dir: &Path, id: Uuid) -> Result<()> {
    let dir = Directory::pin(dir, false)?;
    let name = format!("{id}.snapshot");
    if let Some(leaf) = dir.leaf(&name, Access::MoveOrDelete)? {
        leaf.delete()?;
    }
    Ok(())
}

/// Save a user-requested copy without ever overwriting an existing file.
pub fn save_copy(path: &Path, bytes: &[u8]) -> Result<()> {
    if bytes.len() > MAX_BYTES {
        return Err("This file is too large to save.".into());
    }
    let path = paths::absolute(path)?;
    let dir = Directory::pin(path.parent().ok_or(NOT_FOUND)?, false)?;
    let name = path.file_name().and_then(|v| v.to_str()).ok_or(NOT_FOUND)?;
    let snapshot = name
        .strip_suffix(".snapshot")
        .is_some_and(|s| Uuid::parse_str(s).is_ok());
    if !snapshot && !paths::editable(name) {
        return Err("Choose a supported text, source or web file extension.".into());
    }
    if dir.leaf(name, Access::Read)?.is_some() {
        return Err("File already exists. Choose a new name.".into());
    }
    dir.stage(bytes, None)?.publish(&dir, name, None)
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::fs;

    #[test]
    fn new_file_and_atomic_replace() -> Result<()> {
        let folder = tempfile::tempdir().unwrap();
        let path = folder.path().join("test report.html");
        let grant = Workspace::managed(folder.path())?;
        save_copy(&path, b"one")?;
        assert!(save_copy(&path, b"two").is_err());
        assert_eq!(read_snapshot(&path)?, b"one");
        let dir = grant.directory("")?;
        let original = dir
            .workspace_leaf("test report.html", Access::Replace)?
            .unwrap();
        dir.stage(b"second", Some(&original))?.publish(
            &dir,
            "test report.html",
            Some(&original),
        )?;
        drop(original);
        assert_eq!(read_snapshot(&path)?, b"second");
        let leaf = dir
            .workspace_leaf("test report.html", Access::MoveOrDelete)?
            .unwrap();
        leaf.move_to(&dir, "new.html")?;
        drop(leaf);
        let leaf = dir
            .workspace_leaf("new.html", Access::MoveOrDelete)?
            .unwrap();
        leaf.delete()?;
        drop(leaf);
        assert_eq!(fs::read_dir(folder.path()).unwrap().count(), 0);
        Ok(())
    }
}
