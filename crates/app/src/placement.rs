use crate::storage;
use gpui_kit::*;
use raw_window_handle::{HasWindowHandle, RawWindowHandle};
use serde::{Deserialize, Serialize};
use uuid::Uuid;

#[derive(Clone, Copy, Serialize, Deserialize)]
pub struct Placement {
    display: Uuid,
    // Logical client bounds relative to the monitor's work area.
    bounds: Bounds<Pixels>,
    maximized: bool,
}

impl Placement {
    pub fn capture(window: &Window, cx: &App) -> Option<Self> {
        // WM_MOVE can arrive before GPUI reports the window as hidden.
        // A minimized window would otherwise overwrite the maximized flag.
        #[cfg(windows)]
        if let RawWindowHandle::Win32(raw) = HasWindowHandle::window_handle(window).ok()?.as_raw() {
            use windows::Win32::{Foundation::HWND, UI::WindowsAndMessaging::IsIconic};
            if unsafe { IsIconic(HWND(raw.hwnd.get() as _)) }.as_bool() {
                return None;
            }
        }
        let state = window.window_bounds();
        if matches!(state, WindowBounds::Fullscreen(_)) {
            return None;
        }
        let display = window.display(cx)?;
        let mut bounds = state.get_bounds();
        if bounds.size.width <= px(0.) || bounds.size.height <= px(0.) {
            return None;
        }
        // On Windows rcNormalPosition is in workspace coordinates.
        bounds.origin -= display.bounds().origin;
        Some(Self {
            display: display.uuid().ok()?,
            bounds,
            maximized: matches!(state, WindowBounds::Maximized(_)),
        })
    }

    pub fn save(self, profile: &str) {
        let path = storage::profile_dir(profile).join("window.json");
        if let Err(error) = storage::save_json(&path, &self) {
            tracing::warn!("Could not save window placement: {error}");
        }
    }

    pub fn restore(profile: &str, options: &mut WindowOptions, cx: &App) -> Option<()> {
        let bytes = std::fs::read(storage::profile_dir(profile).join("window.json")).ok()?;
        let last: Self = serde_json::from_slice(&bytes).ok()?;
        let display = cx
            .displays()
            .into_iter()
            .find(|d| d.uuid().ok() == Some(last.display))
            .or_else(|| cx.primary_display())?;
        let bounds = last.fit(
            display.visible_bounds(),
            options.window_min_size.unwrap_or_default(),
        )?;
        options.display_id = Some(display.id());
        options.window_bounds = Some(bounds);
        Some(())
    }

    fn fit(self, work: Bounds<Pixels>, min: Size<Pixels>) -> Option<WindowBounds> {
        let mut b = self.bounds;
        if b.size.width <= px(0.)
            || b.size.height <= px(0.)
            || work.size.width <= px(0.)
            || work.size.height <= px(0.)
        {
            return None;
        }
        b.size.width = b.size.width.max(min.width).min(work.size.width);
        b.size.height = b.size.height.max(min.height).min(work.size.height);
        b.origin.x = work.origin.x + b.origin.x.clamp(px(0.), work.size.width - b.size.width);
        b.origin.y = work.origin.y + b.origin.y.clamp(px(0.), work.size.height - b.size.height);
        Some(if self.maximized {
            WindowBounds::Maximized(b)
        } else {
            WindowBounds::Windowed(b)
        })
    }
}

#[::core::prelude::v1::test]
fn restores_relative_position_and_keeps_restore_bounds_on_screen() {
    let last = Placement {
        display: Uuid::nil(),
        bounds: Bounds::new(point(px(140.), px(55.)), size(px(930.), px(650.))),
        maximized: true,
    };
    let last: Placement = serde_json::from_slice(&serde_json::to_vec(&last).unwrap()).unwrap();
    let min = size(px(800.), px(500.));
    let work = Bounds::new(point(px(-1400.), px(10.)), size(px(1400.), px(900.)));
    assert_eq!(
        last.fit(work, min),
        Some(WindowBounds::Maximized(Bounds::new(
            point(px(-1260.), px(65.)),
            last.bounds.size
        )))
    );
    let smaller = Bounds::new(point(px(0.), px(0.)), min);
    assert_eq!(
        last.fit(smaller, min),
        Some(WindowBounds::Maximized(smaller))
    );
    assert!(
        Placement {
            bounds: Bounds::default(),
            ..last
        }
        .fit(work, min)
        .is_none()
    );
}
