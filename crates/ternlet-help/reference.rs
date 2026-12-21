//! Shared build-time reference. New bindings must include a human-readable description.
use crate::addresses;
use std::fs;

fn shortcuts() -> String {
    println!("cargo:rerun-if-changed=../app/src/browser.rs");
    let source = fs::read_to_string("../app/src/browser.rs").unwrap();
    let body = source
        .split_once("pub fn bind_browser_keys(")
        .unwrap()
        .1
        .split_once("\n}")
        .unwrap()
        .0;
    let mut result = String::from("\n\n## Browser keys\n\n");
    for binding in body.split("KeyBinding::new(").skip(1) {
        let mut args = binding.trim().split(',');
        let key = args.next().unwrap().trim_matches('"');
        let name = args.next().unwrap().trim();
        let label = match name {
            "OpenCommandPalette" => "Open the command palette",
            "FocusUrlBar" => "Select the address bar",
            "NewTab" => "Open a new tab",
            "NewInPrivateTab" => "Open an InPrivate tab",
            "ReopenClosedTab" => "Reopen the last closed tab",
            "CloseTab" => "Close this tab",
            "NextTab" => "Switch to the next tab",
            "PrevTab" => "Switch to the previous tab",
            "SearchTabs" => "Search tabs",
            "TabContext" => "Open the tab menu",
            "SelectTab9" => "Switch to the last tab",
            s if s.starts_with("SelectTab") => "Switch to the numbered tab",
            "GoBack" => "Go back",
            "GoForward" => "Go forward",
            "ReloadPage" => "Reload the page",
            "FindInPage" => "Find on the page",
            "ToggleDownloads" => "Show or hide downloads",
            "ZoomIn" => "Zoom in",
            "ZoomOut" => "Zoom out",
            "ZoomReset" => "Reset zoom",
            "FocusAgentChat" => "Focus agent chat",
            "ShowAgents" => "Show the Agents overview",
            "OpenToolsInspector" => "Open Page tools",
            "ToggleSideDock" => "Show or hide the side panel",
            "ToggleBookmarksBar" => "Show or hide the favorites bar",
            "AddFavorite" => "Save or edit a favorite",
            "OpenFile" => "Open a local file",
            "ToggleFullScreen" => "Enter or leave fullscreen",
            "ManageFavorites" => "Manage favorites",
            "FocusFavorites" => "Focus favorites",
            "OpenDevTools" => "Open developer tools",
            "EscapePressed" => "Dismiss the current browser control",
            "OpenHelp" => "Open Help for the current task",
            _ => panic!("Add a Help description for {name} in reference.rs"),
        };
        let display = key
            .strip_suffix("--")
            .map(|k| format!("{k}-minus"))
            .unwrap_or_else(|| key.to_owned());
        let keys = display
            .split('-')
            .map(|k| match k {
                "ctrl" => "Ctrl".into(),
                "shift" => "Shift".into(),
                "alt" => "Alt".into(),
                "tab" => "Tab".into(),
                "left" => "←".into(),
                "right" => "→".into(),
                "escape" => "Esc".into(),
                "pageup" => "Page Up".into(),
                "pagedown" => "Page Down".into(),
                "minus" => "-".into(),
                _ => k.to_uppercase(),
            })
            .collect::<Vec<_>>()
            .join("+");
        result.push_str(&format!("- `{keys}` {label}\n"));
    }
    assert!(result.contains("`Ctrl+T`"));
    result
}

pub fn appendix(id: &str) -> String {
    match id {
        "shortcuts" => shortcuts(),
        "reference/file-formats" => {
            println!("cargo:rerun-if-changed=../webview-host/src/local_file.rs");
            let source = fs::read_to_string("../webview-host/src/local_file.rs").unwrap();
            let formats = source
                .split_once("pub const EXTENSIONS:")
                .unwrap()
                .1
                .split_once("= &[")
                .unwrap()
                .1
                .split_once("];")
                .unwrap()
                .0;
            let items = formats
                .split('"')
                .skip(1)
                .step_by(2)
                .map(|ext| format!("`.{ext}`"))
                .collect::<Vec<_>>();
            assert!(items.len() > 1);
            format!(
                "\n\n## Extensions you can open with Ctrl+O\n\n{}",
                items.join(", ")
            )
        }
        "reference/addresses" => {
            let mut list = String::from("\n\n## Built-in pages\n\n");
            for (url, label) in [
                (addresses::HELP, "Ternlet Help"),
                (addresses::NEW_TAB, "Your New Tab page"),
                (addresses::SEARCH, "The built-in search page"),
                (addresses::FAVORITES, "All favorites"),
                (addresses::CANVAS, "The built-in Canvas editor"),
                (addresses::PLAYGROUND, "WebMCP Playground"),
            ] {
                list.push_str(&format!("- `{url}` {label}\n"));
            }
            list
        }
        _ => String::new(),
    }
}
