use std::time::Duration;

use serde_json::json;
use similar::TextDiff;
use ternlet_documents::{MAX_BYTES, decode_text};

use crate::{
    Artifact, CONFLICT, GENERATED, NOT_FOUND, Output, Permission, Result, Workspace, digest,
    disk::{Access, Directory, Identity},
    paths::{self, parent_name},
    tools::Args,
};

const MAX_EDIT: usize = 2 * 1024 * 1024;
const MAX_DIFF: usize = 24_000;
const STOPPED: &str = "The change was cancelled.";
const RESCAN: &str = "Read the file again, then submit the intended change.";
const EXISTS: &str = "Destination already exists. Choose a new name.";
const LIMIT: &str = "Edit at most 2 MiB of text at once.";
const UNSUPPORTED: &str =
    "Choose a supported text, source, data or web file. No executable files are allowed.";

#[derive(PartialEq)]
struct Version {
    id: Identity,
    digest: String,
}

enum Plan {
    Write { bytes: Vec<u8>, digest: String },
    Move { to: String, parent: Identity },
    Delete,
    Mkdir,
}

/// Single-use proposed operation. Dropping it rejects the proposal without
/// any disk changes. A proposal holds no open files during user review.
pub struct Change {
    /// Ephemeral native approval only. Contains a local path.
    pub title: String,
    pub diff: String,
    pub requires_confirmation: bool,
    workspace: Workspace,
    epoch: u64,
    relative: String,
    parent: Identity,
    old: Option<Version>,
    plan: Plan,
}

fn version(dir: &Directory, name: &str, max: usize) -> Result<(Option<Version>, Vec<u8>)> {
    let Some(mut file) = dir.workspace_leaf(name, Access::Read)? else {
        return Ok((None, vec![]));
    };
    let bytes = file.read(max)?;
    Ok((
        Some(Version {
            id: file.identity,
            digest: digest(&bytes),
        }),
        bytes,
    ))
}

fn existing(old: &Option<Version>) -> Result<&Version> {
    old.as_ref().ok_or_else(|| NOT_FOUND.into())
}

