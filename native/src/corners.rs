//! Rounded corners for the window, and no frame around it.

use slint::winit_030::winit::raw_window_handle::{HasWindowHandle, RawWindowHandle};
use slint::winit_030::winit::window::Window;
use windows_sys::Win32::Foundation::{HWND, LPARAM, LRESULT, WPARAM};
use windows_sys::Win32::Graphics::Dwm::{
    DwmSetWindowAttribute, DWMWA_BORDER_COLOR, DWMWA_COLOR_NONE, DWMWA_WINDOW_CORNER_PREFERENCE,
    DWMWCP_DONOTROUND, DWMWCP_ROUND,
};
use windows_sys::Win32::Graphics::Gdi::{CreateRoundRectRgn, DeleteObject, SetWindowRgn};
use windows_sys::Win32::UI::Shell::{DefSubclassProc, SetWindowSubclass};
use windows_sys::Win32::UI::WindowsAndMessaging::{WM_NCACTIVATE, WM_NCPAINT};

use crate::system;

/// Used where the system cannot round the window by itself.
const RADIUS: f64 = 10.0;

pub fn handle(window: &Window) -> Option<HWND> {
    match window.window_handle().ok()?.as_raw() {
        RawWindowHandle::Win32(handle) => Some(handle.hwnd.get() as HWND),
        _ => None,
    }
}

/// Windows 11 does it by itself, also when the size changes. Returns false
/// where that is not possible. Some themes have square corners.
pub fn round_by_system(window: &Window, is_square: bool) -> bool {
    let Some(hwnd) = handle(window) else { return false };
    // SAFETY: both attributes take a pointer to a 4-byte value, copied by the call.
    let set = |attribute: i32, value: u32| unsafe {
        let value: *const u32 = &value;
        DwmSetWindowAttribute(hwnd, attribute as u32, value.cast(), size_of::<u32>() as u32) >= 0
    };
    let corners = if is_square { DWMWCP_DONOTROUND } else { DWMWCP_ROUND };
    let rounded = set(DWMWA_WINDOW_CORNER_PREFERENCE, corners as u32);
    if rounded {
        set(DWMWA_BORDER_COLOR, DWMWA_COLOR_NONE);
    }
    rounded
}

/// Windows 7 and 8 can paint the title bar of any window over the launcher, which
/// has its own: always without the effects of Aero, like in a virtual machine.
pub fn hide_old_frame(window: &Window) {
    /// Different from the one of the icon next to the clock.
    const ID: usize = 2;
    if !system::is_before_windows_10() {
        return;
    }
    let Some(hwnd) = handle(window) else { return };
    // SAFETY: the window is alive and belongs to this thread, and the function
    // exists for as long as the program does.
    unsafe { SetWindowSubclass(hwnd, Some(without_frame), ID, 0) };
}

unsafe extern "system" fn without_frame(
    hwnd: HWND,
    message: u32,
    wparam: WPARAM,
    lparam: LPARAM,
    _id: usize,
    _data: usize,
) -> LRESULT {
    // Not documented: how the themes ask to paint the title bar and the frame.
    const WM_NCUAHDRAWCAPTION: u32 = 0xae;
    const WM_NCUAHDRAWFRAME: u32 = 0xaf;
    let lparam = match message {
        WM_NCPAINT | WM_NCUAHDRAWCAPTION | WM_NCUAHDRAWFRAME => return 0,
        // With this value, the change is made without painting it.
        WM_NCACTIVATE => -1,
        _ => lparam,
    };
    // SAFETY: these are the arguments that the system gave for this window, or
    // one that this message accepts.
    unsafe { DefSubclassProc(hwnd, message, wparam, lparam) }
}

/// Cuts the window to its shape. To be repeated for every size.
pub fn cut(window: &Window, is_square: bool) {
    let Some(hwnd) = handle(window) else { return };
    let size = window.outer_size();
    let radius = if is_square { 0.0 } else { RADIUS };
    let mut diameter = (radius * 2.0 * window.scale_factor()).round() as i32;
    // SAFETY: the window is alive, and the system owns the region once it is set.
    unsafe {
        if window.is_maximized() {
            if !system::is_before_windows_10() {
                SetWindowRgn(hwnd, std::ptr::null_mut(), 1);
                return;
            }
            // A window without a shape of its own gets the title bar of Windows.
            diameter = 0;
        }
        let (width, height) = (size.width as i32 + 1, size.height as i32 + 1);
        let region = CreateRoundRectRgn(0, 0, width, height, diameter, diameter);
        if !region.is_null() && SetWindowRgn(hwnd, region, 1) == 0 {
            DeleteObject(region);
        }
    }
}
