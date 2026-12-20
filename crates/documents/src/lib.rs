//! Offline document inspection. Pass a display name and snapshot bytes. The
//! reader never resolves a path, runs document code or follows external links.
//! Call from a background task. Register the worker in the Windows app's main.

mod binary;
mod office;
mod text;
mod worker;

pub use text::{decode_text, is_text};
pub use worker::run_worker;

pub const MAX_BYTES: usize = 16 * 1024 * 1024;
const MAX_CLIPBOARD_BMP: usize = 48 * 1024 * 1024;
const MAX_EXTRACTED: usize = 8 * 1024 * 1024;
const MAX_SECTIONS: usize = 1024;
const LARGE: &str = "The document is too large to extract safely. Attach a smaller selection.";

#[derive(Clone, Debug)]
pub struct Document {
    pub sections: Vec<Section>,
    /// Single-frame, re-encoded image bytes. The text section is only metadata.
    pub image: Option<Image>,
}

#[derive(Clone, serde::Deserialize, serde::Serialize)]
pub struct Section {
    pub title: String,
    pub text: String,
}

#[derive(Clone)]
pub struct Image {
    pub mime: String,
    pub bytes: Vec<u8>,
}

// Do not leak excerpts, private section titles or image bytes in diagnostics.
impl std::fmt::Debug for Section {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("Section")
            .field("bytes", &self.text.len())
            .finish_non_exhaustive()
    }
}

impl std::fmt::Debug for Image {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("Image")
            .field("mime", &self.mime)
            .field("bytes", &self.bytes.len())
            .finish()
    }
}

fn extension(name: &str) -> String {
    name.rsplit(['/', '\\'])
        .next()
        .unwrap_or("")
        .rsplit_once('.')
        .map(|(_, ext)| ext.to_ascii_lowercase())
        .unwrap_or_default()
}

pub fn supported(name: &str) -> bool {
    is_text(name) || binary::Format::from_name(name).is_some()
}

/// Produce addressable sections. Contents are untrusted data, including
/// section titles. Keep separate from user and system instructions.
pub fn inspect(name: &str, bytes: &[u8]) -> Result<Document, String> {
    if bytes.len() > MAX_BYTES {
        return Err("File exceeds the 16 MiB limit. Attach a smaller selection.".into());
    }
    if let Some(format) = binary::Format::from_name(name) {
        return worker::extract(format, bytes);
    }
    if !is_text(name) {
        return Err("Unsupported type. Attach a text export, PDF, Office document or PNG, JPEG or WebP image.".into());
    }
    Ok(Document {
        sections: text::sections(name, decode_text(bytes)?),
        image: None,
    })
}

/// Windows clipboard DIBs arrive as uncompressed bitmaps. A 4K screenshot
/// can exceed the normal file cap. Store only the converted PNG snapshot.
pub fn inspect_clipboard_bitmap(bytes: &[u8]) -> Result<Document, String> {
    if bytes.len() > MAX_CLIPBOARD_BMP {
        return Err("Clipboard image exceeds 48 MiB. Copy a smaller region.".into());
    }
    worker::extract(binary::Format::Bmp, bytes)
}

/// Bound output separately from file size. For example, a workbook can
/// reference the same large shared string from every cell.
#[derive(Default)]
struct Sections {
    items: Vec<Section>,
    bytes: usize,
}

impl Sections {
    fn push(&mut self, title: String, text: String) -> Result<(), String> {
        self.bytes += title.len() + text.len();
        if self.items.len() >= MAX_SECTIONS || self.bytes > MAX_EXTRACTED {
            return Err(LARGE.into());
        }
        self.items.push(Section { title, text });
        Ok(())
    }
}

fn heading(raw: &str) -> String {
    raw.trim()
        .chars()
        .take(128)
        .map(|c| if c.is_control() { ' ' } else { c })
        .collect()
}
