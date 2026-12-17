//! Test infrastructure for Bodot: a tracking global allocator that enforces
//! the 3 GB mobile memory profile, plus shared stress-test helpers.

use std::alloc::{GlobalAlloc, Layout, System};
use std::sync::atomic::{AtomicBool, AtomicUsize, Ordering};

pub const MIB: usize = 1024 * 1024;

/// How the allocator reacts when a request would exceed the cap.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum CapMode {
    /// Count the violation but satisfy the request. Tests assert
    /// `violations() == 0`, so a silent overrun cannot pass.
    Detect,
    /// Refuse the allocation (returns null). Rust then aborts the process, so
    /// this is the mode used for on-device profile runs where any overrun must
    /// fail the run loudly.
    Abort,
}

/// A `GlobalAlloc` wrapper that tracks live bytes and peaks and can enforce a
/// hard cap.
pub struct TrackingAllocator {
    live: AtomicUsize,
    peak: AtomicUsize,
    cap: AtomicUsize,
    violations: AtomicUsize,
    allocations: AtomicUsize,
    deallocations: AtomicUsize,
    abort_on_violation: AtomicBool,
}

impl TrackingAllocator {
    pub const fn new() -> Self {
        Self {
            live: AtomicUsize::new(0),
            peak: AtomicUsize::new(0),
            cap: AtomicUsize::new(0),
            violations: AtomicUsize::new(0),
            allocations: AtomicUsize::new(0),
            deallocations: AtomicUsize::new(0),
            abort_on_violation: AtomicBool::new(false),
        }
    }

    /// Sets the hard cap in bytes; `0` disables enforcement.
    pub fn set_cap(&self, bytes: usize) {
        self.cap.store(bytes, Ordering::SeqCst);
    }

    pub fn cap(&self) -> usize {
        self.cap.load(Ordering::SeqCst)
    }

    pub fn set_mode(&self, mode: CapMode) {
        self.abort_on_violation
            .store(mode == CapMode::Abort, Ordering::SeqCst);
    }

    pub fn mode(&self) -> CapMode {
        if self.abort_on_violation.load(Ordering::SeqCst) {
            CapMode::Abort
        } else {
            CapMode::Detect
        }
    }

    pub fn live_bytes(&self) -> usize {
        self.live.load(Ordering::SeqCst)
    }

    pub fn peak_bytes(&self) -> usize {
        self.peak.load(Ordering::SeqCst)
    }

    pub fn violations(&self) -> usize {
        self.violations.load(Ordering::SeqCst)
    }

    pub fn allocations(&self) -> usize {
        self.allocations.load(Ordering::SeqCst)
    }

    pub fn deallocations(&self) -> usize {
        self.deallocations.load(Ordering::SeqCst)
    }

    pub fn reset_peak(&self) {
        self.peak.store(self.live.load(Ordering::SeqCst), Ordering::SeqCst);
    }

    fn record_alloc(&self, size: usize) -> bool {
        let live = self.live.fetch_add(size, Ordering::SeqCst) + size;
        self.allocations.fetch_add(1, Ordering::SeqCst);
        let cap = self.cap.load(Ordering::SeqCst);
        if cap != 0 && live > cap {
            self.violations.fetch_add(1, Ordering::SeqCst);
            if self.abort_on_violation.load(Ordering::SeqCst) {
                self.live.fetch_sub(size, Ordering::SeqCst);
                return false;
            }
        }
        self.peak.fetch_max(live, Ordering::SeqCst);
        true
    }

    fn record_dealloc(&self, size: usize) {
        self.live.fetch_sub(size, Ordering::SeqCst);
        self.deallocations.fetch_add(1, Ordering::SeqCst);
    }
}

impl Default for TrackingAllocator {
    fn default() -> Self {
        Self::new()
    }
}

unsafe impl GlobalAlloc for TrackingAllocator {
    unsafe fn alloc(&self, layout: Layout) -> *mut u8 {
        if !self.record_alloc(layout.size()) {
            return std::ptr::null_mut();
        }
        let ptr = System.alloc(layout);
        if ptr.is_null() {
            self.live.fetch_sub(layout.size(), Ordering::SeqCst);
        }
        ptr
    }

    unsafe fn dealloc(&self, ptr: *mut u8, layout: Layout) {
        System.dealloc(ptr, layout);
        self.record_dealloc(layout.size());
    }

    unsafe fn alloc_zeroed(&self, layout: Layout) -> *mut u8 {
        if !self.record_alloc(layout.size()) {
            return std::ptr::null_mut();
        }
        let ptr = System.alloc_zeroed(layout);
        if ptr.is_null() {
            self.live.fetch_sub(layout.size(), Ordering::SeqCst);
        }
        ptr
    }

    unsafe fn realloc(&self, ptr: *mut u8, layout: Layout, new_size: usize) -> *mut u8 {
        if new_size > layout.size() {
            let delta = new_size - layout.size();
            if !self.record_alloc(delta) {
                return std::ptr::null_mut();
            }
            let out = System.realloc(ptr, layout, new_size);
            if out.is_null() {
                self.live.fetch_sub(delta, Ordering::SeqCst);
            }
            out
        } else {
            let out = System.realloc(ptr, layout, new_size);
            if !out.is_null() {
                self.record_dealloc(layout.size() - new_size);
            }
            out
        }
    }
}

/// The 3 GB device profile expressed for the allocator: 3 GiB total, with the
/// OS/driver headroom left outside the engine cap.
pub const DEVICE_3GB_TOTAL: usize = 3 * 1024 * MIB;
pub const DEVICE_3GB_HEADROOM: usize = 512 * MIB;
pub const DEVICE_3GB_ENGINE_CAP: usize = DEVICE_3GB_TOTAL - DEVICE_3GB_HEADROOM;

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn accounting_tracks_live_and_peak() {
        let alloc = TrackingAllocator::new();
        let layout = Layout::from_size_align(1024, 8).unwrap();
        unsafe {
            let p = alloc.alloc(layout);
            assert!(!p.is_null());
            assert!(alloc.live_bytes() >= 1024);
            let peak = alloc.peak_bytes();
            assert!(peak >= 1024);
            alloc.dealloc(p, layout);
            assert!(alloc.live_bytes() < peak);
            assert_eq!(alloc.violations(), 0);
        }
    }

    #[test]
    fn detect_mode_counts_violations() {
        let alloc = TrackingAllocator::new();
        alloc.set_cap(1024);
        let layout = Layout::from_size_align(4096, 8).unwrap();
        unsafe {
            let p = alloc.alloc(layout);
            assert!(!p.is_null(), "detect mode must still return memory");
            assert_eq!(alloc.violations(), 1);
            alloc.dealloc(p, layout);
        }
    }

    #[test]
    fn abort_mode_refuses_the_allocation() {
        let alloc = TrackingAllocator::new();
        alloc.set_cap(1024);
        alloc.set_mode(CapMode::Abort);
        let layout = Layout::from_size_align(4096, 8).unwrap();
        unsafe {
            assert!(alloc.alloc(layout).is_null());
            assert_eq!(alloc.violations(), 1);
            // The refused allocation must not leak into the live counter.
            assert_eq!(alloc.live_bytes(), 0);
        }
    }
}
