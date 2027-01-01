//! How the WASM modules take memory. The allocator of Rust asks the browser for 64 KB at a time, and
//! each time takes as long as thousands of allocations. This one asks for more the more there is.
#![cfg(target_arch = "wasm32")]

use core::arch::wasm32::memory_size;
use std::alloc::{GlobalAlloc, Layout, System};
use std::sync::atomic::{AtomicUsize, Ordering::Relaxed};

const PAGE: usize = 1 << 16;

/// Use it as the `global_allocator`.
pub struct Memory {
    /// In pages, when it was last looked at
    size: AtomicUsize,
}

impl Memory {
    #[allow(clippy::new_without_default)]
    pub const fn new() -> Self {
        Memory {
            size: AtomicUsize::new(0),
        }
    }

    /// Has to follow each allocation.
    fn grow(&self, taken: usize) {
        let size = memory_size(0);
        if size <= self.size.load(Relaxed) {
            return;
        }
        // Something large got all that it needs at once.
        let more = size * PAGE / 8;
        if taken < more
            && let Ok(more) = Layout::from_size_align(more, 8)
        {
            // SAFETY: the layout is not empty, and it is the same for both calls.
            unsafe {
                let room = System.alloc(more);
                if !room.is_null() {
                    System.dealloc(room, more);
                }
            }
        }
        self.size.store(memory_size(0), Relaxed);
    }
}

// SAFETY: all the memory is that of `System`, and the calls go on to it as they are.
unsafe impl GlobalAlloc for Memory {
    unsafe fn alloc(&self, layout: Layout) -> *mut u8 {
        let out = unsafe { System.alloc(layout) };
        self.grow(layout.size());
        out
    }
    unsafe fn alloc_zeroed(&self, layout: Layout) -> *mut u8 {
        let out = unsafe { System.alloc_zeroed(layout) };
        self.grow(layout.size());
        out
    }
    unsafe fn dealloc(&self, at: *mut u8, layout: Layout) {
        unsafe { System.dealloc(at, layout) }
    }
    unsafe fn realloc(&self, at: *mut u8, layout: Layout, size: usize) -> *mut u8 {
        let out = unsafe { System.realloc(at, layout, size) };
        self.grow(size);
        out
    }
}
