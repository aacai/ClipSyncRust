//! AppKit material behind the GPUI status card.

use std::{
    ffi::{CString, c_char, c_void},
    ptr::NonNull,
};

use gpui::{Bounds, Pixels, Window};
use raw_window_handle::{HasWindowHandle, RawWindowHandle};

use crate::protocol::CardAppearance;

unsafe extern "C" {
    fn cs_card_glass_install(view: *mut c_void) -> *mut c_void;
    fn cs_card_glass_background(
        view: *mut c_void,
        path: *const c_char,
        color: u32,
        dim: f64,
        dark: i32,
    );
    fn cs_card_glass_frame(view: *mut c_void, x: f64, y: f64, width: f64, height: f64);
}

#[derive(Clone, Copy)]
pub struct Glass(NonNull<c_void>);

impl Glass {
    pub fn install(window: &Window) -> Option<Self> {
        let RawWindowHandle::AppKit(handle) = HasWindowHandle::window_handle(window).ok()?.as_raw()
        else {
            return None;
        };
        NonNull::new(unsafe { cs_card_glass_install(handle.ns_view.as_ptr()) }).map(Self)
    }

    pub fn background(self, appearance: Option<&CardAppearance>) {
        let path = appearance
            .and_then(|p| p.background_path.as_deref())
            .and_then(|path| CString::new(path).ok());
        unsafe {
            cs_card_glass_background(
                self.0.as_ptr(),
                path.as_ref().map_or(std::ptr::null(), |path| path.as_ptr()),
                appearance.map_or(0x15171dff, |p| p.canvas),
                appearance
                    .map_or(0.0, |p| p.background_dim)
                    .clamp(0.0, 1.0)
                    .into(),
                i32::from(appearance.is_none_or(|p| p.dark)),
            );
        }
    }

    pub fn frame(self, bounds: Bounds<Pixels>) {
        unsafe {
            cs_card_glass_frame(
                self.0.as_ptr(),
                f64::from(bounds.origin.x),
                f64::from(bounds.origin.y),
                f64::from(bounds.size.width),
                f64::from(bounds.size.height),
            );
        }
    }
}
