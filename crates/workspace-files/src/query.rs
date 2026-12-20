use serde_json::{Value, json};
use std::collections::VecDeque;
use ternlet_documents::{MAX_BYTES, decode_text, inspect, is_text, supported};

use crate::{
    Artifact, NOT_FOUND, Output, Result, Workspace, digest,
    disk::{Access, Leaf},
    paths::{self, parent_name},
    tools::Args,
};

const DIR_ERROR: &str = "Cannot list this folder. Check access and try again.";
const MAX_ITEMS: usize = 100;
const MAX_PAGE: usize = 24 * 1024;
const MAX_TEXT: usize = 16_000;

struct Page {
    values: Vec<Value>,
    bytes: usize,
    limit: usize,
    next: Option<usize>,
}

impl Page {
    fn new(args: Args<'_>) -> Self {
        Self {
            values: vec![],
            bytes: 0,
            limit: args.number("limit", 30).min(MAX_ITEMS),
            next: None,
        }
    }

    fn push(&mut self, value: Value, index: usize) -> bool {
        self.bytes += value.to_string().len();
        if self.values.len() >= self.limit || self.bytes > MAX_PAGE && !self.values.is_empty() {
            self.next = Some(index);
            return false;
        }
        self.values.push(value);
        true
    }
}

pub(crate) fn grants(workspaces: &[Workspace], args: Args<'_>) -> Output {
    let mut page = Page::new(args);
    for (i, w) in workspaces
        .iter()
        .filter(|w| w.is_active())
        .enumerate()
        .skip(args.number("offset", 0))
    {
        if !page.push(
            json!({"workspace":w.id(),"name":w.label(),"permission":w.permission()}),
            i,
        ) {
            break;
        }
    }
    Output::json(json!({"workspaces":page.values,"next_offset":page.next}))
}

fn artifact_record(card: &Artifact) -> Value {
    json!({"workspace":card.workspace,"path":card.relative,"bytes":card.bytes,"digest":card.digest})
}

pub(crate) fn artifacts(workspaces: &[Workspace], args: Args<'_>) -> Result<Output> {
    let mut page = Page::new(args);
    let mut i = 0;
    let filter = args.optional("workspace", "")?;
    let offset = args.number("offset", 0);
    'grants: for w in workspaces
        .iter()
        .filter(|w| filter.is_empty() || w.id() == filter)
    {
        let state = w.state();
        if state.revoked {
            continue;
        }
        for item in state.inventory.values() {
            if i >= offset && !page.push(artifact_record(item), i) {
                break 'grants;
            }
            i += 1;
        }
    }
    Ok(Output::json(
        json!({"artifacts":page.values,"next_offset":page.next}),
    ))
}

pub(crate) fn open(ws: &Workspace, args: Args<'_>) -> Result<Output> {
    let path = paths::relative(args.text("path")?, false)?;
    let mut item = ws
        .state()
        .inventory
        .get(&path)
        .cloned()
        .ok_or("Only files generated in this conversation may be requested.")?;
    ws.validate_artifact(&item)?;
    item.request_open = true;
    Ok(Output {
        text: json!({"requested":true,"path":path,"status":"The user can choose whether to open this artifact."}).to_string(),
        image: None,
        artifact: Some(item),
    })
}

fn metadata(name: &str, leaf: &Leaf) -> Value {
    json!({
        "name":name, "type":if leaf.directory {"folder"} else {"file"},
        "bytes":leaf.len, "modified_ms":leaf.modified_ms, "extractable":!leaf.directory && supported(name),
        "text_editable":!leaf.directory && paths::editable(name),
    })
}

