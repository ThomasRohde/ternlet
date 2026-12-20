//! Test-only probe, compiled into a private source snapshot by prepare.py.
//! No input bytes, URLs, arguments, prompts, or free-form strings enter this file.
use gpui_kit::profiler::journal::{
    ForegroundEvent as Event, ForegroundJournalEntry as Entry, IntervalBoundary as Boundary,
};
use raw_window_handle::{HasWindowHandle, RawWindowHandle};
use std::{
    fs::File,
    io::{BufWriter, Write},
    sync::{
        OnceLock,
        atomic::{AtomicU64, Ordering},
        mpsc::{SyncSender, sync_channel},
    },
    time::{Duration, Instant},
};
use windows::Win32::{
    Foundation::{HWND, LPARAM, LRESULT, WPARAM},
    System::Performance::{QueryPerformanceCounter, QueryPerformanceFrequency},
    UI::{
        Shell::{DefSubclassProc, RemoveWindowSubclass, SetWindowSubclass},
        WindowsAndMessaging::{
            WM_CHAR, WM_KEYDOWN, WM_LBUTTONDOWN, WM_MOUSEWHEEL, WM_NCDESTROY, WM_PASTE,
        },
    },
};

static OUT: OnceLock<SyncSender<Sample>> = OnceLock::new();
static LOST: AtomicU64 = AtomicU64::new(0);

struct Sample(&'static str, Instant, Instant, usize);
fn emit(s: Sample) {
    if let Some(tx) = OUT.get()
        && tx.try_send(s).is_err()
    {
        LOST.fetch_add(1, Ordering::Relaxed);
    }
}
pub fn mark(label: &'static str) {
    let now = Instant::now();
    emit(Sample(label, now, now, 0));
}

#[cfg(feature = "count-allocations")]
use crate::allocations::requested;
#[cfg(not(feature = "count-allocations"))]
fn requested() -> usize {
    0
}

pub struct Span(&'static str, Instant, usize);
pub fn span(label: &'static str) -> Span {
    Span(label, Instant::now(), requested())
}
impl Drop for Span {
    fn drop(&mut self) {
        emit(Sample(
            self.0,
            self.1,
            Instant::now(),
            requested().wrapping_sub(self.2),
        ));
    }
}

// WM_CHAR directly calls the text input handler on Windows, so GPUI's
// PlatformInput alone cannot identify a composer edit. Keep the forwarding
// procedure transparent. Never examine or retain the message payload.
unsafe extern "system" fn observe(
    hwnd: HWND,
    message: u32,
    w: WPARAM,
    l: LPARAM,
    id: usize,
    _: usize,
) -> LRESULT {
    let _work = match message {
        WM_CHAR => Some(span("char")),
        WM_KEYDOWN => Some(span("key")),
        WM_LBUTTONDOWN => Some(span("press")),
        WM_MOUSEWHEEL => Some(span("wheel")),
        WM_PASTE => Some(span("paste")),
        WM_NCDESTROY => {
            // SAFETY: this is the same window and callback registered below.
            unsafe {
                let _ = RemoveWindowSubclass(hwnd, Some(observe), id);
            }
            None
        }
        _ => None,
    };
    // SAFETY: pass the exact callback arguments along the subclass chain.
    unsafe { DefSubclassProc(hwnd, message, w, l) }
}

pub fn start(window: &gpui_kit::Window, cx: &gpui_kit::App) {
    if std::env::var("TERNLET_PERF").as_deref() != Ok("1") || OUT.get().is_some() {
        return;
    }
    let dir = std::env::current_dir().unwrap();
    assert_eq!(
        dir,
        std::path::PathBuf::from(std::env::var_os("LOCALAPPDATA").unwrap())
    );
    assert_eq!(
        std::env::current_exe().unwrap().parent(),
        Some(dir.as_path())
    );
    let file = File::create_new(dir.join("perf.csv")).unwrap();
    let (tx, rx) = sync_channel::<Sample>(65536);
    assert!(OUT.set(tx).is_ok());
    let mut frequency = 0;
    let mut ticks = 0;
    // SAFETY: Windows writes one i64 to each supplied writable pointer.
    unsafe { QueryPerformanceFrequency(&mut frequency).unwrap() }
    // Align Rust Instant with Python perf_counter_ns (Windows QPC).
    let before = Instant::now();
    unsafe { QueryPerformanceCounter(&mut ticks).unwrap() }
    let origin = before + before.elapsed() / 2;
    let epoch = (ticks as u128 * 1_000_000_000 / frequency as u128) as u64;
    let ts = move |t: Instant| epoch + t.saturating_duration_since(origin).as_nanos() as u64;
    gpui_kit::profiler::set_trace_enabled(true);
    let mut log = cx.foreground_journal().collector();
    let RawWindowHandle::Win32(handle) = HasWindowHandle::window_handle(window).unwrap().as_raw()
    else {
        return;
    };
    // SAFETY: installed only on this private app's own GPUI thread and HWND.
    unsafe {
        SetWindowSubclass(HWND(handle.hwnd.get() as _), Some(observe), 0x746e, 0)
            .ok()
            .unwrap();
    }
    std::thread::spawn(move || {
        let mut out = BufWriter::with_capacity(256 * 1024, file);
        loop {
            std::thread::sleep(Duration::from_millis(50));
            let batch = log.collect_unseen();
            let lost = batch.lost + LOST.swap(0, Ordering::Relaxed);
            if lost != 0 {
                writeln!(out, "lost,0,0,{lost}").unwrap();
            }
            for entry in batch.entries {
                match entry {
                    Entry::Boundary(Boundary::Presented(p)) => {
                        let f = p.frame;
                        let d = f.phases;
                        writeln!(
                            out,
                            "frame,{},{},{},{},{},{},{},{},{},{},{}",
                            ts(f.draw_start),
                            ts(p.presentation.present_end),
                            ts(f.draw_end),
                            ts(p.presentation.present_start),
                            f.dirty_at.map_or(0, ts),
                            d.request_layout.as_nanos(),
                            d.prepaint.as_nanos(),
                            d.paint.as_nanos(),
                            f.invalidations,
                            f.refresh_interval.map_or(0, |v| v.as_nanos()),
                            f.signal_at.map_or(0, ts)
                        )
                        .unwrap();
                    }
                    Entry::Boundary(Boundary::FrameSkipped(s)) => {
                        writeln!(out, "skip,{0},{0},{1:?}", ts(s.at), s.reason).unwrap();
                    }
                    Entry::Event(Event::View(v)) => {
                        // Only the static Rust type label. Generic type names may contain commas.
                        let name = v
                            .name
                            .split('<')
                            .next()
                            .unwrap_or("")
                            .rsplit("::")
                            .next()
                            .unwrap_or("");
                        writeln!(
                            out,
                            "view,{},{},{},{},{}",
                            ts(v.start),
                            ts(v.end),
                            v.self_duration.as_nanos(),
                            v.phase.as_str(),
                            name
                        )
                        .unwrap();
                    }
                    Entry::Event(e @ (Event::TaskPoll(_) | Event::Action(_) | Event::Input(_))) => {
                        let tag = match e {
                            Event::Action(_) => "action",
                            Event::Input(_) => "input",
                            _ => "task",
                        };
                        writeln!(out, "{tag},{},{}", ts(e.start_time()), ts(e.end_time())).unwrap();
                    }
                    _ => {}
                }
            }
            for Sample(tag, start, end, value) in rx.try_iter() {
                writeln!(out, "{tag},{},{},{value}", ts(start), ts(end)).unwrap();
            }
            out.flush().unwrap();
        }
    });
}
