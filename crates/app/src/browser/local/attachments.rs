use super::*;
use agent_host::{AgentMessage, PromptPart};
use std::fmt;
use ternlet_documents::{Document, inspect};
use workspace_files::{digest, read_snapshot, save_copy};

const MIB: usize = 1024 * 1024;
const MAX_COUNT: usize = 12;
const MAX_BATCH: usize = 48 * MIB;
const INLINE_CHARS: usize = 32_000;

#[cfg(test)]
mod tests;

#[derive(Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub(in crate::browser) struct Snapshot {
    pub id: Uuid,
    pub name: String,
    pub size: usize,
    pub digest: String,
    pub retained: bool,
    #[serde(skip)]
    pub data: Option<Arc<Content>>,
}

impl fmt::Debug for Snapshot {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("Snapshot")
            .field("id", &self.id)
            .field("size", &self.size)
            .finish()
    }
}

pub(in crate::browser) struct Content {
    pub document: Document,
    pub thumbnail: Option<Arc<gpui_kit::Image>>,
}

pub(super) enum Import {
    Path(PathBuf),
    Bytes(String, Vec<u8>),
    Restore(Snapshot),
    Artifact(Artifact),
}

fn store_path(profile: &Path, id: Uuid) -> PathBuf {
    profile.join("attachments").join(format!("{id}.snapshot"))
}

impl Import {
    fn name(&self) -> String {
        match self {
            Self::Path(path) => path
                .file_name()
                .unwrap_or_default()
                .to_string_lossy()
                .into_owned(),
            Self::Artifact(art) => art
                .path
                .file_name()
                .unwrap_or_default()
                .to_string_lossy()
                .into_owned(),
            Self::Bytes(name, _) => name.clone(),
            Self::Restore(file) => file.name.clone(),
        }
    }

    fn load(self, profile: &Path, retain: bool) -> Result<Snapshot, String> {
        let mut name = self.name();
        if name.is_empty()
            || name.contains(['/', '\\', ':'])
            || name.chars().any(char::is_control)
            || !ternlet_documents::supported(&name)
        {
            return Err(
                "Unsupported attachment. Try text, an image, PDF, DOCX, XLSX or PPTX.".into(),
            );
        }
        let mut id = Uuid::new_v4();
        let mut persisted = false;
        let clipboard_bmp = matches!(&self, Self::Bytes(_, _)) && name.ends_with(".bmp");
        let mut bytes = match self {
            Self::Path(path) => read_snapshot(&path)?,
            Self::Artifact(art) => workspace_files::verify_artifact(&art)?,
            Self::Bytes(_, bytes) => bytes,
            Self::Restore(file) => {
                if file.data.is_some() {
                    return Ok(file);
                }
                if !file.retained {
                    return Err(
                        "This snapshot was temporary. Attach the original file again.".into(),
                    );
                }
                let bytes = read_snapshot(&store_path(profile, file.id))
                    .map_err(|_| "Saved snapshot missing. Attach the original file again.")?;
                if bytes.len() != file.size || digest(&bytes) != file.digest {
                    return Err("Saved snapshot changed. Attach the original file again.".into());
                }
                id = file.id;
                persisted = true;
                bytes
            }
        };
        let document = if clipboard_bmp {
            let document = ternlet_documents::inspect_clipboard_bitmap(&bytes)?;
            bytes = document
                .image
                .as_ref()
                .ok_or("Cannot convert clipboard image.")?
                .bytes
                .clone();
            name = name.trim_end_matches(".bmp").to_owned() + ".png";
            document
        } else {
            inspect(&name, &bytes)?
        };
        let thumbnail = if let Some(image) = &document.image {
            if image.bytes.len() > 8 * MIB {
                return Err(
                    "Image exceeds 8 MiB after conversion. Resize it and try again.".into(),
                );
            }
            let format = match image.mime.as_str() {
                "image/jpeg" => ImageFormat::Jpeg,
                "image/webp" => ImageFormat::Webp,
                "image/png" => ImageFormat::Png,
                _ => return Err("Use a PNG, JPEG or WebP image.".into()),
            };
            Some(Arc::new(gpui_kit::Image::from_bytes(
                format,
                image.bytes.clone(),
            )))
        } else {
            None
        };
        if retain && !persisted {
            // Different tabs and multiple simultaneous pastes share the same
            // profile budget. Serialize the size check with publication.
            static SAVE: std::sync::Mutex<()> = std::sync::Mutex::new(());
            let _guard = SAVE.lock().unwrap_or_else(|e| e.into_inner());
            let path = store_path(profile, id);
            let dir = path.parent().unwrap();
            workspace_files::prepare_cache(dir)
                .map_err(|_| "Could not create attachment cache.")?;
            let used = std::fs::read_dir(dir)
                .map_err(|_| "Cannot read attachment cache.")?
                .flatten()
                .filter_map(|e| e.metadata().ok())
                .map(|m| m.len())
                .sum::<u64>();
            if used.saturating_add(bytes.len() as u64) > 512 * 1024 * 1024 {
                return Err("Attachment storage is full. Clear saved chats or turn off Keep copies in Tools.".into());
            }
            save_copy(&path, &bytes)
                .map_err(|_| "Cannot retain a copy. Turn off Keep copies to use memory only.")?;
            persisted = true;
        }
        Ok(Snapshot {
            id,
            name,
            size: bytes.len(),
            digest: digest(&bytes),
            retained: persisted,
            data: Some(Arc::new(Content {
                document,
                thumbnail,
            })),
        })
    }
}