pub(crate) fn directory(ws: &Workspace, args: Args<'_>) -> Result<Output> {
    let path = paths::relative(args.optional("path", "")?, true)?;
    let dir = ws.directory(&path)?;
    let mut page = Page::new(args);
    let offset = args.number("offset", 0);
    if offset > 100_000 {
        return Err("Folder too large to page. Narrow the search.".into());
    }
    for (i, name) in dir.names(offset, 1025)?.into_iter().enumerate() {
        let i = offset + i;
        if i >= offset + 1024 {
            page.next = Some(i);
            break;
        }
        if paths::relative(&name, false).is_err() {
            continue;
        }
        let Ok(Some(leaf)) = dir.workspace_leaf(&name, Access::Read) else {
            continue;
        };
        if !page.push(metadata(&name, &leaf), i) {
            break;
        }
    }
    Ok(Output::json(
        json!({"workspace":ws.id(),"path":path,"entries":page.values,"next_offset":page.next}),
    ))
}

pub(crate) fn read(ws: &Workspace, args: Args<'_>) -> Result<Output> {
    let path = paths::relative(args.text("path")?, false)?;
    let (parent, name) = parent_name(&path);
    let dir = ws.directory(parent)?;
    let mut leaf = dir.workspace_leaf(name, Access::Read)?.ok_or(NOT_FOUND)?;
    let mode = args.optional("mode", "content")?;
    if mode == "metadata" {
        return Ok(Output::json(metadata(name, &leaf)));
    }
    if !supported(name) {
        return Err(
            "Unsupported document. Choose text, a supported image, PDF or an Office document."
                .into(),
        );
    }
    let bytes = leaf.read(MAX_BYTES)?;
    drop(leaf);
    drop(dir);
    let hash = digest(&bytes);
    let offset = args.number("offset", 0);
    // Keep literal line ranges and character offsets stable for source edits.
    if mode == "content" && is_text(name) && !args.has("section") {
        return text_range(&decode_text(&bytes)?, name, "Text", &hash, (1, 1), args);
    }
    let doc = inspect(name, &bytes)?;
    if mode == "structure" {
        let mut page = Page::new(args);
        for (i, s) in doc.sections.iter().enumerate().skip(offset) {
            if !page.push(
                json!({
                    "section":i+1, "title":s.title.chars().take(240).collect::<String>(),
                    "chars":s.text.chars().count(), "lines":s.text.lines().count()
                }),
                i,
            ) {
                break;
            }
        }
        return Ok(Output::json(json!({
            "name":name, "digest":hash, "sections":page.values,"total":doc.sections.len(),"next_offset":page.next,
        })));
    }
    let section = args.number("section", 1);
    let part = doc
        .sections
        .get(section - 1)
        .ok_or("Section not found. Use structure mode first.")?;
    let mut reply = text_range(
        &part.text,
        name,
        &part.title,
        &hash,
        (section, doc.sections.len()),
        args,
    )?;
    if let Some(image) = doc.image {
        if image.bytes.len() > 8 * 1024 * 1024 {
            return Err("Image exceeds 8 MiB. Resize the image or use structure mode.".into());
        }
        reply.image = Some((image.mime, image.bytes));
    }
    Ok(reply)
}

fn text_range(
    text: &str,
    name: &str,
    title: &str,
    hash: &str,
    section: (usize, usize),
    args: Args<'_>,
) -> Result<Output> {
    let start = args.number("start_line", 1);
    let end = args.number("end_line", usize::MAX);
    let offset = args.number("offset", 0);
    if end < start {
        return Err("end_line must be at least start_line.".into());
    }
    let mut selected = text
        .split_inclusive('\n')
        .skip(start - 1)
        .take(end - start + 1)
        .flat_map(str::chars)
        .skip(offset);
    let part: String = selected.by_ref().take(MAX_TEXT).collect();
    if part.is_empty() && (start > 1 || offset > 0) {
        return Err("Range outside the selected section.".into());
    }
    let next = selected.next().map(|_| offset + MAX_TEXT);
    Ok(Output::json(json!({
        "name":name, "digest":hash, "section":section.0, "total_sections":section.1,
        "title":title.chars().take(240).collect::<String>(), "start_line":start,
        "offset":offset, "text":part, "next_offset":next,
    })))
}

