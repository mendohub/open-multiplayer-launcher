//! The icon next to the clock, where the launcher waits while the user plays.

use std::sync::OnceLock;

use slint::winit_030::winit::window::Window;
use windows_sys::core::w;
use windows_sys::Win32::Foundation::{HWND, LPARAM, LRESULT, WPARAM};
use windows_sys::Win32::System::LibraryLoader::GetModuleHandleW;
use windows_sys::Win32::UI::Shell::{
    DefSubclassProc, SetWindowSubclass, Shell_NotifyIconW, NIF_ICON, NIF_MESSAGE, NIF_TIP, NIM_ADD,
    NIM_DELETE, NOTIFYICONDATAW,
};
use windows_sys::Win32::UI::WindowsAndMessaging::{
    ChangeWindowMessageFilterEx, GetSystemMetrics, IsWindowVisible, LoadImageW,
    RegisterWindowMessageW, IMAGE_ICON, LR_SHARED, MSGFLT_ALLOW, SM_CXSMICON, SM_CYSMICON, WM_APP,
    WM_LBUTTONUP, WM_RBUTTONUP,
};

use crate::corners::handle;
use crate::with_ui;

const ID: u32 = 1;
/// Winit does not use this range.
const WM_ICON: u32 = WM_APP + 1;
/// The one that winresource gives to the icon of the executable.
const ICON_RESOURCE: usize = 1;

/// Returns false where there is no place for icons.
pub fn add(window: &Window) -> bool {
    handle(window).is_some_and(|hwnd| listen(hwnd) && add_icon(hwnd))
}

pub fn remove(window: &Window) {
    let Some(hwnd) = handle(window) else { return };
    // SAFETY: the data outlives the call. Without an icon, it does nothing.
    unsafe { Shell_NotifyIconW(NIM_DELETE, &data(hwnd)) };
}

fn data(hwnd: HWND) -> NOTIFYICONDATAW {
    // SAFETY: every field is a number, a pointer or an array of them.
    let mut data: NOTIFYICONDATAW = unsafe { std::mem::zeroed() };
    data.cbSize = size_of::<NOTIFYICONDATAW>() as u32;
    data.hWnd = hwnd;
    data.uID = ID;
    data
}

fn add_icon(hwnd: HWND) -> bool {
    let mut data = data(hwnd);
    data.uFlags = NIF_ICON | NIF_MESSAGE | NIF_TIP;
    data.uCallbackMessage = WM_ICON;
    let mut tip = [0; 128];
    for (unit, letter) in tip.iter_mut().zip("Open Multiplayer Launcher".encode_utf16()) {
        *unit = letter;
    }
    data.szTip = tip;
    // SAFETY: the icon is a resource of this executable, which the system
    // shares and releases, and the data outlives the call.
    unsafe {
        data.hIcon = LoadImageW(
            GetModuleHandleW(std::ptr::null()),
            ICON_RESOURCE as *const u16,
            IMAGE_ICON,
            GetSystemMetrics(SM_CXSMICON),
            GetSystemMetrics(SM_CYSMICON),
            LR_SHARED,
        );
        Shell_NotifyIconW(NIM_ADD, &data) != 0
    }
}

/// Sent to every window when Explorer starts again, without the icons.
fn taskbar_created() -> u32 {
    static MESSAGE: OnceLock<u32> = OnceLock::new();
    // SAFETY: it only takes a constant text.
    *MESSAGE.get_or_init(|| unsafe { RegisterWindowMessageW(w!("TaskbarCreated")) })
}

/// Repeating it changes nothing.
fn listen(hwnd: HWND) -> bool {
    // SAFETY: the window is alive and belongs to this thread, and the function
    // exists for as long as the program does.
    unsafe {
        // Also when the launcher runs as administrator and Explorer does not.
        for message in [WM_ICON, taskbar_created()] {
            ChangeWindowMessageFilterEx(hwnd, message, MSGFLT_ALLOW, std::ptr::null_mut());
        }
        SetWindowSubclass(hwnd, Some(on_message), ID as usize, 0) != 0
    }
}

unsafe extern "system" fn on_message(
    hwnd: HWND,
    message: u32,
    wparam: WPARAM,
    lparam: LPARAM,
    _id: usize,
    _data: usize,
) -> LRESULT {
    if message == WM_ICON {
        // Without a menu, both buttons do the same.
        if matches!(lparam as u32, WM_LBUTTONUP | WM_RBUTTONUP) {
            with_ui(|ui| ui.bring_to_front());
        }
        return 0;
    }
    // SAFETY: these are the arguments that the system gave for this window.
    unsafe {
        if message == taskbar_created() && IsWindowVisible(hwnd) == 0 {
            add_icon(hwnd);
        }
        DefSubclassProc(hwnd, message, wparam, lparam)
    }
}