impl Snapshot {
    /// Short enough for small models to copy reliably. These labels only
    /// resolve among snapshots already authorized for this exact turn.
    pub fn reference(&self) -> String {
        format!("att_{:08x}", self.id.as_fields().0)
    }

    pub fn thumbnail(&self) -> Option<Arc<gpui_kit::Image>> {
        self.data.as_ref()?.thumbnail.clone()
    }
    pub fn section(&self, args: &Value) -> Result<mcp_hub::RichReply, String> {
        let doc = &self
            .data
            .as_ref()
            .ok_or("Attach this snapshot again.")?
            .document;
        let offset = args["offset"].as_u64().unwrap_or_default() as usize;
        if let Some(image) = &doc.image {
            return Ok((
                self.name.clone(),
                Some((image.mime.clone(), image.bytes.clone())),
            ));
        }
        if let Some(section) = args.get("section") {
            let index = section
                .as_u64()
                .and_then(|i| i.checked_sub(1))
                .ok_or("Sections start at 1.")?;
            let section = doc
                .sections
                .get(index as usize)
                .ok_or("Section not found.")?;
            let text: String = section.text.chars().skip(offset).take(16_000).collect();
            let next = offset.saturating_add(text.chars().count());
            let next = (next < section.text.chars().count()).then_some(next);
            return Ok((
                json!({"title":section.title,"text":text,"nextOffset":next}).to_string(),
                None,
            ));
        }
        let rows: Vec<_> = doc.sections.iter().enumerate().skip(offset).take(64)
            .map(|(i,s)|json!({"section":i+1,"title":truncate_str(&s.title,120),"chars":s.text.chars().count()})).collect();
        Ok((
            json!({"sections":rows,"total":doc.sections.len()}).to_string(),
            None,
        ))
    }
}

// Delete only our own opaque cache entries. Never follow a redirected cache,
// clean a workspace, or touch files outside this directory.
pub(in crate::browser) fn cleanup(profile: &Path, keep: &HashSet<Uuid>, removed: &HashSet<Uuid>) {
    let dir = profile.join("attachments");
    if dir.ancestors().any(|p| {
        std::fs::symlink_metadata(p).map_or(true, |m| {
            #[cfg(windows)]
            {
                use std::os::windows::fs::MetadataExt;
                m.file_attributes() & 0x400 != 0
            }
            #[cfg(not(windows))]
            {
                m.is_symlink()
            }
        })
    }) {
        return;
    }
    let Ok(items) = std::fs::read_dir(&dir) else {
        return;
    };
    for item in items.flatten() {
        let name = item.file_name();
        let Some(id) = name
            .to_str()
            .and_then(|s| s.strip_suffix(".snapshot"))
            .and_then(|s| Uuid::parse_str(s).ok())
        else {
            continue;
        };
        if keep.contains(&id) || !item.file_type().is_ok_and(|t| t.is_file()) {
            continue;
        }
        let old = item
            .metadata()
            .and_then(|m| m.modified())
            .ok()
            .and_then(|t| t.elapsed().ok())
            .is_some_and(|age| age.as_secs() > 86400);
        if removed.contains(&id) || old {
            let _ = workspace_files::remove_snapshot(&dir, id);
        }
    }
}

