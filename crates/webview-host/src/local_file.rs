//! Local navigation is explicit. Never fall back to a search for a rejected path.
use std::path::{Path, PathBuf};
use url::Url;
use windows::Win32::{Storage::FileSystem::GetDriveTypeW, System::WindowsProgramming::DRIVE_FIXED};
use windows::core::PCWSTR;

const INVALID: &str =
    "Choose a file on a local fixed drive. Network and device paths are unavailable.";
pub const EXTENSIONS: &[&str] = &[
    "html", "htm", "pdf", "txt", "log", "png", "jpg", "jpeg", "webp", "gif", "avif", "bmp", "ico",
    "svg",
];

pub fn is_file(url: &str) -> bool {
    url.trim_start()
        .get(..5)
        .is_some_and(|s| s.eq_ignore_ascii_case("file:"))
}

fn drive(s: &str) -> bool {
    matches!(s.as_bytes(), [b'a'..=b'z' | b'A'..=b'Z', b':', ..])
}

pub fn looks_local(raw: &str) -> bool {
    let s = raw.trim().trim_start_matches('"');
    is_file(s)
        || drive(s)
        || s.starts_with(['/', '\\'])
        || s.starts_with("./")
        || s.starts_with("../")
        || (!s.contains("://") && s.contains('\\'))
}

pub fn path(url: &str) -> Option<PathBuf> {
    let parsed = Url::parse(url).ok()?;
    if parsed.scheme() != "file" || parsed.has_host() {
        return None;
    }
    parsed.to_file_path().ok()
}

pub fn display(url: &str) -> String {
    if !url.contains(['?', '#'])
        && let Some(p) = path(url)
    {
        return p.display().to_string();
    }
    url.to_string()
}

// Validate before consulting the filesystem, including for percent-escaped URLs.
pub fn from_path(p: &Path) -> Result<String, &'static str> {
    validate_location(p)?;
    let ext = p.extension().and_then(|e| e.to_str()).unwrap_or_default();
    if !EXTENSIONS.iter().any(|e| e.eq_ignore_ascii_case(ext)) {
        return Err("Unsupported file. Choose an HTML page, PDF, text file or image.");
    }
    Url::from_file_path(p)
        .map(String::from)
        .map_err(|_| INVALID)
}

/// Shared lexical and drive checks. This alone grants neither navigation
/// nor file access. The destination applies its own policy at commit.
pub fn validate_location(p: &Path) -> Result<(), &'static str> {
    let s = p.to_str().ok_or(INVALID)?;
    if !drive(s)
        || !p.is_absolute()
        || s[2..].contains([':', '"', '<', '>', '|', '*', '?'])
        || s.chars().any(|c| {
            c.is_control() || matches!(c, '\u{202a}'..='\u{202e}' | '\u{2066}'..='\u{2069}')
        })
    {
        return Err(INVALID);
    }
    for part in s[3..].split(['\\', '/']) {
        let stem = part
            .split('.')
            .next()
            .unwrap_or("")
            .trim_end()
            .to_ascii_uppercase();
        if (part != "." && part != ".." && part.ends_with([' ', '.']))
            || matches!(
                stem.as_str(),
                "AUX" | "NUL" | "CON" | "PRN" | "CONIN$" | "CONOUT$"
            )
            || (stem.starts_with("COM") || stem.starts_with("LPT"))
                && stem[3..].chars().count() == 1
                && stem.ends_with(|c: char| c.is_numeric())
        {
            return Err(INVALID);
        }
    }
    let root = [s.as_bytes()[0] as u16, 58, 92, 0];
    if unsafe { GetDriveTypeW(PCWSTR(root.as_ptr())) } != DRIVE_FIXED {
        return Err(INVALID);
    }
    Ok(())
}

