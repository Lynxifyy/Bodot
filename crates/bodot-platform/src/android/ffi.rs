//! Android NDK boundary used by the display and Vulkan layers.
//!
//! Only `ANativeWindow` is wrapped here: it is the object a Vulkan
//! `VkAndroidSurfaceCreateInfoKHR` needs, and it is also where surface width,
//! height and format come from. Java/activity calls enter through the JNI
//! bridge and are translated into [`super::lifecycle`] events before they reach
//! this module.

use std::fmt;
use std::ptr::NonNull;

use bodot_core::math::Vector2i;

pub const ANDROID_SURFACE_EXTENSION: &str = "VK_KHR_android_surface";
pub const WINDOW_FORMAT_RGBA_8888: i32 = 1;
pub const WINDOW_FORMAT_RGBA_F16: i32 = 0x16;

#[repr(C)]
pub struct ANativeWindow {
    _private: [u8; 0],
}

#[link(name = "android")]
extern "C" {
    fn ANativeWindow_acquire(window: *mut ANativeWindow);
    fn ANativeWindow_release(window: *mut ANativeWindow);
    fn ANativeWindow_getWidth(window: *mut ANativeWindow) -> i32;
    fn ANativeWindow_getHeight(window: *mut ANativeWindow) -> i32;
    fn ANativeWindow_getFormat(window: *mut ANativeWindow) -> i32;
    fn ANativeWindow_setBuffersGeometry(
        window: *mut ANativeWindow,
        width: i32,
        height: i32,
        format: i32,
    ) -> i32;
}

/// Owned `ANativeWindow`. The NDK reference is acquired on construction and
/// released exactly once when the value is dropped.
pub struct NativeWindow {
    pointer: NonNull<ANativeWindow>,
}

// ANativeWindow is reference-counted and can be used from the render thread.
unsafe impl Send for NativeWindow {}

impl fmt::Debug for NativeWindow {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("NativeWindow")
            .field("size", &self.size())
            .field("format", &self.format())
            .finish()
    }
}

impl NativeWindow {
    /// # Safety
    /// `pointer` must be a live `ANativeWindow*` for the duration of the call.
    /// This takes its own NDK reference, so the caller may release its
    /// reference immediately afterwards.
    pub unsafe fn from_raw(pointer: *mut ANativeWindow) -> Option<Self> {
        let pointer = NonNull::new(pointer)?;
        unsafe { ANativeWindow_acquire(pointer.as_ptr()) };
        Some(Self { pointer })
    }

    pub fn as_ptr(&self) -> *mut ANativeWindow {
        self.pointer.as_ptr()
    }

    pub fn size(&self) -> Option<Vector2i> {
        // SAFETY: the pointer is owned and acquired for this value's lifetime.
        let width = unsafe { ANativeWindow_getWidth(self.pointer.as_ptr()) };
        // SAFETY: same window reference as above.
        let height = unsafe { ANativeWindow_getHeight(self.pointer.as_ptr()) };
        (width > 0 && height > 0).then(|| Vector2i::new(width, height))
    }

    pub fn format(&self) -> i32 {
        // SAFETY: the pointer is owned and acquired for this value's lifetime.
        unsafe { ANativeWindow_getFormat(self.pointer.as_ptr()) }
    }

    /// Resizes the native buffer queue. Returns the raw `ANativeWindow` error
    /// code so the caller can log the exact NDK failure.
    pub fn set_buffers_geometry(&self, width: i32, height: i32, format: i32) -> Result<(), i32> {
        // SAFETY: the pointer is owned and acquired for this value's lifetime.
        let result = unsafe {
            ANativeWindow_setBuffersGeometry(self.pointer.as_ptr(), width, height, format)
        };
        if result == 0 {
            Ok(())
        } else {
            Err(result)
        }
    }

    pub fn try_clone(&self) -> Self {
        // SAFETY: the pointer is owned and live; acquire adds a reference.
        unsafe { ANativeWindow_acquire(self.pointer.as_ptr()) };
        Self {
            pointer: self.pointer,
        }
    }
}

impl Drop for NativeWindow {
    fn drop(&mut self) {
        // SAFETY: every NativeWindow holds exactly one acquired reference.
        unsafe { ANativeWindow_release(self.pointer.as_ptr()) };
    }
}
