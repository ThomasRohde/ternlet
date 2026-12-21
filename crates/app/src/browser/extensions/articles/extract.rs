//! Parse inert markup and return only bounded text, never DOM nodes or URLs.
use html5ever::{parse_document, tendril::TendrilSink};
use markup5ever_rcdom::{Handle, NodeData, RcDom};
use serde_json::{Value, json};

const EMPTY: &str = "No readable article text was found. Try the original page.";
const LIMIT: usize = 100_000;

#[derive(Default)]
struct Content {
    blocks: Vec<(&'static str, String)>,
    pending: String,
    title: String,
    heading: String,
    best: Option<(usize, usize, usize)>,
    length: usize,
    truncated: bool,
}

impl Content {
    fn flush(&mut self, kind: &'static str) {
        let raw = std::mem::take(&mut self.pending);
        let mut text = if kind == "pre" {
            raw.trim_end().to_owned()
        } else {
            raw.split_whitespace().collect::<Vec<_>>().join(" ")
        };
        if text.is_empty() || self.truncated {
            return;
        }
        let remaining = LIMIT - self.length;
        if let Some((idx, _)) = text.char_indices().nth(remaining) {
            text.truncate(idx);
            self.truncated = true;
        }
        self.length += text.chars().count();
        if !text.is_empty() {
            self.blocks.push((kind, text));
        }
        self.truncated |= self.blocks.len() >= 1000;
    }

    fn walk(&mut self, node: &Handle, depth: usize, kind: &'static str, header: bool) {
        if self.truncated {
            return;
        }
        if depth > 96 {
            return;
        }
        let mut tag = "";
        let mut priority = 0;
        match &node.data {
            NodeData::Text { contents } => {
                if !header {
                    self.pending.push_str(&contents.borrow());
                }
                return;
            }
            NodeData::Element { name, attrs, .. } => {
                tag = name.local.as_ref();
                if matches!(
                    tag,
                    "script"
                        | "style"
                        | "template"
                        | "noscript"
                        | "iframe"
                        | "svg"
                        | "nav"
                        | "aside"
                        | "footer"
                        | "form"
                        | "button"
                        | "select"
                        | "textarea"
                        | "dialog"
                        | "video"
                        | "audio"
                        | "canvas"
                ) {
                    return;
                }
                if tag == "br" {
                    self.pending.push('\n');
                    return;
                }
                priority = match tag {
                    "article" => 3,
                    "main" => 2,
                    _ => 0,
                };
                for attr in attrs.borrow().iter() {
                    let v = attr.value.as_ref();
                    match attr.name.local.as_ref() {
                        "hidden" | "inert" => return,
                        "aria-hidden" if v == "true" => return,
                        "role"
                            if matches!(
                                v,
                                "navigation"
                                    | "complementary"
                                    | "contentinfo"
                                    | "dialog"
                                    | "banner"
                            ) =>
                        {
                            return;
                        }
                        "role" if v == "main" => priority = priority.max(2),
                        "itemprop" if v == "articleBody" => priority = 4,
                        "id" | "class" => {
                            for token in v.split_whitespace() {
                                match token {
                                    "comments" | "related-posts" | "share-buttons"
                                    | "newsletter" | "social-share" | "post-footer" => return,
                                    "post-body" | "article-body" | "entry-content"
                                    | "post-content" => priority = 4,
                                    _ => {}
                                }
                            }
                        }
                        _ => {}
                    }
                }
            }
            _ => {}
        }
        let boundary = kind != "pre"
            && (priority > 0
                || matches!(
                    tag,
                    "div"
                        | "body"
                        | "section"
                        | "header"
                        | "main"
                        | "article"
                        | "p"
                        | "li"
                        | "pre"
                        | "blockquote"
                        | "h1"
                        | "h2"
                        | "h3"
                        | "h4"
                        | "h5"
                        | "h6"
                        | "title"
                        | "figcaption"
                        | "tr"
                        | "hr"
                ));
        if boundary {
            self.flush(kind);
        }
        let start = self.blocks.len();
        let size = self.length;
        let next = if !boundary {
            kind
        } else {
            match tag {
                "pre" => "pre",
                "li" => "li",
                "blockquote" => "quote",
                "h1" | "h2" | "h3" | "h4" | "h5" | "h6" => "h",
                _ => kind,
            }
        };
        for child in node.children.borrow().iter() {
            self.walk(
                child,
                depth + 1,
                next,
                (header || tag == "header") && tag != "h1",
            );
        }
        if boundary && matches!(tag, "title" | "h1") {
            let value = self
                .pending
                .split_whitespace()
                .collect::<Vec<_>>()
                .join(" ")
                .chars()
                .take(360)
                .collect();
            if tag == "title" {
                self.title = value;
            } else if self.heading.is_empty() {
                self.heading = value;
            }
            self.pending.clear();
        } else if boundary {
            self.flush(next);
        }
        if priority > 0 {
            let score = (self.length - size) * priority;
            if score > self.best.map_or(0, |b| b.0) {
                self.best = Some((score, start, self.blocks.len()));
            }
        }
    }
}

pub(super) fn article(body: &str, plain: bool) -> Result<Value, String> {
    let mut c = Content::default();
    if plain {
        c.pending = body.to_owned();
        c.flush("pre");
    } else {
        let dom = parse_document(RcDom::default(), Default::default()).one(body);
        c.walk(&dom.document, 0, "p", false);
        c.flush("p");
    }
    let (_, start, end) = c.best.unwrap_or((0, 0, c.blocks.len()));
    let parts = &c.blocks[start..end];
    if !parts.iter().any(|(k, text)| {
        *k != "h" && (text.split_whitespace().count() > 4 || text.chars().count() > 60)
    }) {
        return Err(EMPTY.into());
    }
    let blocks: Vec<_> = parts
        .iter()
        .map(|(kind, text)| json!({"type":kind,"text":text}))
        .collect();
    Ok(
        json!({"articleTitle":if c.heading.is_empty() {c.title} else {c.heading}, "blocks":blocks,"truncated":c.truncated}),
    )
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn publisher_layout() {
        let value=article(r#"<title>Page · Site</title><main><header><h1>The story</h1></header>
        <aside>Share</aside><article id="post-body"><div><p>Hello &amp; welcome to our <a href="/">home</a>.
        <script>bad()</script><span hidden>secret</span></p><h2>Section</h2><ul><li>One<li>Two</ul>
        <blockquote><p>Thoughts</p></blockquote><pre>  a<br>b</pre></div></article>
        <footer>Links</footer></main>"#,false).unwrap();
        assert_eq!(value["articleTitle"], "The story");
        assert_eq!(
            value["blocks"],
            json!([
                {"type":"p","text":"Hello & welcome to our home."},{"type":"h","text":"Section"},
                {"type":"li","text":"One"},{"type":"li","text":"Two"},
                {"type":"quote","text":"Thoughts"},{"type":"pre","text":"  a\nb"}
            ])
        );
    }
    #[test]
    fn handles_fallback_empty_and_limits() {
        assert!(
            article(
                "<h1>Loading</h1><script>this is not the text of the story</script>",
                false
            )
            .is_err()
        );
        let v = article("<title>News</title><p>Here is a short report", false).unwrap();
        assert_eq!(v["articleTitle"], "News");
        let v = article(&"é".repeat(LIMIT + 5), true).unwrap();
        assert_eq!(v["truncated"], true);
        assert_eq!(
            v["blocks"][0]["text"].as_str().unwrap().chars().count(),
            LIMIT
        );
    }
}
