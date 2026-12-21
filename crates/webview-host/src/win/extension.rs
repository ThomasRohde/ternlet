//! Independent of the page registry. This controller never becomes an MCP
//! target, receives a page bootstrap, shares a profile with tabs or handles
//! browser navigation. Only the fixed top document can talk to the host.
use super::*;
use webview2_com::Microsoft::Web::WebView2::Win32::{
    COREWEBVIEW2_PERMISSION_STATE_DENY, COREWEBVIEW2_WEB_RESOURCE_CONTEXT_ALL, ICoreWebView2_3,
    ICoreWebView2_18, ICoreWebView2Controller4, ICoreWebView2Settings3,
};
use webview2_com::{
    LaunchingExternalUriSchemeEventHandler, PermissionRequestedEventHandler,
    TrySuspendCompletedHandler, WebResourceRequestedEventHandler,
};
use windows::Win32::UI::Shell::SHCreateMemStream;
use windows_core::w;

const SHELL: &str = "https://panel.ternlet.invalid/";
const HEADERS: &str = concat!(
    "Content-Type: text/html; charset=utf-8\r\nCache-Control: no-store\r\nX-Content-Type-Options: nosniff\r\n",
    "X-DNS-Prefetch-Control: off\r\nReferrer-Policy: no-referrer\r\n",
    "Permissions-Policy: camera=(), microphone=(), geolocation=(), display-capture=(), fullscreen=(), payment=(), usb=(), serial=(), clipboard-read=(), clipboard-write=()\r\n",
    "Content-Security-Policy: default-src 'none'; script-src 'unsafe-inline'; style-src 'unsafe-inline'; img-src data:; ",
    "frame-src 'self'; frame-ancestors 'none'; connect-src 'none'; worker-src 'none'; object-src 'none'; base-uri 'none'; form-action 'none'"
);

pub(super) struct Panel {
    controller: ICoreWebView2Controller,
    view: ICoreWebView2,
    visible: std::cell::Cell<bool>,
}

impl Drop for Panel {
    fn drop(&mut self) {
        unsafe {
            let _ = self.controller.Close();
        }
    }
}

impl Panel {
    pub(super) fn layout(&self, bounds: Option<PhysicalRect>) {
        unsafe {
            let visible = bounds.is_some_and(|b| {
                b.width > 0 && b.height > 0 && self.controller.SetBounds(to_rect(b)).is_ok()
            });
            if self.visible.replace(visible) != visible {
                let _ = self.controller.SetIsVisible(visible);
                // Changing tabs or opening trusted chrome temporarily removes
                // this surface. Keep local UI state without running its timers.
                // Access is checked in Rust even if suspension is unavailable.
                if let Ok(view) = self.view.cast::<ICoreWebView2_3>() {
                    if visible {
                        let _ = view.Resume();
                    } else {
                        let done = TrySuspendCompletedHandler::create(Box::new(|_, _| Ok(())));
                        let _ = view.TrySuspend(&done);
                    }
                }
            }
            if visible {
                self.parent_moved();
            }
        }
    }
    pub(super) fn parent_moved(&self) {
        unsafe {
            let _ = self.controller.NotifyParentWindowPositionChanged();
        }
    }

    pub(super) fn theme(&self, dark: bool) {
        apply_webview_color_scheme(&self.view, dark)
    }