/// A new file belongs to this task until the UI accepts it. This guard
/// covers rejection, cancelled imports and a conversation disappearing
/// while the worker is still running. Existing snapshot IDs are never owned.
struct UnclaimedCopy {
    dir: PathBuf,
    id: Option<Uuid>,
}

impl Drop for UnclaimedCopy {
    fn drop(&mut self) {
        if let Some(id) = self.id {
            let _ = workspace_files::remove_snapshot(&self.dir, id);
        }
    }
}

impl Import {
    fn stage(self, profile: &Path, retain: bool) -> (Result<Snapshot, String>, UnclaimedCopy) {
        let fresh = !matches!(self, Self::Restore(_));
        let result = self.load(profile, retain);
        let id = result
            .as_ref()
            .ok()
            .filter(|s| fresh && s.retained)
            .map(|s| s.id);
        (
            result,
            UnclaimedCopy {
                dir: profile.join("attachments"),
                id,
            },
        )
    }
}

impl BrowserApp {
    pub(super) fn import(&mut self, files: Vec<Import>, cx: &mut Context<Self>) {
        let owner = self.active_tab_id;
        let profile = self.file_profile();
        let private = tab_is_inprivate(&self.tabs, owner) != Some(false);
        let local = &mut self.agents[owner].local;
        let retain = !private && self.chat_writable && !local.files.temporary;
        let added = files.iter().filter(|file| {
            !matches!(file, Import::Restore(f) if local.files.draft.iter().any(|d| d.id == f.id))
        }).count();
        if added + local.processing.len() + local.files.draft.len() > MAX_COUNT {
            local.failed_import = Some("Attach up to 12 items per message.".into());
            cx.notify();
            return;
        }
        let key = local.key;
        local.problem = None;
        let mut queue = Vec::new();
        for file in files {
            let token = Uuid::new_v4();
            local.processing.push((token, file.name()));
            let reload = match &file {
                Import::Restore(f) if local.files.draft.iter().any(|d| d.id == f.id) => Some(f.id),
                _ => None,
            };
            queue.push((token, file, reload));
        }
        let runtime = self.runtime.clone();
        cx.spawn(async move |this, cx| {
            for (token, file, reload) in queue {
                let profile = profile.clone();
                let (result, mut copy) = runtime
                    .spawn_blocking(move || file.stage(&profile, retain))
                    .await
                    .unwrap_or_else(|_| {
                        (
                            Err("Document processing stopped.".into()),
                            UnclaimedCopy {
                                dir: PathBuf::new(),
                                id: None,
                            },
                        )
                    });
                if !this
                    .update(cx, |app, cx| {
                        if !app.current_chat(owner, key) {
                            return false;
                        }
                        let local = &mut app.agents[owner].local;
                        let Some(ix) = local.processing.iter().position(|(id, _)| *id == token)
                        else {
                            return true;
                        };
                        let (_, name) = local.processing.remove(ix);
                        if reload.is_some_and(|id| !local.files.draft.iter().any(|s| s.id == id)) {
                            // The user removed this chip while it was loading.
                            cx.notify();
                            return true;
                        }
                        match result {
                            Ok(mut data) => {
                                data.retained &= !local.files.temporary;
                                let draft = &mut local.files.draft;
                                if let Some(prev) = draft.iter_mut().find(|f| f.id == data.id) {
                                    *prev = data;
                                } else if draft.iter().map(|f| f.size).sum::<usize>() + data.size
                                    > MAX_BATCH
                                {
                                    local.failed_import =
                                        Some("The combined attachment limit is 48 MiB.".into());
                                } else {
                                    if data.retained
                                        && let Some(id) = copy.id.take()
                                    {
                                        app.chat_writer.register_copy(id, app.chat_revision);
                                    }
                                    draft.push(data);
                                }
                            }
                            Err(error) => {
                                local.failed_import =
                                    Some(format!("{} · {error}", truncate_str(&name, 40)))
                            }
                        }
                        app.schedule_chat_save(cx);
                        cx.notify();
                        true
                    })
                    .unwrap_or(false)
                {
                    break;
                }
            }
        })
        .detach();
        cx.notify();
    }

