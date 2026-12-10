//! Hosts the main window's AppKit Liquid Glass surface.

use std::ffi::c_void;
use std::ptr::NonNull;

use raw_window_handle::{HasWindowHandle, RawWindowHandle};

unsafe extern "C" {
    fn cs_liquid_glass_available() -> i32;
    fn cs_liquid_glass_install(view: *mut c_void) -> *mut c_void;
    fn cs_liquid_glass_update(glass: *mut c_void, dark: i32);
    fn cs_liquid_glass_toolbar(glass: *mut c_void, x: f64, y: f64, width: f64, height: f64);
}

pub fn available() -> bool {
    unsafe { cs_liquid_glass_available() != 0 }
}

pub struct LiquidGlass {
    view: NonNull<c_void>,
    dark: Option<bool>,
}

impl LiquidGlass {
    pub fn install(ctx: &eframe::CreationContext<'_>) -> Option<Self> {
        let RawWindowHandle::AppKit(handle) = ctx.window_handle().ok()?.as_raw() else {
            return None;
        };
        let view = NonNull::new(unsafe { cs_liquid_glass_install(handle.ns_view.as_ptr()) })?;
        Some(Self {
            view,
            dark: None,
        })
    }

    pub fn update(&mut self, dark: bool) {
        if self.dark != Some(dark) {
            unsafe { cs_liquid_glass_update(self.view.as_ptr(), i32::from(dark)) };
            self.dark = Some(dark);
        }
    }

    pub fn toolbar(&self, rect: Option<egui::Rect>, window: egui::Rect) {
        let (x, y, width, height) = match rect {
            Some(rect) if window.is_positive() && rect.is_positive() => (
                (rect.left() - window.left()) / window.width(),
                (rect.top() - window.top()) / window.height(),
                rect.width() / window.width(),
                rect.height() / window.height(),
            ),
            _ => (0.0, 0.0, 0.0, 0.0),
        };
        unsafe {
            cs_liquid_glass_toolbar(
                self.view.as_ptr(),
                f64::from(x),
                f64::from(y),
                f64::from(width),
                f64::from(height),
            );
        }
    }
}