pub(crate) fn propose(ws: &Workspace, args: Args<'_>, epoch: u64) -> Result<Change> {
    let permission = ws.check(epoch)?.permission;
    if permission == Permission::ReadOnly {
        return Err(
            "Workspace is read only. Ask the user to allow changes or use a generated file.".into(),
        );
    }
    let relative = paths::relative(args.text("path")?, false)?;
    let (parent, name) = parent_name(&relative);
    let dir = ws.directory(parent)?;
    let action = args.text("action")?;
    let writing = matches!(action, "create" | "edit" | "write");
    if action != "mkdir"
        && !(paths::editable(name)
            || !writing && ternlet_documents::supported(name) && !ternlet_documents::is_text(name))
    {
        return Err(UNSUPPORTED.into());
    }
    let (old, bytes) = version(&dir, name, if writing { MAX_EDIT } else { MAX_BYTES })?;
    if args.has("expected_digest") && existing(&old)?.digest != args.text("expected_digest")? {
        return Err(CONFLICT.into());
    }
    let mut ask = permission == Permission::Ask;
    let (plan, verb, diff) = match action {
        "write" | "create" | "edit" => {
            if action == "create" && old.is_some() {
                return Err(EXISTS.into());
            }
            if action == "edit" {
                existing(&old)?;
            }
            let original = decode_text(&bytes)?;
            let (new, whole) = if action == "edit" {
                let before = args.text("before")?;
                let after = args.text("after")?;
                if before.is_empty() || before.len() > MAX_EDIT || after.len() > MAX_EDIT {
                    return Err(
                        "Provide one nonempty, exact passage to replace and its replacement."
                            .into(),
                    );
                }
                let needle = if original.contains(before) {
                    before.to_owned()
                } else {
                    endings(before, &original)
                };
                let (head, rest) = original
                    .split_once(&needle)
                    .ok_or("Passage not found. Read the file and copy the exact text.")?;
                // Include overlaps such as "aa" in "aaa" when checking
                // uniqueness. The needle is known to be nonempty.
                let second_start = head.len() + needle.chars().next().unwrap().len_utf8();
                if original[second_start..].contains(&needle) {
                    return Err("Passage is ambiguous. Include more surrounding text.".into());
                }
                let new = format!("{}{}{}", head, endings(after, &original), rest);
                (new, head.is_empty() && rest.is_empty())
            } else {
                let content = args.text("content")?;
                if content.len() > MAX_EDIT {
                    return Err(LIMIT.into());
                }
                (endings(content, &original), true)
            };
            if new
                .chars()
                .any(|c| c.is_control() && !matches!(c, '\r' | '\n' | '\t'))
            {
                return Err("Only plain text content can be written.".into());
            }
            if old.is_some() && new == original {
                return Err("The file already contains the proposed text.".into());
            }
            if let Some(old) = &old {
                // A whole-file overwrite outside the agent's own generated
                // outputs always needs a deliberate confirmation.
                let ours = ws.id() == GENERATED
                    && ws
                        .check(epoch)?
                        .inventory
                        .get(&relative)
                        .is_some_and(|card| card.digest == old.digest);
                ask |= whole && !ours || new.trim().is_empty();
            }
            let encoded = encode(&bytes, &new);
            if encoded.len() > MAX_EDIT {
                return Err(LIMIT.into());
            }
            let diff = diff(&relative, &original, &new);
            let digest = digest(&encoded);
            (
                Plan::Write {
                    bytes: encoded,
                    digest,
                },
                if old.is_none() { "Create" } else { "Edit" },
                diff,
            )
        }
        "mkdir" => {
            if old.is_some() {
                return Err(EXISTS.into());
            }
            (Plan::Mkdir, "Create folder", format!("+ {relative}/"))
        }
        "delete" => {
            let prior = existing(&old)?;
            ask = true;
            let preview = if paths::editable(name) && bytes.len() <= MAX_EDIT {
                decode_text(&bytes)
                    .ok()
                    .map(|text| diff(&relative, &text, ""))
                    .unwrap_or_default()
            } else {
                String::new()
            };
            (
                Plan::Delete,
                "Delete",
                format!(
                    "Permanently remove {relative} ({} bytes).\nSHA-256 {}\n{preview}",
                    bytes.len(),
                    prior.digest
                ),
            )
        }
        "move" => {
            existing(&old)?;
            ask = true;
            let to = paths::relative(args.text("to")?, false)?;
            let (folder, dest) = parent_name(&to);
            if !(paths::editable(dest) && paths::editable(name)
                || name.rsplit_once('.').is_some_and(|(_, ext)| {
                    dest.rsplit_once('.')
                        .is_some_and(|(_, target)| ext.eq_ignore_ascii_case(target))
                }))
            {
                return Err(UNSUPPORTED.into());
            }
            let target = ws.directory(folder)?;
            if target.leaf(dest, Access::Read)?.is_some() {
                return Err(EXISTS.into());
            }
            let details = format!(
                "Move {} bytes without overwriting\n- {relative}\n+ {to}",
                bytes.len()
            );
            (
                Plan::Move {
                    to,
                    parent: target.identity,
                },
                "Move",
                details,
            )
        }
        _ => return Err("Choose create, write, edit, mkdir, move or delete.".into()),
    };
    Ok(Change {
        title: format!("{verb} {relative}\n{}", ws.root().display()),
        diff,
        requires_confirmation: ask,
        workspace: ws.clone(),
        epoch,
        relative,
        parent: dir.identity,
        old,
        plan,
    })
}

impl Change {
    /// Derived from the validated workspace, never from a caller's path.
    pub fn is_generated(&self) -> bool {
        self.workspace.id() == GENERATED
    }

