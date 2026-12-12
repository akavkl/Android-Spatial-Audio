//! `rt-audit`: counts allocator calls made while a mixer-thread entry point
//! runs (`Scope`), shown in the status. The allocator is the system's; only
//! the count is added. Rust allocations only: AudioFlinger's own C++ code is
//! audited on the phone (`docs/design.md`, the uprobe audit).

use std::alloc::{GlobalAlloc, Layout, System};
use std::cell::Cell;
use std::sync::atomic::{AtomicUsize, Ordering};

thread_local! {
    // Const-initialized, no destructor: safe to read inside the allocator.
    static IN_RT: Cell<bool> = const { Cell::new(false) };
}

static RT_CALLS: AtomicUsize = AtomicUsize::new(0);

pub struct Counting;

#[inline]
fn note() {
    if IN_RT.with(|c| c.get()) {
        RT_CALLS.fetch_add(1, Ordering::Relaxed);
    }
}

unsafe impl GlobalAlloc for Counting {
    unsafe fn alloc(&self, l: Layout) -> *mut u8 {
        note();
        unsafe { System.alloc(l) }
    }
    unsafe fn alloc_zeroed(&self, l: Layout) -> *mut u8 {
        note();
        unsafe { System.alloc_zeroed(l) }
    }
    unsafe fn dealloc(&self, p: *mut u8, l: Layout) {
        note();
        unsafe { System.dealloc(p, l) }
    }
    unsafe fn realloc(&self, p: *mut u8, l: Layout, n: usize) -> *mut u8 {
        note();
        unsafe { System.realloc(p, l, n) }
    }
}

#[global_allocator]
static ALLOC: Counting = Counting;

/// Marks the current thread as inside a mixer-thread entry point.
pub struct Scope(bool);

impl Scope {
    pub fn new() -> Scope {
        Scope(IN_RT.with(|c| c.replace(true)))
    }
}

impl Default for Scope {
    fn default() -> Scope {
        Scope::new()
    }
}

impl Drop for Scope {
    fn drop(&mut self) {
        let was = self.0;
        IN_RT.with(|c| c.set(was));
    }
}

/// Allocator calls counted inside mixer-thread entry points so far.
pub fn count() -> usize {
    RT_CALLS.load(Ordering::Relaxed)
}