const MAX_VISITS: usize = 2_048;
const MAX_DEPTH: usize = 8;
const MAX_SEARCH_FILE: usize = 1024 * 1024;
const MAX_SEARCH_BYTES: usize = MAX_SEARCH_FILE * 16;

/// Bounded breadth-first traversal. No shell, regex engine or archive
/// extraction. Content search returns the first matching line per text file.
pub(crate) fn search(ws: &Workspace, args: Args<'_>, epoch: u64) -> Result<Output> {
    let start = paths::relative(args.optional("path", "")?, true)?;
    let query = args.text("query")?;
    if query.is_empty() || query.len() > 256 {
        return Err("Search for 1 to 256 bytes of literal text.".into());
    }
    let query = query.to_ascii_lowercase();
    let mode = args.optional("mode", "both")?;
    let mut pending = VecDeque::from([(start, 0)]);
    let mut page = Page::new(args);
    let offset = args.number("offset", 0);
    let mut hits = 0;
    let mut visited = 0;
    let mut budget = MAX_SEARCH_BYTES;
    let mut partial = false;
    'walk: while let Some((folder, depth)) = pending.pop_front() {
        drop(ws.check(epoch)?);
        let dir = match ws.directory(&folder) {
            Ok(dir) => dir,
            Err(e) if depth == 0 => return Err(e),
            Err(_) => {
                partial = true;
                continue;
            }
        };
        let entries = match dir.names(0, MAX_VISITS - visited + 1) {
            Ok(entries) => entries,
            Err(_) if depth == 0 => return Err(DIR_ERROR.into()),
            Err(_) => {
                partial = true;
                continue;
            }
        };
        for name in entries {
            if visited >= MAX_VISITS {
                partial = true;
                break 'walk;
            }
            visited += 1;
            if visited % 16 == 0 {
                drop(ws.check(epoch)?);
            }
            let path = if folder.is_empty() {
                name.clone()
            } else {
                format!("{folder}/{name}")
            };
            if paths::relative(&path, false).is_err() {
                continue;
            }
            let Ok(Some(mut leaf)) = dir.workspace_leaf(&name, Access::Read) else {
                continue;
            };
            if leaf.directory {
                if depth < MAX_DEPTH {
                    pending.push_back((path.clone(), depth + 1));
                } else {
                    partial = true;
                }
            }
            let name_match = mode != "content" && name.to_ascii_lowercase().contains(&query);
            let mut item = json!({"path":path, "type":if leaf.directory{"folder"}else{"file"}});
            if !leaf.directory && mode != "name" && is_text(&name) {
                if leaf.len as usize > MAX_SEARCH_FILE.min(budget) {
                    partial = true;
                } else {
                    budget -= leaf.len as usize;
                    if let Ok(text) = leaf.read(MAX_SEARCH_FILE).and_then(|b| decode_text(&b))
                        && let Some((line, excerpt)) = matching_line(&text, &query)
                    {
                        item["line"] = json!(line);
                        item["excerpt"] = json!(excerpt);
                    }
                }
            }
            if name_match || item.get("line").is_some() {
                if hits >= offset && !page.push(item, hits) {
                    break 'walk;
                }
                hits += 1;
            }
        }
    }
    Ok(Output::json(
        json!({"matches":page.values,"next_offset":page.next,"partial":partial,"visited":visited}),
    ))
}

fn matching_line(text: &str, query: &str) -> Option<(usize, String)> {
    let mut lower = text.to_owned();
    lower.make_ascii_lowercase();
    let at = lower.find(query)?;
    let start = text[..at].rfind('\n').map_or(0, |p| p + 1);
    let first = text.ceil_char_boundary(at.saturating_sub(100).max(start));
    let end = text[at..].find('\n').map_or(text.len(), |i| i + at);
    let last = text.floor_char_boundary((at + query.len() + 100).min(end));
    let line = 1 + text[..at].bytes().filter(|&b| b == b'\n').count();
    Some((line, text[first..last].trim_end().to_owned()))
}
