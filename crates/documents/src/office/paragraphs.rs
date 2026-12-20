use super::{
    INVALID,
    xml::{Node::*, attr, walk},
};
use crate::{LARGE, MAX_EXTRACTED, Section, Sections, heading};

pub(super) fn word(xml: &str) -> Result<Vec<Section>, String> {
    let items = paragraphs(xml, true)?;
    if items.iter().all(|section| section.text.trim().is_empty()) {
        return Err("No body text in DOCX. Attach any images separately.".into());
    }
    Ok(items)
}

pub(super) fn slide(xml: &str) -> Result<String, String> {
    Ok(paragraphs(xml, false)?.pop().ok_or(INVALID)?.text)
}

// Both WordprocessingML and slide DrawingML use runs of text, paragraphs
// and table cells. Do not copy field instructions or deleted revisions.
fn paragraphs(xml: &str, word: bool) -> Result<Vec<Section>, String> {
    let mut result = Sections::default();
    let mut title = String::from("Document");
    let mut body = String::new();
    let mut paragraph_start = 0;
    let mut is_heading = false;
    let mut in_text = false;
    let mut deleted = 0usize;
    let mut table = 0usize;
    let root: &[u8] = if word { b"document" } else { b"sld" };
    walk(xml, root, |node| {
        match node {
            Start(b"del" | b"moveFrom", _) => deleted += 1,
            End(b"del" | b"moveFrom") => deleted -= 1,
            _ if deleted > 0 => {}
            Start(b"tbl", _) => table += 1,
            End(b"tbl") => table -= 1,
            Start(b"p", _) => {
                paragraph_start = body.len();
                is_heading = false;
            }
            Start(b"pStyle", tag) if word => {
                let style = attr(tag, b"val")?.unwrap_or_default().to_ascii_lowercase();
                is_heading |= style == "title" || style.starts_with("heading");
            }
            Start(b"outlineLvl", tag) if word => {
                is_heading |= attr(tag, b"val")?
                    .and_then(|v| v.parse::<u32>().ok())
                    .is_some_and(|v| v < 9);
            }
            Start(b"t", _) => in_text = true,
            End(b"t") => in_text = false,
            Text(t) if in_text => body.push_str(t),
            Start(b"tab", _) => body.push('\t'),
            Start(b"br" | b"cr", tag) => {
                if attr(tag, b"type")?.as_deref() == Some("page") {
                    body.push('\u{c}');
                }
                body.push('\n');
            }
            End(b"p") => {
                if is_heading && table == 0 {
                    let next = heading(body.get(paragraph_start..).ok_or(INVALID)?);
                    if !next.is_empty() {
                        if !body[..paragraph_start].trim().is_empty() {
                            let tail = body.split_off(paragraph_start);
                            result.push(title.clone(), std::mem::replace(&mut body, tail))?;
                        }
                        title = next;
                    }
                    is_heading = false;
                }
                body.push('\n');
            }
            End(b"tc") => {
                if body.ends_with('\n') {
                    body.pop();
                }
                body.push('\t');
            }
            End(b"tr") => {
                if body.ends_with('\t') {
                    body.pop();
                }
                body.push('\n');
            }
            _ => {}
        }
        if body.len() > MAX_EXTRACTED {
            return Err(LARGE.into());
        }
        Ok(())
    })?;
    result.push(title, body)?;
    Ok(result.items)
}
