//! Build the offline site and provider corpus from exactly the same handbook.
#[path = "src/addresses.rs"]
mod addresses;
mod reference;
mod validation;

use serde_json::{Value, json};
use std::collections::{BTreeMap, BTreeSet};
use std::{
    env, fs,
    path::{Path, PathBuf},
};

fn files(base: &Path, dir: &Path, result: &mut BTreeSet<String>) {
    for entry in fs::read_dir(dir).unwrap() {
        let path = entry.unwrap().path();
        if path.is_dir() {
            files(base, &path, result);
        } else {
            result.insert(
                path.strip_prefix(base)
                    .unwrap()
                    .to_str()
                    .unwrap()
                    .replace('\\', "/"),
            );
        }
    }
}

fn slug(text: &str) -> String {
    text.split(|c: char| !c.is_ascii_alphanumeric())
        .filter(|s| !s.is_empty())
        .collect::<Vec<_>>()
        .join("-")
        .to_lowercase()
}

fn main() {
    let help = Path::new("../../help");
    let out = PathBuf::from(env::var_os("OUT_DIR").unwrap());
    for path in ["articles", "assets", "ui", "actions.json", "index.json"] {
        println!("cargo:rerun-if-changed={}", help.join(path).display());
    }
    println!("cargo:rerun-if-changed=../../assets/ternlet-small.png");
    let index: Value = serde_json::from_slice(&fs::read(help.join("index.json")).unwrap()).unwrap();
    let actions: Vec<String> =
        serde_json::from_slice(&fs::read(help.join("actions.json")).unwrap()).unwrap();
    let mut ids = BTreeSet::new();
    let articles = help.join("articles");
    files(&articles, &articles, &mut ids);
    let ids = ids
        .iter()
        .map(|s| s.strip_suffix(".md").expect("Only .md articles").to_owned())
        .collect();
    validation::navigation(&index, &ids).unwrap();
    let mut assets = BTreeSet::new();
    for dir in ["ui", "assets"] {
        files(help, &help.join(dir), &mut assets);
    }
    let mut rows = BTreeMap::new();
    let mut anchors = BTreeMap::new();
    for id in ids {
        let raw = fs::read_to_string(articles.join(format!("{id}.md")))
            .unwrap()
            .replace("\r\n", "\n");
        let (header, source) = raw.split_once('\n').expect("Article requires a body");
        let mut row: Value = serde_json::from_str(header).unwrap_or_else(|e| panic!("{id}: {e}"));
        validation::metadata(&row).unwrap_or_else(|e| panic!("{id}: {e}"));
        let source = format!("{}{}", source.trim(), reference::appendix(&id));
        assert!(
            !source.is_empty() && source.chars().count() <= 16000,
            "{id}: empty article or over 16k characters"
        );
        // CommonMark sanitizes arbitrary protocols. Convert our closed action syntax
        // to an inert fragment, then validate the rendered hrefs before bundling.
        let mut html = markdown::to_html(&source.replace("](action:", "](#action/"));
        let mut headings = BTreeSet::new();
        let mut heading_text = Vec::new();
        for line in source.lines().filter_map(|s| s.strip_prefix("## ")) {
            let key = slug(line);
            assert!(
                !key.is_empty() && headings.insert(key.clone()),
                "{id}: duplicate/empty heading {line}"
            );
            heading_text.push(line);
            html = html.replacen("<h2>", &format!("<h2 id=\"{key}\">"), 1);
        }
        anchors.insert(id.clone(), headings);
        row["id"] = json!(id);
        row["html"] = json!(html);
        row["headings"] = json!(heading_text.join(" "));
        row["content"] = json!(source);
        rows.insert(id, row);
    }
    for (id, row) in &rows {
        validation::links(id, row, &anchors, &actions, &assets)
            .unwrap_or_else(|e| panic!("{id}: {e}"));
    }
    let catalog = json!({"version":env!("CARGO_PKG_VERSION"),"groups":index,"articles":rows,"actions":actions});
    fs::write(
        out.join("catalog.json"),
        serde_json::to_vec(&catalog).unwrap(),
    )
    .unwrap();

    let mut data = String::from(
        "pub fn asset(path:&str) -> Option<(&'static str,&'static [u8])> { match path {\n",
    );
    for name in assets {
        let mime = match name.rsplit('.').next().unwrap() {
            "html" => "text/html; charset=utf-8",
            "css" => "text/css; charset=utf-8",
            "js" => "text/javascript; charset=utf-8",
            "svg" => "image/svg+xml",
            "png" => "image/png",
            "webp" => "image/webp",
            "jpg" | "jpeg" => "image/jpeg",
            _ => panic!("Unsupported Help asset {name}"),
        };
        data.push_str(&format!("{name:?} => Some(({mime:?},include_bytes!(concat!(env!(\"CARGO_MANIFEST_DIR\"),\"/../../help/{name}\")))),\n"));
    }
    data.push_str(r#""catalog.json"=>Some(("application/json",CATALOG)),
        "logo.png"=>Some(("image/png",include_bytes!(concat!(env!("CARGO_MANIFEST_DIR"),"/../../assets/ternlet-small.png")))),
        _=>None, }}"#);
    fs::write(out.join("assets.rs"), data).unwrap();
}