    pub(in crate::browser) fn restore_files(
        &mut self,
        owner: TabId,
        entry: usize,
        cx: &mut Context<Self>,
    ) -> bool {
        let local = &mut self.agents[owner].local;
        if !local.processing.is_empty() || !local.files.draft.is_empty() {
            self.local_issue(
                owner,
                "Draft kept. Remove the current attachments before restoring another prompt.",
                cx,
            );
            return false;
        }
        let files = local
            .files
            .messages
            .get(&entry)
            .cloned()
            .unwrap_or_default();
        let mut fetch = vec![];
        for file in files {
            if file.data.is_none() {
                fetch.push(Import::Restore(file.clone()));
            }
            local.files.draft.push(file);
        }
        if !fetch.is_empty() {
            self.import(fetch, cx);
        }
        self.schedule_chat_save(cx);
        true
    }

    pub(in crate::browser) fn reload_draft_files(&mut self, cx: &mut Context<Self>) {
        let local = &mut self.agents[self.active_tab_id].local;
        if !local.processing.is_empty() {
            return;
        }
        let to_load = local
            .files
            .draft
            .iter()
            .filter(|s| s.data.is_none() && s.retained)
            .cloned()
            .map(Import::Restore)
            .collect::<Vec<_>>();
        if !to_load.is_empty() {
            self.import(to_load, cx);
        }
    }
}

/// Resolve only inside the submitted snapshot set, never via a path.
pub(super) fn resolve<'a>(files: &'a [Snapshot], id: &str) -> Result<&'a Snapshot, String> {
    if let [file] = files
        && id.is_empty()
    {
        return Ok(file);
    }
    let mut matching = files.iter().filter(|f| f.reference() == id || f.name == id);
    let Some(file) = matching.next() else {
        return Err(
            "Unknown attachment. Use an ID from the prompt or ask the user to reattach it.".into(),
        );
    };
    if matching.next().is_some() {
        return Err("Several snapshots have this name. Use the exact attachment ID.".into());
    }
    Ok(file)
}

pub(super) fn validate(
    files: &[Snapshot],
    vision: Option<bool>,
    tools: bool,
) -> Result<(), String> {
    let mut total = 0;
    for file in files {
        let data = file
            .data
            .as_ref()
            .ok_or("Snapshot unavailable. Load it or remove it and attach the file again.")?;
        if let Some(image) = &data.document.image {
            if vision == Some(false) {
                return Err("Image input is off. Choose a vision model or remove the image. For a compatible API, turn on Vision in Tools.".into());
            }
            total += image.bytes.len();
        } else if !tools && document_text(&data.document, INLINE_CHARS / files.len()).1 {
            return Err("This document needs section tools. Enable Documents and model tools, or attach a smaller excerpt.".into());
        }
    }
    if total > 16 * MIB {
        return Err("Images exceed 16 MiB. Remove an image and try again.".into());
    }
    Ok(())
}

fn document_text(doc: &Document, limit: usize) -> (String, bool) {
    let mut result = String::new();
    let mut remaining = limit;
    for section in &doc.sections {
        for c in section
            .title
            .chars()
            .chain("\n".chars())
            .chain(section.text.chars())
            .chain("\n".chars())
        {
            if remaining == 0 {
                return (result, true);
            }
            result.push(c);
            remaining -= 1;
        }
    }
    (result, false)
}

pub(super) fn append(
    message: &mut AgentMessage,
    files: &[Snapshot],
    tools: bool,
) -> Result<(), String> {
    for file in files {
        let doc = &file
            .data
            .as_ref()
            .ok_or("Reload this snapshot and try again.")?
            .document;
        let name = file.name.clone();
        if let Some(image) = &doc.image {
            message.parts.push(PromptPart::Image {
                name,
                mime: image.mime.clone(),
                bytes: image.bytes.clone(),
            });
        } else {
            if tools {
                message.parts.push(PromptPart::FileReference {
                    name: name.clone(),
                    id: file.reference(),
                });
            }
            let (mut text, more) = document_text(doc, INLINE_CHARS / files.len());
            if more {
                if !tools {
                    return Err("Enable section tools or send a smaller document.".into());
                }
                text.push_str(
                    "\n[Excerpt. Use ternlet_local_attachment with this file ID for all sections.]",
                );
            }
            message.parts.push(PromptPart::Document { name, text });
        }
    }
    Ok(())
}
