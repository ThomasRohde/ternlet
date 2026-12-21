//! Public article text for reviewed site readers. Never hand a package an
//! unrestricted HTTP client, raw HTML, response headers or browser cookies.
use super::*;
use crate::{
    extensions::regular_url,
    permissions::{Site, TrustLevel},
};
use reqwest::{Url, header};
use std::collections::BTreeSet;
use std::net::IpAddr;

mod extract;

const MISSING: &str = "This link is no longer on the current listing.";
const PRIVATE: &str = "Only public HTTPS pages are available for inline reading.";
const UNAVAILABLE: &str = "The publisher could not be reached. Try again or open the original.";
const UNSUPPORTED: &str = "This format needs the original page.";
const MAX_BYTES: usize = 2 * 1024 * 1024;

#[derive(Default)]
pub(super) struct Reader {
    links: BTreeSet<String>,
    task: Option<tokio::task::AbortHandle>,
    last: Option<Instant>,
}

impl Drop for Reader {
    fn drop(&mut self) {
        if let Some(task) = self.task.take() {
            task.abort();
        }
    }
}

impl Reader {
    pub(super) fn set_links(&mut self, values: &[Value]) {
        self.links = values
            .iter()
            .filter_map(Value::as_str)
            .filter(|s| {
                s.len() <= 2048
                    && regular_url(s)
                    && Url::parse(s).is_ok_and(|url| url.as_str() == *s)
            })
            .map(str::to_owned)
            .collect();
    }
}

#[derive(Clone)]
struct Blocks {
    profile: BTreeSet<String>,
    legacy: BTreeSet<String>,
}
impl Blocks {
    fn allowed(&self, url: &str) -> bool {
        let site = Site {
            current: url,
            committed: Some(url),
        };
        !self.profile.iter().any(|s| site.blocked_by(s))
            && !self.legacy.iter().any(|s| site.legacy_blocked_by(s))
    }
}

impl BrowserApp {
    fn article_blocks(&self) -> Blocks {
        Blocks {
            profile: self.settings.permissions.blocked_sites.clone(),
            legacy: self.settings.denied_origins.clone(),
        }
    }

