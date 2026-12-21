use serde_json::Value;
use std::collections::{BTreeMap, BTreeSet};

pub fn metadata(meta: &Value) -> Result<(), String> {
    for name in ["title", "summary"] {
        if meta[name].as_str().is_none_or(|v| v.trim().is_empty()) {
            return Err(format!("Missing {name}"));
        }
    }
    for name in ["keywords", "related"] {
        if meta[name].as_array().is_none_or(|v| {
            v.is_empty()
                || v.iter()
                    .any(|e| e.as_str().is_none_or(|v| v.trim().is_empty()))
        }) {
            return Err(format!("Invalid {name}"));
        }
    }
    Ok(())
}

pub fn navigation(index: &Value, files: &BTreeSet<String>) -> Result<(), String> {
    let mut ids = BTreeSet::new();
    for group in index.as_array().ok_or("Expected sections")? {
        if group["title"].as_str().is_none_or(|s| s.trim().is_empty()) {
            return Err("Missing section title".into());
        }
        let articles = group["articles"].as_array().ok_or("Missing articles")?;
        if articles.is_empty() {
            return Err("Empty section".into());
        }
        for item in articles {
            let id = item.as_str().ok_or("Missing article ID")?;
            if !id.split('/').all(|s| {
                !s.is_empty()
                    && s.bytes()
                        .all(|c| c.is_ascii_lowercase() || c.is_ascii_digit() || c == b'-')
            }) {
                return Err(format!("Invalid article ID {id}"));
            }
            if !ids.insert(id.to_owned()) {
                return Err(format!("Duplicate article {id}"));
            }
        }
    }
    if &ids != files || ids.is_empty() {
        return Err(format!(
            "Missing or orphaned articles: {:?}",
            ids.symmetric_difference(files).collect::<Vec<_>>()
        ));
    }
    Ok(())
}

pub fn links(
    id: &str,
    article: &Value,
    anchors: &BTreeMap<String, BTreeSet<String>>,
    actions: &[String],
    assets: &BTreeSet<String>,
) -> Result<(), String> {
    let html = article["html"].as_str().ok_or("No body")?;
    let hrefs = html
        .split("href=\"")
        .skip(1)
        .map(|p| p.split('"').next().unwrap());
    for href in hrefs.chain(
        article["related"]
            .as_array()
            .unwrap()
            .iter()
            .map(|p| p.as_str().unwrap()),
    ) {
        if let Some(action) = href.strip_prefix("#action/") {
            if !actions.iter().any(|a| a == action) {
                return Err(format!("Unknown action {action}"));
            }
        } else {
            let (page, anchor) = href.split_once('#').unwrap_or((href, ""));
            let dest = if page.is_empty() && !anchor.is_empty() {
                id
            } else {
                page
            };
            if anchors
                .get(dest)
                .is_none_or(|all| !anchor.is_empty() && !all.contains(anchor))
            {
                return Err(format!("Broken article link {href:?}"));
            }
        }
    }
    for src in html
        .split("src=\"")
        .skip(1)
        .map(|p| p.split('"').next().unwrap())
    {
        if !src.starts_with("assets/") || !assets.contains(src) {
            return Err(format!("Missing image {src}"));
        }
    }
    if html.contains("alt=\"\"") {
        return Err("Add descriptive alternative text".into());
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    #[test]
    fn incomplete_metadata_and_orphans_fail() {
        assert!(
            metadata(&json!({"summary":"Text","keywords":["start"],"related":["abc"]})).is_err()
        );
        let index = json!([{"title":"Agents","articles":["chat"]}]);
        assert!(navigation(&index, &BTreeSet::from(["chat".into(), "extra".into()])).is_err());
        assert!(navigation(&index, &BTreeSet::new()).is_err());
        assert!(
            navigation(
                &json!([{"title":"Agents","articles":["chat","chat"]}]),
                &BTreeSet::from(["chat".into()])
            )
            .is_err()
        );
    }

    #[test]
    fn catch_broken_links_anchors_images_and_unknown_commands() {
        let map = BTreeMap::from([("chat".into(), BTreeSet::from(["setup".into()]))]);
        let test = |html: &str| {
            links(
                "chat",
                &json!({"html":html,"related":["chat"]}),
                &map,
                &["agents".into()],
                &BTreeSet::new(),
            )
        };
        assert!(
            test(r##"<a href="chat#setup">Setup</a><a href="#action/agents">Open</a>"##).is_ok()
        );
        for html in [
            r#"<a href="other">"#,
            r#"<a href="chat#missing">"#,
            r##"<a href="#action/approve">"##,
            r#"<img src="assets/gone.png">"#,
            r#"<img src="https://example.test/x">"#,
        ] {
            assert!(test(html).is_err(), "{html}");
        }
    }
}
