use crate::{MAX_BYTES, MAX_SECTIONS, Section, extension, heading};

/// Accepted as source text, with no attempt to run or render it. This is
/// independent of both the navigation allowlist and write permissions.
pub fn is_text(name: &str) -> bool {
    matches!(
        extension(name).as_str(),
        "txt"
            | "log"
            | "md"
            | "markdown"
            | "mdx"
            | "csv"
            | "tsv"
            | "json"
            | "jsonl"
            | "ndjson"
            | "html"
            | "htm"
            | "svg"
            | "xml"
            | "yaml"
            | "yml"
            | "toml"
            | "ini"
            | "cfg"
            | "rs"
            | "js"
            | "ts"
            | "cjs"
            | "mjs"
            | "jsx"
            | "tsx"
            | "css"
            | "scss"
            | "vue"
            | "svelte"
            | "py"
            | "rb"
            | "java"
            | "c"
            | "cpp"
            | "h"
            | "hpp"
            | "cs"
            | "go"
            | "kt"
            | "swift"
            | "php"
            | "sh"
            | "ps1"
            | "sql"
            | "r"
            | "lua"
            | "diff"
            | "patch"
            | "tex"
            | "dart"
            | "properties"
    ) || matches!(
        name.rsplit(['/', '\\'])
            .next()
            .unwrap_or("")
            .to_ascii_lowercase()
            .as_str(),
        "license" | "readme" | "dockerfile" | "makefile" | ".gitignore"
    )
}

/// Preserve line endings exactly. Never lossily decode binary input into an
/// editable string. A BOM identifies UTF-16LE/BE or UTF-8.
pub fn decode_text(bytes: &[u8]) -> Result<String, String> {
    if bytes.len() > MAX_BYTES {
        return Err("File exceeds the 16 MiB limit.".into());
    }
    let text = if bytes.starts_with(&[0xFF, 0xFE]) || bytes.starts_with(&[0xFE, 0xFF]) {
        let le = bytes[0] == 0xFF;
        let (words, rest) = bytes[2..].as_chunks::<2>();
        if !rest.is_empty() {
            return Err("Invalid UTF-16 text.".into());
        }
        let chars = words.iter().map(|&word| {
            if le {
                u16::from_le_bytes(word)
            } else {
                u16::from_be_bytes(word)
            }
        });
        char::decode_utf16(chars)
            .collect::<Result<String, _>>()
            .map_err(|_| "Invalid UTF-16 text.")?
    } else {
        std::str::from_utf8(bytes.strip_prefix(b"\xef\xbb\xbf").unwrap_or(bytes))
            .map_err(|_| "Save as UTF-8 or UTF-16 with a byte order mark.")?
            .to_owned()
    };
    if text.contains('\0') {
        return Err("Binary content cannot be read as text.".into());
    }
    Ok(text)
}

pub(crate) fn sections(name: &str, text: String) -> Vec<Section> {
    let title = match extension(name).as_str() {
        "md" | "mdx" | "markdown" => return markdown(&text),
        "html" | "htm" => "HTML source",
        "svg" => "SVG source",
        "csv" => "CSV",
        "tsv" => "TSV",
        "xml" => "XML",
        "json" | "jsonl" | "ndjson" => "JSON",
        "yml" | "yaml" => "YAML",
        _ => "Text",
    };
    vec![Section {
        title: title.into(),
        text,
    }]
}

// Preserve every byte of the decoded source and split at ATX headings outside
// fenced code. A dense heading list is folded into the last section.
fn markdown(text: &str) -> Vec<Section> {
    let mut result = Vec::new();
    let mut title = "Markdown".to_owned();
    let mut offset = 0;
    let mut start = 0;
    let mut fence = None;
    for line in text.split_inclusive('\n') {
        let trimmed = line.trim_start_matches(' ');
        if line.len() - trimmed.len() < 4 {
            match fence {
                Some((marker, n)) => {
                    let end = trimmed.trim_end();
                    if end.len() >= n && end.bytes().all(|b| b == marker) {
                        fence = None;
                    }
                }
                None if trimmed.starts_with("~~~") || trimmed.starts_with("```") => {
                    let marker = trimmed.as_bytes()[0];
                    fence = Some((marker, trimmed.bytes().take_while(|&b| b == marker).count()));
                }
                None => {
                    let h = trimmed.trim_start_matches('#');
                    if (1..=6).contains(&(trimmed.len() - h.len()))
                        && h.starts_with([' ', '\t'])
                        && !h.trim().is_empty()
                    {
                        if offset != start {
                            result.push(Section {
                                title,
                                text: text[start..offset].to_owned(),
                            });
                        }
                        title = heading(h);
                        start = offset;
                        if result.len() + 1 == MAX_SECTIONS {
                            break;
                        }
                    }
                }
            }
        }
        offset += line.len();
    }
    result.push(Section {
        title,
        text: text[start..].to_owned(),
    });
    result
}