    fn secure(
        &self,
        env: &ICoreWebView2Environment,
        tx: mpsc::UnboundedSender<HostEvent>,
        run: u64,
    ) -> windows_core::Result<()> {
        let view = &self.view;
        let mut token = 0;
        unsafe {
            self.controller.SetIsVisible(false)?;
            self.controller
                .cast::<ICoreWebView2Controller4>()?
                .SetAllowExternalDrop(false)?;
            let settings = view.Settings()?;
            settings.SetAreDevToolsEnabled(false)?;
            settings.SetAreHostObjectsAllowed(false)?;
            settings.SetAreDefaultContextMenusEnabled(false)?;
            settings.SetAreDefaultScriptDialogsEnabled(false)?;
            settings.SetIsWebMessageEnabled(true)?;
            settings.SetIsStatusBarEnabled(false)?;
            settings.SetIsZoomControlEnabled(false)?;
            settings
                .cast::<ICoreWebView2Settings3>()?
                .SetAreBrowserAcceleratorKeysEnabled(false)?;

            let env = env.clone();
            let shell = include_str!("shell.html").replace(
                "/*SDK*/",
                &serde_json::to_string(include_str!("sdk.js"))
                    .unwrap()
                    .replace('<', "\\u003c"),
            );
            let mut served = false;
            let handler = WebResourceRequestedEventHandler::create(Box::new(move |_, args| {
                if let Some(args) = args {
                    let mut raw = PWSTR::null();
                    args.Request()?.Uri(&mut raw)?;
                    let (status, reason, bytes) = if take_pwstr(raw) == SHELL && !served {
                        served = true;
                        (200, w!("OK"), shell.as_bytes())
                    } else {
                        (403, w!("Forbidden"), b"Blocked".as_slice())
                    };
                    let stream = SHCreateMemStream(Some(bytes));
                    let response = env.CreateWebResourceResponse(
                        stream.as_ref(),
                        status,
                        reason,
                        &HSTRING::from(HEADERS),
                    )?;
                    args.SetResponse(&response)?;
                }
                Ok(())
            }));
            view.AddWebResourceRequestedFilter(w!("*"), COREWEBVIEW2_WEB_RESOURCE_CONTEXT_ALL)?;
            view.add_WebResourceRequested(&handler, &mut token)?;
            for frame in [false, true] {
                let mut started = false;
                let handler = NavigationStartingEventHandler::create(Box::new(move |_, args| {
                    if let Some(args) = args {
                        let mut raw = PWSTR::null();
                        let url = if args.Uri(&mut raw).is_ok() {
                            take_pwstr(raw)
                        } else {
                            String::new()
                        };
                        if started || url != if frame { "about:srcdoc" } else { SHELL } {
                            args.SetCancel(true)?;
                        } else {
                            started = true;
                        }
                    }
                    Ok(())
                }));
                if frame {
                    view.add_FrameNavigationStarting(&handler, &mut token)?;
                } else {
                    view.add_NavigationStarting(&handler, &mut token)?;
                }
            }
            view.add_NewWindowRequested(
                &NewWindowRequestedEventHandler::create(Box::new(|_, args| {
                    if let Some(a) = args {
                        a.SetHandled(true)?;
                    }
                    Ok(())
                })),
                &mut token,
            )?;
            view.add_PermissionRequested(
                &PermissionRequestedEventHandler::create(Box::new(|_, args| {
                    if let Some(a) = args {
                        a.SetState(COREWEBVIEW2_PERMISSION_STATE_DENY)?;
                    }
                    Ok(())
                })),
                &mut token,
            )?;
            view.cast::<ICoreWebView2_18>()?
                .add_LaunchingExternalUriScheme(
                    &LaunchingExternalUriSchemeEventHandler::create(Box::new(|_, args| {
                        if let Some(a) = args {
                            a.SetCancel(true)?;
                        }
                        Ok(())
                    })),
                    &mut token,
                )?;
            view.cast::<ICoreWebView2_4>()?.add_DownloadStarting(
                &DownloadStartingEventHandler::create(Box::new(|_, args| {
                    if let Some(a) = args {
                        a.SetCancel(true)?;
                        a.SetHandled(true)?;
                    }
                    Ok(())
                })),
                &mut token,
            )?;
            let fail = tx.clone();
            view.add_ProcessFailed(
                &ProcessFailedEventHandler::create(Box::new(move |_, _| {
                    let _ = fail.send(HostEvent::ExtensionFailure {
                        run,
                        message:
                            "This panel stopped responding. Reload it or ask an agent to repair it."
                                .into(),
                    });
                    Ok(())
                })),
                &mut token,
            )?;
            let mut last = std::time::Instant::now();
            let mut count = 0;
            let mut bytes = 0;
            view.add_WebMessageReceived(
                &WebMessageReceivedEventHandler::create(Box::new(move |sender, args| {
                    if last.elapsed().as_secs() >= 1 {
                        last = std::time::Instant::now();
                        count = 0;
                        bytes = 0;
                    }
                    if count >= 96 || bytes > 1024 * 1024 {
                        return Ok(());
                    }
                    let (Some(sender), Some(args)) = (sender, args) else {
                        return Ok(());
                    };
                    let mut raw = PWSTR::null();
                    args.Source(&mut raw)?;
                    if take_pwstr(raw) != SHELL || !at_shell(&sender) {
                        return Ok(());
                    }
                    args.WebMessageAsJson(&mut raw)?;
                    let message = take_pwstr(raw);
                    count += 1;
                    bytes += message.len();
                    if message.len() <= 128 * 1024 {
                        let _ = tx.send(HostEvent::ExtensionMessage { run, message });
                    }
                    Ok(())
                })),
                &mut token,
            )?;
            view.Navigate(&HSTRING::from(SHELL))?;
        }
        Ok(())
    }
}

