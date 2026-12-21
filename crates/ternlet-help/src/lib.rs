//! The installed handbook. No file, network, profile or agent access.
use serde_json::{Value, json};
use std::sync::LazyLock;

pub mod addresses;
pub use addresses::HELP as ROOT;
pub const VERSION: &str = env!("CARGO_PKG_VERSION");
const CATALOG: &[u8] = include_bytes!(concat!(env!("OUT_DIR"), "/catalog.json"));
include!(concat!(env!("OUT_DIR"), "/assets.rs"));

static BOOK: LazyLock<Value> =
    LazyLock::new(|| serde_json::from_slice(CATALOG).expect("validated Help catalog"));

pub fn articles() -> impl Iterator<Item = &'static Value> {
    BOOK["groups"]
        .as_array()
        .unwrap()
        .iter()
        .flat_map(|group| group["articles"].as_array().unwrap())
        .map(|id| &BOOK["articles"][id.as_str().unwrap()])
}

pub fn actions() -> impl Iterator<Item = &'static str> {
    BOOK["actions"]
        .as_array()
        .unwrap()
        .iter()
        .map(|s| s.as_str().unwrap())
}

pub fn verify(version: &str) -> bool {
    version == VERSION
        && BOOK["version"] == VERSION
        && articles().all(|a| !a["html"].as_str().unwrap_or("").is_empty())
        && [
            "ui/index.html",
            "ui/help.css",
            "ui/help.js",
            "catalog.json",
            "logo.png",
        ]
        .iter()
        .all(|p| asset(p).is_some_and(|(_, data)| !data.is_empty()))
        && known("getting-started")
        && known("whats-new")
        && !search("Canvas")["results"].as_array().unwrap().is_empty()
}

/// Accept only handbook routes. Paths are never passed to the filesystem.
pub fn route(url: &str) -> Option<&str> {
    let (prefix, tail) = url.trim().split_at_checked(ROOT.len())?;
    if !prefix.eq_ignore_ascii_case(ROOT) {
        return None;
    }
    if tail.is_empty() {
        return Some("");
    }
    let path = tail.strip_prefix('/')?.trim_end_matches('/');
    (path.len() <= 256
        && !path.contains("//")
        && path
            .bytes()
            .all(|c| c.is_ascii_alphanumeric() || matches!(c, b'-' | b'/' | b'#' | b'_')))
    .then_some(path)
}

pub fn known(id: &str) -> bool {
    BOOK["articles"].get(id).is_some()
}

pub fn read(article: &str) -> Value {
    let id = route(article)
        .unwrap_or(article)
        .split('#')
        .next()
        .unwrap_or("");
    let Some(row) = BOOK["articles"].get(id) else {
        return json!({"error":"Unknown article. Search the installed Ternlet Help first.","version":VERSION});
    };
    json!({"version":VERSION,"id":id,"url":format!("{ROOT}/{id}"),"title":row["title"],
          "summary":row["summary"],"content":row["content"],"related":row["related"]})
}

struct Entry {
    row: &'static Value,
    title: String,
    tags: String,
    headings: String,
    body: String,
}

fn normalize(input: &str) -> String {
    input
        .to_lowercase()
        .split(|c: char| !c.is_alphanumeric() && c != '+')
        .filter(|w| !w.is_empty())
        .collect::<Vec<_>>()
        .join(" ")
}
static INDEX: LazyLock<Vec<Entry>> = LazyLock::new(|| {
    articles()
        .map(|row| {
            let word = |name: &str| normalize(row[name].as_str().unwrap());
            Entry {
                row,
                title: word("title"),
                tags: normalize(&format!("{} {}", row["keywords"], row["id"])),
                headings: word("headings"),
                body: format!("{} {}", word("summary"), word("content")),
            }
        })
        .collect()
});

fn score(e: &Entry, term: &str) -> usize {
    let weight = |s: &str| {
        if s.split_whitespace().any(|w| w == term) {
            2
        } else if term.len() >= 3 && s.contains(term) {
            1
        } else {
            0
        }
    };
    let exact =
        weight(&e.title) * 14 + weight(&e.tags) * 9 + weight(&e.headings) * 6 + weight(&e.body) * 2;
    if exact > 0 || !(4..=24).contains(&term.len()) {
        return exact;
    }
    // A close title match beats an incidental keyword in a different topic.
    let near = |w: &str| w.len().abs_diff(term.len()) <= 1 && strsim::osa_distance(w, term) <= 1;
    if e.title.split_whitespace().any(near) {
        18
    } else if e.tags.split_whitespace().any(near) {
        8
    } else {
        0
    }
}

fn excerpt(row: &Value, terms: &[&str]) -> String {
    let body = row["content"].as_str().unwrap();
    let line = body
        .lines()
        .filter(|s| s.len() > 28 && !s.starts_with(['#', '[', '!']))
        .max_by_key(|s| {
            let text = s.to_lowercase();
            terms.iter().filter(|term| text.contains(**term)).count()
        })
        .filter(|s| terms.iter().any(|term| s.to_lowercase().contains(term)))
        .unwrap_or(row["summary"].as_str().unwrap());
    let mut text = line
        .trim_start_matches(['-', ' ', '>'])
        .replace(['*', '`'], "");
    while let Some((before, after)) = text.split_once("](") {
        let Some((_, tail)) = after.split_once(')') else {
            break;
        };
        text = format!("{}{tail}", before.replace('[', ""));
    }
    if text.chars().count() > 175 {
        format!("{}…", text.chars().take(172).collect::<String>().trim_end())
    } else {
        text
    }
}

