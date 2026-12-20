//! Small, bounded Office XML event reader with no DTD or external resolution.
use quick_xml::{
    Reader, XmlVersion,
    events::{BytesStart, Event},
};

use super::INVALID;
use crate::LARGE;

pub(super) enum Node<'a> {
    Start(&'a [u8], &'a BytesStart<'a>),
    End(&'a [u8]),
    Text(&'a str),
}

pub(super) fn walk(
    xml: &str,
    root: &[u8],
    mut on_node: impl FnMut(Node<'_>) -> Result<(), String>,
) -> Result<(), String> {
    let mut reader = Reader::from_str(xml);
    reader.config_mut().expand_empty_elements = true;
    let mut depth = 0usize;
    let mut found = false;
    loop {
        match reader.read_event().map_err(|_| INVALID)? {
            Event::Start(name) => {
                let tag = name.local_name();
                if depth == 0 {
                    if found || tag.as_ref() != root {
                        return Err(INVALID.into());
                    }
                    found = true;
                }
                depth += 1;
                if depth > 128 || name.len() > 64 * 1024 {
                    return Err(LARGE.into());
                }
                for (i, attr) in name.attributes().with_checks(false).enumerate() {
                    if i >= 128 {
                        return Err(LARGE.into());
                    }
                    attr.map_err(|_| INVALID)?;
                }
                on_node(Node::Start(tag.as_ref(), &name))?;
            }
            Event::End(name) => {
                depth = depth.checked_sub(1).ok_or(INVALID)?;
                on_node(Node::End(name.local_name().as_ref()))?;
            }
            Event::Text(raw) => {
                let text = raw.xml10_content().map_err(|_| INVALID)?;
                if depth > 0 {
                    on_node(Node::Text(&text))?;
                } else if !text.trim().is_empty() {
                    return Err(INVALID.into());
                }
            }
            Event::CData(raw) if depth > 0 => {
                on_node(Node::Text(&raw.xml10_content().map_err(|_| INVALID)?))?;
            }
            Event::GeneralRef(raw) if depth > 0 => {
                if let Some(ch) = raw.resolve_char_ref().map_err(|_| INVALID)? {
                    on_node(Node::Text(ch.encode_utf8(&mut [0; 4])))?;
                } else {
                    let name = std::str::from_utf8(raw.as_ref()).map_err(|_| INVALID)?;
                    let value =
                        quick_xml::escape::resolve_predefined_entity(name).ok_or(INVALID)?;
                    on_node(Node::Text(value))?;
                }
            }
            Event::Comment(_) | Event::Decl(_) => {}
            Event::Eof if depth == 0 && found => return Ok(()),
            _ => return Err(INVALID.into()),
        }
    }
}

/// A relationship id (r:id) must be namespace-prefixed. The slide's plain
/// 'id' attribute has a different meaning. Accept alternate prefix names.
pub(super) fn attr(name: &BytesStart<'_>, key: &[u8]) -> Result<Option<String>, String> {
    for item in name.attributes() {
        let attr = item.map_err(|_| INVALID)?;
        let matches = if key == b"r:id" {
            attr.key.as_ref().ends_with(b":id")
        } else {
            attr.key.local_name().as_ref() == key
        };
        if matches {
            let value = attr
                .decoded_and_normalized_value(XmlVersion::Implicit1_0, name.decoder())
                .map_err(|_| INVALID)?;
            return Ok(Some(value.into_owned()));
        }
    }
    Ok(None)
}
