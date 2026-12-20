//! Website permission keys. Supply URLs from the browser controller. Neither
//! a registration's reported origin nor a custom tool pack selects an app.
use crate::ToolDescriptor;
use sha2::{Digest, Sha256};
use std::fmt::Write;
use url::Url;

fn web_url(raw: &str) -> Option<Url> {
    // URL parsers repair several malformed inputs. Do not repair a saved
    // scope into a broader grant or include user information in a key.
    let address = raw.split(['?', '#']).next()?;
    let (_, rest) = address.split_once("://")?;
    let authority = rest.split('/').next()?;
    if authority.is_empty()
        || authority.contains('@')
        || address.contains('\\')
        || raw.trim() != raw
        || raw.chars().any(char::is_control)
    {
        return None;
    }
    let url = Url::parse(raw).ok()?;
    (matches!(url.scheme(), "http" | "https") && url.host_str().is_some()).then_some(url)
}

/// Exact HTTP(S) origin, including non-default port. This does not imply
/// that a grant for the entire origin is appropriate.
pub fn origin_scope(url: &str) -> Option<String> {
    Some(web_url(url)?.origin().ascii_serialization())
}

fn canonical_path(raw: &str, url: &Url) -> Option<String> {
    // Check dot segments *before* WHATWG normalization can remove them.
    // In particular, "https://host/project/.." must never grant the origin.
    let address = raw.split(['?', '#']).next()?;
    if address.split('/').any(|s| {
        matches!(s, "." | "..")
            || (s.contains('%')
                && matches!(
                    s.to_ascii_lowercase().replace("%2e", ".").as_str(),
                    "." | ".."
                ))
    }) || url.path().contains("//")
    {
        return None;
    }

    canonical_escapes(url.path().trim_end_matches('/'))
}

// Decode unreserved characters only. Keep other escapes in uppercase,
// and reject ambiguous path separators, nested escapes and invalid UTF-8.
fn canonical_escapes(path: &str) -> Option<String> {
    let mut normalized = String::with_capacity(path.len());
    let mut decoded = Vec::with_capacity(path.len());
    let mut bytes = path.bytes();
    while let Some(b) = bytes.next() {
        if b == b'%' {
            let hi = char::from(bytes.next()?).to_digit(16)?;
            let lo = char::from(bytes.next()?).to_digit(16)?;
            let byte = (hi * 16 + lo) as u8;
            if matches!(byte, b'/' | b'\\' | b'%' | b'?' | b'#' | b';') {
                return None;
            }
            decoded.push(byte);
            if byte.is_ascii_alphanumeric() || matches!(byte, b'-' | b'.' | b'_' | b'~') {
                normalized.push(char::from(byte));
            } else {
                write!(normalized, "%{byte:02X}").ok()?;
            }
        } else {
            decoded.push(b);
            normalized.push(char::from(b));
        }
    }
    let text = std::str::from_utf8(&decoded).ok()?;
    (!text.contains(';') && !text.chars().any(char::is_control)).then_some(normalized)
}

/// Validate a user-selected origin or application path. A path is
/// case-sensitive and includes its descendants. No query or fragment keys.
pub fn normalize_scope(scope: &str) -> Option<String> {
    let (origin, path) = scope_parts(scope)?;
    Some(origin + &path)
}

fn scope_parts(scope: &str) -> Option<(String, String)> {
    if scope.contains(['?', '#']) {
        return None;
    }
    let url = web_url(scope)?;
    Some((
        url.origin().ascii_serialization(),
        canonical_path(scope, &url)?,
    ))
}

/// Compare an explicit permission key with a live controller URL. Query and
/// fragment changes do not switch applications.
pub fn scope_matches(scope: &str, url: &str) -> bool {
    let Some(key) = normalize_scope(scope) else {
        return false;
    };
    let Some(parsed) = web_url(url) else {
        return false;
    };
    let Some(path) = canonical_path(url, &parsed) else {
        return false;
    };
    let target = parsed.origin().ascii_serialization() + &path;
    target == key
        || target
            .strip_prefix(&key)
            .is_some_and(|rest| rest.starts_with('/'))
}

/// Match a block against a controller URL. Only a known different origin or
/// segment can exclude the URL. An ambiguous suffix must not invalidate an
/// already matched block. Never use this more conservative test for grants.
pub fn denial_matches(scope: &str, url: &str) -> bool {
    let Some((origin, path)) = scope_parts(scope) else {
        return false;
    };
    // URL credentials preclude grants but do not change the blocked origin.
    let Ok(target) = Url::parse(url) else {
        return false;
    };
    if !matches!(target.scheme(), "http" | "https")
        || target.origin().ascii_serialization() != origin
    {
        return false;
    }
    let mut parts = target.path().trim_end_matches('/').split('/').skip(1);
    for required in path.split('/').skip(1) {
        let Some(segment) = parts.next() else {
            return false;
        };
        let Some(segment) = canonical_escapes(segment).filter(|s| !s.is_empty()) else {
            return true;
        };
        if segment != required {
            return false;
        }
    }
    true
}

/// Default application key. Never silently offer whole-origin trust at the
/// root of a project host. Explicit origin choices use `origin_scope`.
pub fn application_scope(url: &str) -> Option<String> {
    let parsed = web_url(url)?;
    let path = canonical_path(url, &parsed)?;
    let host = parsed.host_str()?.trim_end_matches('.');
    let origin = parsed.origin().ascii_serialization();
    let google = matches!(host, "docs.google.com" | "www.google.com" | "google.com");
    let split = google
        || matches!(
            host,
            "outlook.office.com" | "outlook.office365.com" | "outlook.live.com"
        )
        || [
            ".github.io",
            ".gitlab.io",
            ".codeberg.page",
            ".atlassian.net",
        ]
        .iter()
        .any(|suffix| host.ends_with(suffix));
    if !split {
        return Some(origin);
    }
    let mut parts = path.strip_prefix('/')?.split('/');
    let first = parts.next()?;
    // Keep Google account selectors in the key instead of trusting a whole
    // /u directory shared by independent applications and accounts.
    if google && first == "u" {
        let account = parts.next()?;
        if !account.bytes().all(|c| c.is_ascii_digit()) {
            return None;
        }
        return Some(format!("{origin}/u/{account}/{}", parts.next()?));
    }
    Some(format!("{origin}/{first}"))
}

/// Both URLs must belong to identifiable applications. Bind the first to
/// the committed document, not a later URL supplied via the History API.
pub fn same_application(committed: &str, current: &str) -> bool {
    application_scope(committed)
        .is_some_and(|app| application_scope(current).as_ref() == Some(&app))
}

/// Persistent tool definition fingerprint, scoped separately to an app.
/// A pending invocation must additionally match the live registration ID.
/// Custom tools must supply the actual cached JavaScript body here.
pub fn tool_identity(tool: &ToolDescriptor, custom_code: Option<&str>) -> String {
    let mut definition = serde_json::json!([
        "ternlet-tool-v1",
        tool.source,
        tool.name,
        tool.description,
        tool.input_schema,
        tool.output_schema,
        tool.annotations,
        tool.auto_submit,
        custom_code
    ]);
    definition.sort_all_objects();
    let mut fingerprint = String::with_capacity(64);
    for byte in Sha256::digest(definition.to_string().as_bytes()) {
        write!(fingerprint, "{byte:02x}").expect("write to string");
    }
    fingerprint
}

#[cfg(test)]
mod tests;
