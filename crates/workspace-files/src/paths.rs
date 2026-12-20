//! Model-supplied names are always relative. Reject ambiguous Win32 spellings
//! before Path can fold a component away. The OS layer checks the actual handles.
use std::path::{Path, PathBuf};

use crate::Result;

const BAD_PATH: &str =
    "Use a plain path inside the workspace, with no drives, aliases, parent steps or streams.";
const LOCAL_ONLY: &str = "Choose a local file or folder on a fixed drive.";

pub(crate) fn component(name: &str) -> Result<()> {
    if name.is_empty()
        || name.trim() != name
        || name.ends_with('.')
        || name.encode_utf16().count() > 255
        || name.chars().any(|c| {
            c.is_control()
                || matches!(c, '<' | '>' | ':' | '"' | '/' | '\\' | '|' | '?' | '*'
                | '\u{202a}'..='\u{202e}' | '\u{2066}'..='\u{2069}' | '\u{200e}' | '\u{200f}')
        })
    {
        return Err(BAD_PATH.into());
    }
    let base = name
        .split('.')
        .next()
        .unwrap_or("")
        .trim_end()
        .to_ascii_uppercase();
    if matches!(
        base.as_str(),
        "AUX" | "NUL" | "CON" | "PRN" | "CONIN$" | "CONOUT$" | "CLOCK$"
    ) || base
        .strip_prefix("COM")
        .or_else(|| base.strip_prefix("LPT"))
        .is_some_and(|s| s.chars().count() == 1 && s.chars().all(char::is_numeric))
        || (base.len() <= 8
            && base.rsplit_once('~').is_some_and(|(stem, id)| {
                !stem.is_empty() && !id.is_empty() && id.bytes().all(|c| c.is_ascii_digit())
            }))
    {
        return Err(BAD_PATH.into());
    }
    Ok(())
}

pub(crate) fn absolute(path: &Path) -> Result<PathBuf> {
    let path = path.to_str().ok_or(LOCAL_ONLY)?.replace('/', "\\");
    let bytes = path.as_bytes();
    if !bytes.first().is_some_and(u8::is_ascii_alphabetic)
        || bytes.get(1..3) != Some(b":\\")
        || path.len() > 16_384
    {
        return Err(LOCAL_ONLY.into());
    }
    let mut result = PathBuf::from(&path[..3]);
    let rest = path[3..].strip_suffix('\\').unwrap_or(&path[3..]);
    if rest.is_empty() {
        return Ok(result);
    }
    for part in rest.split('\\') {
        component(part)?;
        result.push(part);
    }
    Ok(result)
}

pub(crate) fn relative(path: &str, allow_root: bool) -> Result<String> {
    if allow_root && matches!(path, "" | ".") {
        return Ok(String::new());
    }
    if path.len() > 2048 || path.split(['/', '\\']).count() > 48 {
        return Err("Workspace path is too long or too deep.".into());
    }
    let path = path.replace('\\', "/");
    for part in path.split('/') {
        component(part)?;
        // Don't expose hidden metadata, VCS state, credentials or automatic
        // script entry points through the workspace namespace.
        let lower = part.to_ascii_lowercase();
        if part.starts_with('.') && lower != ".gitignore"
            || matches!(
                lower.as_str(),
                "desktop.ini"
                    | "autorun.inf"
                    | "thumbs.db"
                    | "id_rsa"
                    | "id_ed25519"
                    | "credentials"
                    | "credentials.json"
            )
        {
            return Err("This name is reserved or private in a workspace.".into());
        }
    }
    Ok(path)
}

pub(crate) fn parent_name(path: &str) -> (&str, &str) {
    path.rsplit_once('/').unwrap_or(("", path))
}

pub(crate) fn editable(name: &str) -> bool {
    // No OS scripts, shortcut formats, executables, extensionless startup files
    // or Office binaries. Web application source is data, never executed here.
    let ext = name.rsplit_once('.').map(|(_, x)| x.to_ascii_lowercase());
    matches!(
        ext.as_deref(),
        Some(
            "md" | "markdown"
                | "mdx"
                | "txt"
                | "log"
                | "csv"
                | "tsv"
                | "json"
                | "jsonl"
                | "ndjson"
                | "yaml"
                | "yml"
                | "xml"
                | "toml"
                | "html"
                | "htm"
                | "svg"
                | "css"
                | "scss"
                | "js"
                | "mjs"
                | "cjs"
                | "ts"
                | "tsx"
                | "jsx"
                | "vue"
                | "svelte"
                | "rs"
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
                | "sql"
                | "r"
                | "lua"
                | "diff"
                | "patch"
                | "tex"
                | "dart"
        )
    )
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn ambiguous_windows_spellings_are_not_relative_file_names() {
        for name in [
            "",
            ".",
            "..",
            ".\\a",
            "a\\..\\x",
            "a/../x",
            "a//b",
            "a\\\\c",
            "a/",
            "a:",
            "C:/file",
            "C:foo",
            "/c",
            "//host/foo",
            r"\\?\C:\report",
            r"\\.\CON",
            "a.txt:evil",
            "a.txt::$DATA",
            "a.txt.",
            "a.txt ",
            " a.txt",
            "a.. ",
            "NUL.txt",
            "con .md",
            "aux",
            "cOnIn$.json",
            "PRN.",
            "LPT1",
            "REPORT~1.MD",
            "COM¹.log",
            "A\tB",
            "a\0b",
            "a\u{202e}exe.txt",
            "foo/.git/config",
            "a/.ssh/id_rsa",
            "hidden/.env",
            "desktop.INI",
        ] {
            assert!(relative(name, false).is_err(), "{name:?}");
        }
        assert_eq!(
            relative(r"Rapporter\5 års salg månedsvis.csv", false).unwrap(),
            "Rapporter/5 års salg månedsvis.csv"
        );
        assert_eq!(relative(".", true).unwrap(), "");
    }
    #[test]
    fn physical_paths_only() {
        for name in [
            r"\\server\p",
            r"\\?\C:\x",
            r"\\.\c:\x",
            r"\storage",
            "A:",
            "a:foo",
            "a:/../file",
            "file:///C:/test.md",
            r"C:\x\con.html",
        ] {
            assert!(absolute(Path::new(name)).is_err(), "{name:?}");
        }
    }
}
