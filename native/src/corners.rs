//! Rounded corners for the window.

use slint::winit_030::winit::raw_window_handle::{HasWindowHandle, RawWindowHandle};
use slint::winit_030::winit::window::Window;
use windows_sys::Win32::Foundation::HWND;
use windows_sys::Win32::Graphics::Dwm::{
    DwmSetWindowAttribute, DWMWA_BORDER_COLOR, DWMWA_COLOR_NONE, DWMWA_WINDOW_CORNER_PREFERENCE,
    DWMWCP_ROUND,
};
use windows_sys::Win32::Graphics::Gdi::{CreateRoundRectRgn, DeleteObject, SetWindowRgn};

/// Used where the system cannot round the window by itself.
const RADIUS: f64 = 10.0;

pub fn handle(window: &Window) -> Option<HWND> {
    match window.window_handle().ok()?.as_raw() {
        RawWindowHandle::Win32(handle) => Some(handle.hwnd.get() as HWND),
        _ => None,
    }
}

/// Windows 11 does it by itself, also when the size changes. Returns false
/// where that is not possible.
pub fn round_by_system(window: &Window) -> bool {
    let Some(hwnd) = handle(window) else { return false };
    // SAFETY: both attributes take a pointer to a 4-byte value, copied by the call.
    let set = |attribute: i32, value: u32| unsafe {
        let value: *const u32 = &value;
        DwmSetWindowAttribute(hwnd, attribute as u32, value.cast(), size_of::<u32>() as u32) >= 0
    };
    let rounded = set(DWMWA_WINDOW_CORNER_PREFERENCE, DWMWCP_ROUND as u32);
    if rounded {
        set(DWMWA_BORDER_COLOR, DWMWA_COLOR_NONE);
    }
    rounded
}

/// Cuts the window to a rounded shape. To be repeated for every size.
pub fn cut(window: &Window) {
    let Some(hwnd) = handle(window) else { return };
    let size = window.outer_size();
    let diameter = (RADIUS * 2.0 * window.scale_factor()).round() as i32;
    // SAFETY: the window is alive, and the system owns the region once it is set.
    unsafe {
        if window.is_maximized() {
            SetWindowRgn(hwnd, std::ptr::null_mut(), 1);
            return;
        }
        let (width, height) = (size.width as i32 + 1, size.height as i32 + 1);
        let region = CreateRoundRectRgn(0, 0, width, height, diameter, diameter);
        if !region.is_null() && SetWindowRgn(hwnd, region, 1) == 0 {
            DeleteObject(region);
        }
    }
}
