//! Only controllers created explicitly for ternlet://help receive these assets.
//! Keep the WebView2 implementation address out of tabs, sessions and Favorites.
const ORIGIN: &str = "https://help.ternlet.invalid/";

pub fn is_help(url: &str) -> bool {
    ternlet_help::route(url).is_some()
}

pub(crate) fn engine(url: &str) -> String {
    match ternlet_help::route(url) {
        Some(path) => format!("{ORIGIN}{path}"),
        None => url.into(),
    }
}

pub(crate) fn address(url: &str) -> Option<String> {
    let path = url.strip_prefix(ORIGIN)?;
    let address = if path.is_empty() {
        ternlet_help::ROOT.to_owned()
    } else {
        format!("{}/{path}", ternlet_help::ROOT)
    };
    is_help(&address).then_some(address)
}

pub(crate) fn display(url: String, help: bool) -> String {
    if help {
        address(&url).unwrap_or(url)
    } else {
        url
    }
}

pub(crate) fn allows_message(help: bool, source: &str, op: &str) -> bool {
    if help {
        address(source).is_some() && op.starts_with("help.")
    } else {
        !op.starts_with("help.")
    }
}

#[cfg(windows)]
pub(super) fn attach(
    view: &webview2_com::Microsoft::Web::WebView2::Win32::ICoreWebView2,
    environment: &webview2_com::Microsoft::Web::WebView2::Win32::ICoreWebView2Environment,
) -> windows_core::Result<()> {
    use webview2_com::{
        Microsoft::Web::WebView2::Win32::COREWEBVIEW2_WEB_RESOURCE_CONTEXT_ALL,
        WebResourceRequestedEventHandler, take_pwstr,
    };
    use windows::Win32::UI::Shell::SHCreateMemStream;
    use windows_core::{HSTRING, PWSTR, w};
    let env = environment.clone();
    let handler = WebResourceRequestedEventHandler::create(Box::new(move |_, args| {
        let Some(args) = args else { return Ok(()) };
        let mut uri = PWSTR::null();
        unsafe {
            args.Request()?.Uri(&mut uri)?;
        }
        let url = take_pwstr(uri);
        let path = url
            .strip_prefix(ORIGIN)
            .unwrap_or("")
            .split('#')
            .next()
            .unwrap();
        let content = if address(&url).is_some() {
            ternlet_help::asset("ui/index.html")
        } else {
            ternlet_help::asset(path)
        };
        let (mime, bytes) = content.unwrap_or(("text/plain", b"Unavailable"));
        let headers = HSTRING::from(format!(
            "Content-Type: {mime}\r\nCache-Control: no-store\r\nX-Content-Type-Options: nosniff\r\nReferrer-Policy: no-referrer\r\nContent-Security-Policy: default-src 'none'; script-src 'self'; connect-src 'self'; img-src 'self'; style-src 'self'; frame-ancestors 'none'; base-uri 'none'; form-action 'none'"
        ));
        unsafe {
            let stream = SHCreateMemStream(Some(bytes));
            let (code, reason) = if content.is_some() {
                (200, w!("OK"))
            } else {
                (404, w!("Not Found"))
            };
            let response =
                env.CreateWebResourceResponse(stream.as_ref(), code, reason, &headers)?;
            args.SetResponse(&response)?;
        }
        Ok(())
    }));
    let mut token = 0;
    unsafe {
        view.AddWebResourceRequestedFilter(
            w!("https://help.ternlet.invalid/*"),
            COREWEBVIEW2_WEB_RESOURCE_CONTEXT_ALL,
        )?;
        view.add_WebResourceRequested(&handler, &mut token)?;
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn only_a_dedicated_help_controller_with_a_handbook_document_can_request_help() {
        for url in [
            "ternlet://help",
            "ternlet://help/agents/setup#choose",
            "ternlet://help/unknown",
        ] {
            let source = engine(url);
            assert_eq!(address(&source).as_deref(), Some(url));
            assert!(allows_message(true, &source, "help.ask"));
            assert!(!allows_message(false, &source, "help.ask"));
            assert!(!allows_message(true, &source, "canvas.install"));
        }
        for source in [
            "https://help.ternlet.invalid.example/",
            "https://help.ternlet.invalid@evil.test/",
            "https://help.ternlet.invalid/ui/help.js",
            "https://example.test/",
            "https://canvas.ternlet.invalid/",
        ] {
            assert!(!allows_message(true, source, "help.action"));
            assert!(!allows_message(false, source, "help.ask"));
        }
    }
}