fn at_shell(view: &ICoreWebView2) -> bool {
    let mut raw = PWSTR::null();
    unsafe { view.Source(&mut raw).is_ok() && take_pwstr(raw) == SHELL }
}

impl WebViewHost {
    pub fn extension_menu(&self, items: Vec<(String, String, Option<String>)>) {
        self.inner.borrow_mut().extension_menu = items;
    }
    pub fn close_extension(&self) {
        if self.inner.borrow().extension_run.is_none() {
            return;
        }
        self.release_plane_focus(true);
        let old = {
            let mut state = self.inner.borrow_mut();
            state.extension_run = None;
            state.companion_bounds = None;
            let old = state.extension.take();
            state.arrange_planes();
            state.layout_tab(TabId(0));
            old
        };
        drop(old);
    }

    pub fn create_extension(&self, run: u64) -> Result<()> {
        self.close_extension();
        self.set_companion_bounds(None);
        let (env, hwnd, tx) = {
            let state = self.inner.borrow();
            (
                state
                    .environment
                    .clone()
                    .context("Browser still starting")?,
                state.companion_plane.hwnd,
                state.event_tx.clone(),
            )
        };
        let weak = Rc::downgrade(&self.inner);
        let env2 = env.clone();
        let handler = CreateCoreWebView2ControllerCompletedHandler::create(Box::new(
            move |result, controller| {
                let Some(inner) = weak
                    .upgrade()
                    .filter(|i| i.borrow().extension_run == Some(run))
                else {
                    if let Some(c) = controller {
                        unsafe {
                            let _ = c.Close();
                        }
                    }
                    return Ok(());
                };
                let init = || -> Result<()> {
                    result?;
                    let controller = controller.context("Missing controller")?;
                    let view = unsafe { controller.CoreWebView2()? };
                    let panel = Panel {
                        controller,
                        view,
                        visible: std::cell::Cell::new(false),
                    };
                    panel.secure(&env2, tx.clone(), run)?;
                    attach_controller_events(inner.clone(), TabId(0), &panel.controller);
                    let mut state = inner.borrow_mut();
                    panel.theme(state.dark_mode);
                    state.extension = Some(panel);
                    state.arrange_planes();
                    state.layout_tab(TabId(0));
                    Ok(())
                };
                if let Err(e) = init() {
                    let _ = tx.send(HostEvent::ExtensionFailure {
                        run,
                        message: format!("Could not start the isolated panel. {e}"),
                    });
                }
                Ok(())
            },
        ));
        let env = env.cast::<ICoreWebView2Environment10>()?;
        unsafe {
            let opts = env.CreateCoreWebView2ControllerOptions()?;
            opts.SetProfileName(w!("TernletPanels"))?;
            opts.SetIsInPrivateModeEnabled(true)?;
            self.inner.borrow_mut().extension_run = Some(run);
            env.CreateCoreWebView2ControllerWithOptions(hwnd, &opts, &handler)?;
        }
        Ok(())
    }

    pub fn post_extension(&self, run: u64, value: &serde_json::Value) -> bool {
        let state = self.inner.borrow();
        let Some(panel) = state
            .extension
            .as_ref()
            .filter(|_| state.extension_run == Some(run))
        else {
            return false;
        };
        at_shell(&panel.view)
            && unsafe {
                panel
                    .view
                    .PostWebMessageAsJson(&HSTRING::from(value.to_string()))
                    .is_ok()
            }
    }
}
