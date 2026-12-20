use super::{
    INVALID,
    xml::{Node::*, attr, walk},
};
use crate::{LARGE, MAX_EXTRACTED};

pub(super) fn shared_strings(xml: &str) -> Result<Vec<String>, String> {
    let mut strings = Vec::new();
    let mut value = String::new();
    let mut in_text = false;
    let mut phonetic = false;
    walk(xml, b"sst", |node| {
        match node {
            Start(b"rPh", _) => phonetic = true,
            End(b"rPh") => phonetic = false,
            Start(b"t", _) => in_text = true,
            End(b"t") => in_text = false,
            Text(s) if in_text && !phonetic => value.push_str(s),
            End(b"si") => {
                if strings.len() >= 250_000 {
                    return Err(LARGE.into());
                }
                strings.push(std::mem::take(&mut value));
            }
            _ => {}
        }
        Ok(())
    })?;
    Ok(strings)
}

fn column(reference: &str, row: u32) -> Result<u32, String> {
    let mut col = 0u32;
    let mut digits = 0;
    for c in reference.bytes().take_while(u8::is_ascii_alphabetic) {
        col = col * 26 + u32::from(c.to_ascii_uppercase() - b'A' + 1);
        digits += 1;
        if col > 16384 {
            return Err(INVALID.into());
        }
    }
    if col == 0 || reference[digits..].parse() != Ok(row) {
        return Err(INVALID.into());
    }
    Ok(col)
}

fn address(mut col: u32, row: u32) -> String {
    let mut result = String::new();
    while col > 0 {
        col -= 1;
        result.insert(0, char::from(b'A' + (col % 26) as u8));
        col /= 26;
    }
    result.push_str(&row.to_string());
    result
}

#[derive(Default)]
struct Cell {
    kind: String,
    value: String,
    formula: Option<String>,
}

impl Cell {
    fn append(
        &self,
        out: &mut String,
        row: u32,
        col: u32,
        strings: &[String],
    ) -> Result<(), String> {
        if self.value.is_empty() && self.formula.is_none() {
            return Ok(());
        }
        let value = match self.kind.as_str() {
            "s" => {
                let index = self.value.trim().parse::<usize>().map_err(|_| INVALID)?;
                strings.get(index).ok_or(INVALID)?.as_str()
            }
            "b" => match self.value.trim() {
                "1" | "true" => "TRUE",
                "0" | "false" => "FALSE",
                _ => return Err(INVALID.into()),
            },
            _ => &self.value,
        };
        let formula = self.formula.as_deref().unwrap_or_default();
        if out.len() + value.len() + formula.len() > MAX_EXTRACTED {
            return Err(LARGE.into());
        }
        if out.is_empty() || out.ends_with('\n') {
            out.push_str(&format!("Row {row}"));
        }
        out.push('\t');
        out.push_str(&address(col, row));
        out.push_str(": ");
        if self.formula.is_some() {
            if formula.is_empty() {
                out.push_str("[shared formula]");
            } else {
                out.push('=');
                escaped(out, formula);
            }
            if !value.is_empty() {
                out.push_str(" [cached: ");
                escaped(out, value);
                out.push(']');
            }
        } else {
            escaped(out, value);
        }
        if out.len() > MAX_EXTRACTED {
            return Err(LARGE.into());
        }
        Ok(())
    }
}

fn escaped(out: &mut String, content: &str) {
    for ch in content.chars() {
        match ch {
            '\n' => out.push_str("\\n"),
            '\r' => out.push_str("\\r"),
            '\t' => out.push_str("\\t"),
            '\\' => out.push_str("\\\\"),
            _ => out.push(ch),
        }
    }
}

/// Emit coordinates for populated cells. Never allocate a matrix based on an
/// untrusted worksheet dimension or expand missing ranges in sparse sheets.
pub(super) fn read(xml: &str, strings: &[String]) -> Result<String, String> {
    let mut text = String::new();
    let (mut row, mut col) = (0u32, 0u32);
    let mut in_row = false;
    let mut cell = None;
    let mut in_value = false;
    let mut in_formula = false;
    let mut phonetic = false;
    walk(xml, b"worksheet", |node| {
        match node {
            Start(b"row", tag) => {
                if in_row {
                    return Err(INVALID.into());
                }
                row = match attr(tag, b"r")? {
                    Some(r) => r.parse::<u32>().map_err(|_| INVALID)?,
                    None => row + 1,
                };
                if !(1..=1_048_576).contains(&row) {
                    return Err(INVALID.into());
                }
                in_row = true;
                col = 0;
            }
            End(b"row") => {
                if !text.is_empty() && !text.ends_with('\n') {
                    text.push('\n');
                }
                in_row = false;
            }
            Start(b"c", tag) if in_row => {
                if cell.is_some() {
                    return Err(INVALID.into());
                }
                col = match attr(tag, b"r")? {
                    Some(reference) => column(&reference, row)?,
                    None => col + 1,
                };
                if col > 16384 {
                    return Err(INVALID.into());
                }
                cell = Some(Cell {
                    kind: attr(tag, b"t")?.unwrap_or_default(),
                    ..Cell::default()
                });
            }
            End(b"c") if in_row => {
                cell.take()
                    .ok_or(INVALID)?
                    .append(&mut text, row, col, strings)?;
            }
            Start(b"rPh", _) => phonetic = true,
            End(b"rPh") => phonetic = false,
            Start(b"v" | b"t", _) => in_value = true,
            End(b"v" | b"t") => in_value = false,
            Start(b"f", _) if cell.is_some() => {
                cell.as_mut().ok_or(INVALID)?.formula = Some(String::new());
                in_formula = true;
            }
            End(b"f") => in_formula = false,
            Text(t) => {
                if let Some(cell) = cell.as_mut() {
                    if in_formula {
                        cell.formula.as_mut().ok_or(INVALID)?.push_str(t);
                    } else if in_value && !phonetic {
                        cell.value.push_str(t);
                    }
                }
            }
            _ => {}
        }
        Ok(())
    })?;
    Ok(text)
}