    /// Call only after the user accepts a required confirmation. The caller
    /// also checks that the original turn and tool group remain authorized.
    pub fn commit(self, still_authorized: impl Fn() -> bool) -> Result<Output> {
        let ws = &self.workspace;
        let check_turn = || {
            if still_authorized() {
                Ok(())
            } else {
                Err(STOPPED.to_owned())
            }
        };
        check_turn()?;
        drop(ws.check(self.epoch)?);
        let (parent, name) = parent_name(&self.relative);
        let dir = ws.directory(parent)?;
        if dir.identity != self.parent {
            return Err(CONFLICT.into());
        }
        let access = match (&self.plan, &self.old) {
            (_, None) => Access::Read,
            (Plan::Write { .. }, _) => Access::Replace,
            _ => Access::MoveOrDelete,
        };
        let mut current = dir.workspace_leaf(name, access)?;
        match (&self.old, &mut current) {
            (Some(old), Some(file)) => {
                if old.id != file.identity || digest(&file.read(MAX_BYTES)?) != old.digest {
                    return Err(CONFLICT.into());
                }
            }
            (None, None) => (),
            _ => return Err(CONFLICT.into()),
        }
        let mut target = None;
        let mut staged = None;
        match &self.plan {
            Plan::Move { to, parent } => {
                let (folder, dest) = parent_name(to);
                let destination = ws.directory(folder)?;
                if destination.identity != *parent
                    || destination.leaf(dest, Access::Read)?.is_some()
                {
                    return Err(CONFLICT.into());
                }
                target = Some(destination);
            }
            Plan::Write { bytes, .. } => {
                check_turn()?;
                drop(ws.check(self.epoch)?);
                staged = Some(dir.stage(bytes, current.as_ref())?);
            }
            _ => (),
        }
        check_turn()?;
        // Serialize revocation, permission changes and the actual publication.
        // Never hold this lock while awaiting approval, reading or staging.
        let mut state = ws.check(self.epoch)?;
        // The user can also stop a turn while it waits for another writer.
        check_turn()?;
        let mut output = Output::json(json!({"ok":true,"workspace":ws.id(),"path":self.relative}));
        let mut generated = None;
        match self.plan {
            Plan::Mkdir => {
                if ws.id() == GENERATED && state.created_dirs >= 128 {
                    return Err("Generated folder limit reached.".into());
                }
                dir.create_dir(name)?;
                state.created_dirs += 1;
            }
            Plan::Delete => {
                current.as_ref().ok_or(RESCAN)?.delete()?;
                state.inventory.remove(&self.relative);
            }
            Plan::Move { to, .. } => {
                let (_, dest) = parent_name(&to);
                let destination = target.as_ref().ok_or(RESCAN)?;
                let source = current.as_ref().ok_or(RESCAN)?;
                source.move_to(destination, dest)?;
                if let Some(mut item) = state.inventory.remove(&self.relative)
                    && self
                        .old
                        .as_ref()
                        .is_some_and(|version| version.digest == item.digest)
                {
                    item.relative = to.clone();
                    item.path = destination.path.join(dest);
                    generated = Some(item);
                }
                output = Output::json(json!({"ok":true,"workspace":ws.id(),"moved_to":to}));
            }
            Plan::Write { bytes, digest } => {
                let len = bytes.len() as u64;
                let other = state
                    .inventory
                    .values()
                    .filter(|v| v.relative != self.relative);
                if ws.id() == GENERATED
                    && (other.clone().count() >= 512
                        || other.map(|v| v.bytes).sum::<u64>() + len > 128 * 1024 * 1024)
                {
                    return Err(
                        "Generated files limit reached. Save elsewhere or choose a workspace."
                            .into(),
                    );
                }
                let path = dir.path.join(name);
                staged
                    .ok_or(RESCAN)?
                    .publish(&dir, name, current.as_ref())?;
                generated = Some(Artifact {
                    workspace: ws.id().into(),
                    relative: self.relative,
                    path,
                    bytes: len,
                    digest,
                    request_open: false,
                });
            }
        }
        if let Some(item) = generated {
            output = Output::json(
                json!({"ok":true,"workspace":item.workspace,"path":item.relative,"bytes":item.bytes,"digest":item.digest}),
            );
            state.inventory.insert(item.relative.clone(), item.clone());
            output.artifact = Some(item);
        }
        Ok(output)
    }
}

fn endings(text: &str, original: &str) -> String {
    let Some(at) = original.find(['\n', '\r']) else {
        return text.to_owned();
    };
    let ending = if original[at..].starts_with("\r\n") {
        "\r\n"
    } else if original[at..].starts_with('\r') {
        "\r"
    } else {
        "\n"
    };
    text.replace("\r\n", "\n")
        .replace('\r', "\n")
        .replace('\n', ending)
}

fn encode(prior: &[u8], text: &str) -> Vec<u8> {
    if prior.starts_with(&[0xff, 0xfe]) || prior.starts_with(&[0xfe, 0xff]) {
        let mut bytes = prior[..2].to_vec();
        for c in text.encode_utf16() {
            bytes.extend(if prior[0] == 0xff {
                c.to_le_bytes()
            } else {
                c.to_be_bytes()
            });
        }
        bytes
    } else {
        let mut bytes = vec![];
        if prior.starts_with(b"\xef\xbb\xbf") {
            bytes.extend_from_slice(b"\xef\xbb\xbf");
        }
        bytes.extend_from_slice(text.as_bytes());
        bytes
    }
}

fn diff(path: &str, old: &str, new: &str) -> String {
    let text =
        if old.lines().take(50_001).count() > 50_000 || new.lines().take(50_001).count() > 50_000 {
            format!(
                "Large change ({} to {} UTF-8 bytes)\n--- {path}\n{old}\n+++ {path}\n{new}",
                old.len(),
                new.len()
            )
        } else {
            let diff = TextDiff::configure()
                .timeout(Duration::from_millis(100))
                .diff_lines(old, new);
            diff.unified_diff()
                .context_radius(2)
                .header(&format!("a/{path}"), &format!("b/{path}"))
                .to_string()
        };
    if text.len() <= MAX_DIFF {
        return text;
    }
    let front = text.floor_char_boundary(MAX_DIFF / 2);
    let back = text.ceil_char_boundary(text.len() - MAX_DIFF / 2);
    format!(
        "Partial preview ({} bytes omitted)\n{}\n…\n{}",
        back - front,
        &text[..front],
        &text[back..]
    )
}