pub fn search(query: &str) -> Value {
    let phrase = normalize(&query.chars().take(200).collect::<String>());
    let mut terms: Vec<_> = phrase
        .split_whitespace()
        .filter(|s| {
            !matches!(
                *s,
                "am" | "are"
                    | "and"
                    | "me"
                    | "keep"
                    | "since"
                    | "being"
                    | "between"
                    | "this"
                    | "these"
                    | "i"
                    | "my"
                    | "a"
                    | "an"
                    | "how"
                    | "do"
                    | "what"
                    | "can"
                    | "the"
                    | "in"
                    | "is"
                    | "to"
                    | "with"
                    | "for"
                    | "on"
                    | "of"
                    | "why"
                    | "does"
                    | "ternlet"
            )
        })
        .take(10)
        .collect();
    if terms.is_empty() && phrase.split_whitespace().any(|s| s == "ternlet") {
        terms.push("ternlet");
    }
    let mut results = Vec::new();
    if !terms.is_empty() {
        for e in INDEX.iter() {
            let mut weight = 0;
            let mut matched = 0;
            for term in &terms {
                let v = score(e, term);
                if v > 0 {
                    matched += 1;
                    weight += v;
                }
            }
            if matched == 0 || matched * 2 < terms.len() {
                continue;
            }
            if e.title == phrase {
                weight += 150;
            } else if e.title.contains(&phrase) {
                weight += 60;
            }
            if e.tags.contains(&phrase) {
                weight += 30;
            }
            results.push((matched * 80 + weight, e.row));
        }
    }
    results.sort_by_key(|(score, _)| std::cmp::Reverse(*score));
    let rows = results
        .into_iter()
        .take(10)
        .map(|(_, a)| {
            let id = a["id"].as_str().unwrap();
            json!({"id":id,"title":a["title"],"summary":a["summary"],"excerpt":excerpt(a,&terms),
               "url":format!("{ROOT}/{id}"),"related":a["related"]})
        })
        .collect::<Vec<_>>();
    json!({"version":VERSION,"results":rows})
}

#[cfg(test)]
#[path = "../validation.rs"]
mod validation;

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn exact_routes_and_release() {
        assert!(verify(VERSION));
        assert!(!verify("0.0.0"));
        for bad in [
            "ternlet://help.evil/",
            "ternlet://help@evil",
            "ternlet://help/../x",
            "ternlet://help/a%00",
            "file:///tmp",
        ] {
            assert!(route(bad).is_none());
        }
        assert_eq!(
            route("Ternlet://Help/agents/permissions#access"),
            Some("agents/permissions#access")
        );
        assert!(asset("../Cargo.toml").is_none());
        assert!(read("not-a-guide").get("error").is_some());
        for a in articles() {
            let id = a["id"].as_str().unwrap();
            assert_eq!(read(&format!("{ROOT}/{id}"))["content"], a["content"]);
        }
    }
    #[test]
    fn useful_searches() {
        for (q, id) in [
            ("permissons", "agents/permissions"),
            ("How do I connect Codex?", "agents/setup"),
            ("What can my agent see?", "privacy"),
            (
                "Why am I being asked to approve this?",
                "agents/permissions",
            ),
            ("How do I review permissions?", "agents/permissions"),
            ("YOLO mode", "agents/trust"),
            ("Do not trust", "agents/permissions"),
            ("read_article", "extensions"),
            ("Send arguments", "agents/reviews"),
            ("Always chat", "agents/reviews"),
            ("geometry_eval", "agents/reviews"),
            ("share a PDF", "agents/documents"),
            ("restore tabs", "browser/history"),
            ("what's new since 1.20", "whats-new"),
            ("local files", "browser/local-files"),
            ("shortcuts", "shortcuts"),
            ("parallel agents", "agents/parallel-agents"),
            ("bookmarks", "browser/favorites"),
            ("extensions", "extensions"),
            ("full page extension", "extensions"),
            ("Hacker News reader", "extensions"),
            ("Read linked public articles", "extensions"),
            ("Open original", "extensions"),
            ("Trust reads", "extensions"),
            ("Trust & auto-load", "extensions"),
            ("load stories automatically", "extensions"),
            ("stop trusting", "extensions/manage"),
            ("turn off auto-load", "extensions/manage"),
            ("Use by default", "extensions"),
            ("show original", "extensions"),
            ("build a reading list extension", "extensions/build"),
            ("revoke extension access", "extensions/manage"),
            ("canvas", "canvas"),
            ("How do I make a Canvas my start page?", "canvas/install"),
            (
                "How do I work with multiple agents?",
                "agents/parallel-agents",
            ),
            ("What’s new since my previous version?", "whats-new"),
        ] {
            let hits = search(q);
            assert!(
                hits["results"]
                    .as_array()
                    .unwrap()
                    .iter()
                    .take(3)
                    .any(|s| s["id"] == id),
                "{q}: {hits}"
            );
        }
        for q in ["permissons", "permissions", "permisisons"] {
            assert_eq!(search(q)["results"][0]["id"], "agents/permissions", "{q}");
        }
        assert_eq!(
            search("What is Ternlet?")["results"][0]["id"],
            "getting-started"
        );
        assert_eq!(search("jszjrtyb")["results"], json!([]));
        assert_eq!(search("  ")["results"], json!([]));
    }
}
