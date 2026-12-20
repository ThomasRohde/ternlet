//! User-initiated file opening and per-tab save monitoring.
use super::*;
use std::path::Path;
use std::time::{Duration, SystemTime};

pub(super) fn launch_target(raw: &str) -> Result<String, &'static str> {
    if local_file::is_file(raw) {
        return local_file::resolve(raw);
    }
    if raw.starts_with("http://") || raw.starts_with("https://") {
        return Ok(raw.to_owned());
    }
    let path = Path::new(raw);
    if path.is_absolute() || raw.starts_with(['/', '\\']) || raw.contains(':') {
        return local_file::from_path(path);
    }
    let absolute = std::path::absolute(path).map_err(|_| "Cannot resolve the path.")?;
    local_file::from_path(&absolute)
}

pub(super) fn filename(url: &str) -> Option<String> {
    local_file::path(url)?
        .file_name()?
        .to_str()
        .map(str::to_owned)
}

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
struct Stamp(Option<(SystemTime, u64)>);

impl Stamp {
    fn read(path: &Path) -> Self {
        Self(
            std::fs::metadata(path)
                .ok()
                .and_then(|m| Some((m.modified().ok()?, m.len()))),
        )
    }
}

/// Require two matching observations so an editor can finish an atomic replacement.
#[derive(Default)]
struct Changes {
    baseline: Option<Stamp>,
    pending: Option<Stamp>,
}

impl Changes {
    fn observe(&mut self, next: Stamp) -> bool {
        if *self.baseline.get_or_insert(next) == next {
            self.pending = None;
            return false;
        }
        if self.pending.replace(next) != Some(next) {
            return false;
        }
        self.baseline = Some(next);
        self.pending = None;
        true
    }
}

impl BrowserApp {
    pub(super) fn choose_files(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let private = self.active_tab().is_some_and(|t| t.is_inprivate);
        let paths = cx.prompt_for_paths(PathPromptOptions {
            files: true,
            directories: false,
            multiple: true,
            prompt: Some("Open file".into()),
        });
        cx.spawn_in(window, async move |this, cx| {
            let Ok(Ok(Some(paths))) = paths.await else {
                return;
            };
            let _ = this.update_in(cx, |this, window, cx| {
                for path in paths {
                    this.open_chosen(local_file::from_path(&path), private, window, cx);
                }
            });
        })
        .detach();
    }

    pub(super) fn open_chosen(
        &mut self,
        result: Result<String, &'static str>,
        private: bool,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        match result {
            Ok(url)
                if self
                    .active_tab()
                    .is_some_and(|t| t.is_new_tab() && t.is_inprivate == private) =>
            {
                self.navigate_active_to(&url, window, cx)
            }
            Ok(url) => self.open_tab(url, private, window, cx),
            Err(message) => self.set_status_toast(message, true, cx),
        }
    }

    pub(super) fn toggle_file_reload(
        &mut self,
        id: TabId,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let Some(tab) = self.tab_mut(id) else {
            return;
        };
        let Some(path) = local_file::path(&tab.url) else {
            return;
        };
        if tab.file_watch.take().is_some() {
            self.set_status_toast("Automatic reload off", false, cx);
            return;
        }
        let token = Uuid::new_v4();
        tab.file_watch = Some(token);
        let runtime = self.runtime.clone();
        let path = Arc::new(path);
        cx.spawn_in(window, async move |this, cx| {
            let mut changes = Changes::default();
            loop {
                let file = path.clone();
                let Ok(stamp) = runtime.spawn_blocking(move || Stamp::read(&file)).await else {
                    break;
                };
                let keep = this.update_in(cx, |this, _, cx| {
                    let Some(tab) = this
                        .tabs
                        .iter()
                        .find(|t| t.id == id && t.file_watch == Some(token))
                    else {
                        return false;
                    };
                    if local_file::path(&tab.url).as_ref() != Some(path.as_ref()) {
                        return false;
                    }
                    if !tab.loading && changes.observe(stamp) {
                        if stamp.0.is_none() {
                            this.set_status_toast(
                                "File unavailable. Waiting for it to return.",
                                true,
                                cx,
                            );
                        } else if let Some(host) = &this.webview_host {
                            host.reload(id);
                        }
                    }
                    true
                });
                if !matches!(keep, Ok(true)) {
                    break;
                }
                cx.background_executor()
                    .timer(Duration::from_millis(350))
                    .await;
            }
        })
        .detach();
        self.set_status_toast("Reloading this tab when the file changes", false, cx);
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[::core::prelude::v1::test]
    fn saves_are_coalesced_and_recreation_is_detected() {
        let mut w = Changes::default();
        let s = |n| Stamp(Some((SystemTime::UNIX_EPOCH, n)));
        let observations = [
            s(1),
            Stamp(None),
            s(2),
            s(3),
            s(3),
            s(3),
            Stamp(None),
            Stamp(None),
            s(3),
            s(3),
        ];
        assert_eq!(
            observations.map(|n| w.observe(n)),
            [
                false, false, false, false, true, false, false, true, false, true
            ]
        );
    }

    #[::core::prelude::v1::test]
    fn command_line_accepts_relative_files_and_urls_without_searching() {
        assert!(
            launch_target(r".\dist\report #1.htm")
                .unwrap()
                .ends_with("/dist/report%20%231.htm")
        );
        assert_eq!(
            launch_target("https://example.org").unwrap(),
            "https://example.org"
        );
        assert!(launch_target("bad.exe").is_err());
    }
}
