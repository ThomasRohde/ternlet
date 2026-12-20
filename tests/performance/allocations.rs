//! Optional second pass only. Count requested Rust heap bytes per thread.
//! No stack or buffer contents, no locks, no heap work or panics inside hooks.
use std::alloc::{GlobalAlloc, Layout, System};
use std::cell::Cell;

thread_local! {
    static BYTES: Cell<usize> = const { Cell::new(0) };
}

pub fn requested() -> usize {
    BYTES.try_with(Cell::get).unwrap_or_default()
}

fn record(size: usize) {
    let _ = BYTES.try_with(|v| v.set(v.get().wrapping_add(size)));
}

struct Counted;
#[global_allocator]
static HEAP: Counted = Counted;

// SAFETY: every pointer, size and layout goes unchanged to System. The
// non-dropping constant thread-local counter never touches the allocation.
unsafe impl GlobalAlloc for Counted {
    unsafe fn alloc(&self, layout: Layout) -> *mut u8 {
        record(layout.size());
        unsafe { System.alloc(layout) }
    }
    unsafe fn alloc_zeroed(&self, layout: Layout) -> *mut u8 {
        record(layout.size());
        unsafe { System.alloc_zeroed(layout) }
    }
    unsafe fn realloc(&self, ptr: *mut u8, layout: Layout, size: usize) -> *mut u8 {
        record(size);
        unsafe { System.realloc(ptr, layout, size) }
    }
    unsafe fn dealloc(&self, ptr: *mut u8, layout: Layout) {
        unsafe { System.dealloc(ptr, layout) }
    }
}