pub fn resolve(raw: &str) -> Result<String, &'static str> {
    let s = raw.trim();
    let s = s
        .strip_prefix('"')
        .and_then(|s| s.strip_suffix('"'))
        .unwrap_or(s);
    if !is_file(s) {
        return from_path(Path::new(s));
    }
    if !s[5..].starts_with("///") || s.chars().any(char::is_control) {
        return Err(INVALID);
    }
    let parsed = Url::parse(s).map_err(|_| INVALID)?;
    let canonical = from_path(&path(s).ok_or(INVALID)?)?;
    let mut url = Url::parse(&canonical).map_err(|_| INVALID)?;
    url.set_query(parsed.query());
    url.set_fragment(parsed.fragment());
    Ok(url.into())
}

/// Only the browser can initiate the transition from a website to a file.
/// File pages can follow user-clicked links and reload the current document.
#[derive(Default)]
pub(crate) struct Navigation {
    pending: Option<PathBuf>,
    history: bool,
    visited: std::collections::HashSet<PathBuf>,
}

impl Navigation {
    pub fn request(&mut self, url: &str) {
        self.history = false;
        self.pending = path(url);
    }
    pub fn history(&mut self) {
        self.pending = None;
        self.history = true;
    }
    pub fn allow(&mut self, url: &str, current: &str, gesture: bool) -> bool {
        let pending = self.pending.take();
        let history = std::mem::take(&mut self.history);
        if !is_file(url) {
            return true;
        }
        let Some(target) = resolve(url).ok().and_then(|u| path(&u)) else {
            return false;
        };
        let approved = pending.as_ref() == Some(&target)
            || (history && self.visited.contains(&target))
            || (is_file(current) && (gesture || path(current).as_ref() == Some(&target)));
        if approved {
            self.visited.insert(target);
        }
        approved
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn only_a_browser_request_can_cross_into_local_files() {
        let mut nav = Navigation::default();
        let a = "file:///C:/a.html";
        let b = "file:///C:/b.htm";
        let web = "https://example.com";
        assert!(!nav.allow(a, web, true));
        nav.request(a);
        assert!(nav.allow(a, web, false));
        assert!(nav.allow(a, a, false));
        assert!(!nav.allow(b, a, false));
        assert!(nav.allow(b, a, true));
        assert!(nav.allow(web, b, true));
        assert!(!nav.allow(b, web, false));
        nav.history();
        assert!(nav.allow(b, web, false));
        assert!(!nav.allow("file:///C:/bad.exe", b, true));
    }

    #[test]
    fn paths_round_trip_without_interpreting_filename_as_fragment() {
        let raw = r"C:\My  files\København #1%20.HTML";
        let url = resolve(&format!("\"{raw}\"")).unwrap();
        assert_eq!(
            url,
            "file:///C:/My%20%20files/K%C3%B8benhavn%20%231%2520.HTML"
        );
        assert_eq!(display(&url), raw);
        assert_eq!(resolve(&url).unwrap(), url);
        assert_eq!(resolve("C:/a.htm").unwrap(), "file:///C:/a.htm");
        assert_eq!(
            resolve("file:///C:/a.htm?q=1#b").unwrap(),
            "file:///C:/a.htm?q=1#b"
        );
    }

    #[test]
    fn untrusted_or_ambiguous_paths_never_go_to_search() {
        for s in [
            r"\\server\file.html",
            r"\\?\C:\a.html",
            r"C:relative.html",
            r"C:\a.pdf.exe",
            r"C:\NUL.html",
            r"C:\a:stream.txt",
            r"C:\a.lnk",
            r"C:\a.url",
            r"C:\a.hta",
            "file://server/a.txt",
            "file:///C:/a%3Astream.html",
            "file:///C:/x%00.html",
            r#""C:\a.exe""#,
            "C:/bad.doc",
            "./file.html",
            r"..\a.html",
        ] {
            assert!(looks_local(s) && resolve(s).is_err(), "{s}");
        }
        for s in [
            "https://example.com",
            "localhost:3000",
            "what is html?",
            "ternlet://canvas",
        ] {
            assert!(!looks_local(s));
        }
    }
}
