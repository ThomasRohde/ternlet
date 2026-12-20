//! Read only the document parts required for the requested format. Member
//! names never become filesystem paths. Neither hyperlinks nor macros run.

mod paragraphs;
mod sheet;
mod xml;

use std::{
    collections::{HashMap, HashSet},
    io::{Cursor, Read},
};

use crate::{LARGE, MAX_SECTIONS, Section, Sections, binary::Format, heading};
use xml::{Node::*, attr, walk};
use zip::ZipArchive;

const INVALID: &str =
    "Invalid or unsupported Office document. Save a fresh DOCX, XLSX or PPTX copy.";
const ENCRYPTED: &str =
    "Protected or legacy Office document. Save an unencrypted DOCX, XLSX or PPTX copy.";
const MAX_XML: u64 = 24 * 1024 * 1024;

struct Package<'a> {
    zip: ZipArchive<Cursor<&'a [u8]>>,
    read: HashSet<String>,
}

impl<'a> Package<'a> {
    fn new(bytes: &'a [u8]) -> Result<Self, String> {
        if bytes.starts_with(b"\xd0\xcf\x11\xe0\xa1\xb1\x1a\xe1") {
            return Err(ENCRYPTED.into());
        }
        let mut zip = ZipArchive::new(Cursor::new(bytes)).map_err(|_| INVALID)?;
        if zip.len() > 4096 {
            return Err(LARGE.into());
        }
        let mut total = 0u64;
        for i in 0..zip.len() {
            let member = zip.by_index_raw(i).map_err(|_| INVALID)?;
            if member.encrypted() {
                return Err(ENCRYPTED.into());
            }
            if member.is_symlink()
                || member.name().len() > 1024
                || !safe_name(member.name().trim_end_matches('/'))
            {
                return Err(INVALID.into());
            }
            total = total.checked_add(member.size()).ok_or(LARGE)?;
            if total > 64 * 1024 * 1024 {
                return Err(LARGE.into());
            }
        }
        if zip.has_overlapping_files().map_err(|_| INVALID)? {
            return Err(INVALID.into());
        }
        Ok(Self {
            zip,
            read: HashSet::new(),
        })
    }

    fn xml(&mut self, name: &str) -> Result<String, String> {
        if !self.read.insert(name.to_owned()) {
            return Err(INVALID.into());
        }
        let file = self.zip.by_name(name).map_err(|_| INVALID)?;
        let size = file.size();
        if size > MAX_XML {
            return Err(LARGE.into());
        }
        // Enforce actual output limits too, even if the directory lies.
        let mut bytes = vec![];
        file.take(size + 1)
            .read_to_end(&mut bytes)
            .map_err(|_| INVALID)?;
        if bytes.len() as u64 != size {
            return Err(INVALID.into());
        }
        if bytes.starts_with(b"\xff\xfe") || bytes.starts_with(b"\xfe\xff") {
            return crate::decode_text(&bytes);
        }
        let xml = String::from_utf8(bytes).map_err(|_| INVALID)?;
        if xml.contains('\0') {
            return Err(INVALID.into());
        }
        Ok(xml)
    }
}

fn safe_name(name: &str) -> bool {
    !name.contains(['\\', ':', '\0'])
        && !name.split('/').any(|part| matches!(part, "" | "." | ".."))
}

pub(crate) fn extract(format: Format, bytes: &[u8]) -> Result<Vec<Section>, String> {
    let mut package = Package::new(bytes)?;
    if format == Format::Docx {
        return paragraphs::word(&package.xml("word/document.xml")?);
    }
    let workbook = format == Format::Xlsx;
    let (base, main, kind, root) = if workbook {
        ("xl", "workbook", "worksheet", "workbook")
    } else {
        ("ppt", "presentation", "slide", "presentation")
    };
    let mut targets = HashMap::new();
    let rels = package.xml(&format!("{base}/_rels/{main}.xml.rels"))?;
    walk(&rels, b"Relationships", |node| {
        if let Start(b"Relationship", tag) = node {
            let ty = attr(tag, b"Type")?.ok_or(INVALID)?;
            if ty.rsplit('/').next() != Some(kind) {
                // In particular, never open hyperlink targets or external data.
                return Ok(());
            }
            let id = attr(tag, b"Id")?.ok_or(INVALID)?;
            let target = attr(tag, b"Target")?.ok_or(INVALID)?;
            let path = if let Some(value) = target.strip_prefix('/') {
                value.to_owned()
            } else {
                format!("{base}/{target}")
            };
            if attr(tag, b"TargetMode")?.is_some_and(|s| s != "Internal")
                || !path.starts_with(&format!("{base}/{kind}s/"))
                || !path.ends_with(".xml")
                || !safe_name(&path)
                || targets.insert(id, path).is_some()
            {
                return Err(INVALID.into());
            }
            if targets.len() > MAX_SECTIONS {
                return Err(LARGE.into());
            }
        }
        Ok(())
    })?;
    let mut parts = vec![];
    let main = package.xml(&format!("{base}/{main}.xml"))?;
    // The ordered list is a direct child of the presentation/workbook.
    // PowerPoint sections can repeat slide IDs in a nested extension list
    // without relationship IDs. Those are references, not extra slides.
    let mut level = 0usize;
    let mut in_list = false;
    walk(&main, root.as_bytes(), |node| {
        match node {
            Start(name, _) => {
                level += 1;
                if level == 2 {
                    in_list = if workbook {
                        name == b"sheets"
                    } else {
                        name == b"sldIdLst"
                    };
                }
            }
            End(_) => level -= 1,
            Text(_) => {}
        }
        if level == 3
            && in_list
            && let Start(name, tag) = node
            && ((workbook && name == b"sheet") || (!workbook && name == b"sldId"))
        {
            let id = attr(tag, b"r:id")?.ok_or(INVALID)?;
            let path = targets.remove(&id).ok_or(INVALID)?;
            let title = if workbook {
                let mut title = heading(&attr(tag, b"name")?.ok_or(INVALID)?);
                if attr(tag, b"state")?.is_some_and(|s| s != "visible") {
                    title.push_str(" (hidden)");
                }
                title
            } else {
                format!("Slide {}", parts.len() + 1)
            };
            parts.push((title, path));
        }
        Ok(())
    })?;
    if parts.is_empty() {
        return Err(INVALID.into());
    }
    let strings = if workbook && package.zip.index_for_name("xl/sharedStrings.xml").is_some() {
        sheet::shared_strings(&package.xml("xl/sharedStrings.xml")?)?
    } else {
        Vec::new()
    };
    let mut sections = Sections::default();
    for (title, path) in parts {
        let xml = package.xml(&path)?;
        let text = if workbook {
            sheet::read(&xml, &strings)?
        } else {
            paragraphs::slide(&xml)?
        };
        sections.push(title, text)?;
    }
    Ok(sections.items)
}