    pub(super) fn article_request(
        &mut self,
        id: u64,
        op: &str,
        args: &Value,
        confirmed: bool,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> ExtResult<Option<Value>> {
        let p = self.extensions.panel.as_ref().ok_or(MISSING)?;
        let url = args["url"]
            .as_str()
            .filter(|url| {
                p.pins.is_some()
                    && p.manifest.article_links.is_some()
                    && p.articles.links.contains(*url)
            })
            .ok_or(MISSING)?
            .to_string();
        let blocks = self.article_blocks();
        if !blocks.allowed(&url) || favorites::is_favorites_url(&url, &self.favorites_base_url) {
            return Err("This address is blocked.".into());
        }
        let open = op == "article.open";
        if !confirmed
            && (open || p.preview.is_some() || self.trust_level() == TrustLevel::DoNotTrust)
        {
            let title = if open {
                "Open the original in a new tab?"
            } else {
                "Read this public article without browser cookies?"
            };
            self.confirm_extension(id, op, args, title.into(), url, cx)?;
            return Ok(None);
        }
        if open {
            self.open_new_tab(url, window, cx);
            return Ok(Some(Value::Null));
        }
        let (run, epoch) = (p.run, p.epoch);
        let reader = &mut self.extensions.panel.as_mut().unwrap().articles;
        if reader
            .last
            .is_some_and(|t| t.elapsed() < Duration::from_millis(150))
        {
            return Err("Please wait a moment before selecting another story.".into());
        }
        reader.last = Some(Instant::now());
        if let Some(previous) = reader.task.take() {
            previous.abort();
        }
        let source = url.clone();
        let wait = self.runtime.spawn(async move {
            tokio::time::timeout(Duration::from_secs(14), fetch(source, blocks))
                .await
                .map_err(|_| "The article took too long to load.".to_string())?
        });
        reader.task = Some(wait.abort_handle());
        cx.spawn(async move |this, cx| {
            let result = wait
                .await
                .unwrap_or_else(|_| Err("Article request cancelled.".into()));
            let _ = this.update(cx, |app, _| {
                let Some(p) = app.extensions.panel.as_ref().filter(|p| p.run == run) else {
                    return;
                };
                let valid =
                    epoch == p.epoch && app.extension_current(p) && p.articles.links.contains(&url);
                let reply = result.and_then(|(text, route)| {
                    let blocks = app.article_blocks();
                    if !valid || !route.iter().all(|url| blocks.allowed(url)) {
                        return Err(MISSING.into());
                    }
                    Ok(text)
                });
                app.extension_reply(run, id, reply);
            });
        })
        .detach();
        Ok(None)
    }
}

// Use only globally routable addresses. Do not rely on the hostname for this
// check. Pin the validated answers for each connection, including redirects.
fn public(ip: IpAddr) -> bool {
    match ip {
        IpAddr::V4(v) => !matches!(
            v.octets(),
            [0 | 10 | 127, ..]
                | [100, 64..=127, ..]
                | [169, 254, ..]
                | [172, 16..=31, ..]
                | [192, 0, 0 | 2, _]
                | [192, 88, 99, _]
                | [192, 168, ..]
                | [198, 18 | 19, ..]
                | [198, 51, 100, _]
                | [203, 0, 113, _]
                | [224..=255, ..]
        ),
        IpAddr::V6(v) => {
            matches!(v.segments()[0], 0x2000..=0x3fff)
                && !matches!(
                    v.segments(),
                    [0x2001, 0..=0x1ff | 0xdb8, ..] | [0x2002, ..] | [0x3fff, 0..=0xfff, ..]
                )
        }
    }
}

fn publisher(url: &Url, blocks: &Blocks) -> ExtResult<String> {
    let host = url.domain().ok_or(PRIVATE)?;
    if url.scheme() != "https"
        || url.port().is_some()
        || !regular_url(url.as_str())
        || !blocks.allowed(url.as_str())
        || url.as_str().len() > 2048
        || !host.contains('.')
        || host.ends_with('.')
        || host.ends_with(".localhost")
        || host.ends_with(".local")
        || host.ends_with(".internal")
        || host.ends_with(".home.arpa")
    {
        return Err(PRIVATE.into());
    }
    Ok(host.into())
}

async fn fetch(source: String, blocks: Blocks) -> ExtResult<(Value, Vec<String>)> {
    let mut url = Url::parse(&source).map_err(|_| PRIVATE)?;
    let mut route = Vec::new();
    for _ in 0..5 {
        let host = publisher(&url, &blocks)?;
        route.push(url.to_string());
        let addresses: Vec<_> = tokio::net::lookup_host((host.as_str(), 443))
            .await
            .map_err(|_| UNAVAILABLE)?
            .collect();
        if addresses.is_empty() || addresses.iter().any(|a| !public(a.ip())) {
            return Err(PRIVATE.into());
        }
        let client = reqwest::Client::builder()
            .https_only(true)
            .no_proxy()
            .redirect(reqwest::redirect::Policy::none())
            .resolve_to_addrs(&host, &addresses)
            .referer(false)
            .user_agent(concat!(
                "Ternlet/",
                env!("CARGO_PKG_VERSION"),
                " (Article Reader)"
            ))
            .build()
            .map_err(|_| UNAVAILABLE)?;
        let mut response = client
            .get(url.clone())
            .header(header::ACCEPT, "text/html, text/plain;q=0.9")
            .send()
            .await
            .map_err(|_| UNAVAILABLE)?;
        if matches!(response.status().as_u16(), 301 | 302 | 303 | 307 | 308) {
            let next = response
                .headers()
                .get(header::LOCATION)
                .and_then(|v| v.to_str().ok())
                .ok_or(UNAVAILABLE)?;
            url = url.join(next).map_err(|_| UNAVAILABLE)?;
            continue;
        }
        if response.status() != reqwest::StatusCode::OK {
            return Err(format!(
                "The publisher returned HTTP {}. Open the original to continue.",
                response.status().as_u16()
            ));
        }
        let mime = response
            .headers()
            .get(header::CONTENT_TYPE)
            .and_then(|h| h.to_str().ok())
            .unwrap_or("")
            .split(';')
            .next()
            .unwrap_or("")
            .trim()
            .to_ascii_lowercase();
        if !matches!(
            mime.as_str(),
            "text/html" | "application/xhtml+xml" | "text/plain"
        ) {
            return Err(UNSUPPORTED.into());
        }
        let mut bytes = Vec::new();
        while let Some(chunk) = response.chunk().await.map_err(|_| UNAVAILABLE)? {
            if bytes.len() + chunk.len() > MAX_BYTES {
                return Err("This page is too large for inline reading.".into());
            }
            bytes.extend_from_slice(&chunk);
        }
        let text = tokio::task::spawn_blocking(move || {
            let body = std::str::from_utf8(&bytes).map_err(|_| UNSUPPORTED)?;
            extract::article(body, mime == "text/plain")
        })
        .await
        .map_err(|_| UNAVAILABLE)??;
        return Ok((text, route));
    }
    Err("Too many redirects. Open the original to continue.".into())
}

#[cfg(test)]
mod tests {
    use super::*;
    #[::core::prelude::v1::test]
    fn public_addresses_only() {
        for ip in [
            "0.0.0.0",
            "10.0.0.1",
            "127.0.0.1",
            "169.254.169.254",
            "172.16.0.1",
            "192.168.1.1",
            "100.64.0.1",
            "::1",
            "fc00::1",
            "fe80::1",
            "::ffff:127.0.0.1",
            "2002:7f00:1::",
            "2001:db8::1",
            "64:ff9b::1",
        ] {
            assert!(!public(ip.parse().unwrap()), "{ip}");
        }
        for ip in ["1.1.1.1", "2606:4700:4700::1111"] {
            assert!(public(ip.parse().unwrap()));
        }
    }

    #[::core::prelude::v1::test]
    fn link_replacement_and_redirect_policy() {
        let mut r = Reader::default();
        r.set_links(&[
            json!("https://example.org/a"),
            json!("file:///a"),
            json!("https://user@example.com/"),
        ]);
        assert_eq!(r.links.len(), 1);
        r.set_links(&[]);
        assert!(r.links.is_empty());
        let b = Blocks {
            profile: BTreeSet::from(["https://example.org/private".into()]),
            legacy: Default::default(),
        };
        let link = Url::parse("https://example.org/article").unwrap();
        assert!(publisher(&link, &b).is_ok());
        for next in [
            "/private/post",
            "//localhost/",
            "https://127.0.0.1/",
            "http://example.org/",
            "//example.org:8443/",
            "//a.local/",
            "//user:pass@example.org/",
            "//panel.ternlet.invalid/",
        ] {
            assert!(publisher(&link.join(next).unwrap(), &b).is_err(), "{next}");
        }
    }
}
