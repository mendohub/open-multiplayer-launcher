//! Where the window goes when it opens: the middle of the screen.

use slint::winit_030::WinitWindowAccessor;
use slint::{ComponentHandle, PhysicalPosition};
use windows_sys::core::HRESULT;
use windows_sys::Win32::Foundation::{POINT, RECT};
use windows_sys::Win32::Graphics::Gdi::{
    GetDC, GetDeviceCaps, GetMonitorInfoW, MonitorFromPoint, ReleaseDC, HMONITOR, LOGPIXELSX,
    MONITORINFO, MONITOR_DEFAULTTOPRIMARY,
};
use windows_sys::Win32::System::LibraryLoader::{
    GetProcAddress, LoadLibraryExW, LOAD_LIBRARY_SEARCH_SYSTEM32,
};
use windows_sys::Win32::UI::HiDpi::{MDT_EFFECTIVE_DPI, MONITOR_DPI_TYPE};
use windows_sys::Win32::UI::WindowsAndMessaging::{GetCursorPos, USER_DEFAULT_SCREEN_DPI};

use crate::MainWindow;

/// What the taskbar leaves free of a screen, in its pixels.
#[derive(Clone, Copy)]
struct Area {
    x: i32,
    y: i32,
    width: i32,
    height: i32,
    /// How much Windows enlarges everything there.
    scale: f32,
}

impl Area {
    /// Of the screen with the mouse, which is where the launcher was opened.
    fn current() -> Option<Self> {
        const EMPTY: RECT = RECT { left: 0, top: 0, right: 0, bottom: 0 };
        let mut mouse = POINT { x: 0, y: 0 };
        let mut info = MONITORINFO {
            cbSize: size_of::<MONITORINFO>() as u32,
            rcMonitor: EMPTY,
            rcWork: EMPTY,
            dwFlags: 0,
        };
        // SAFETY: the pointers are to local values, which outlive the calls. If
        // the mouse is not available, its position is still the one of above.
        let dpi = unsafe {
            GetCursorPos(&mut mouse);
            let monitor = MonitorFromPoint(mouse, MONITOR_DEFAULTTOPRIMARY);
            if GetMonitorInfoW(monitor, &mut info) == 0 {
                return None;
            }
            dpi_of(monitor).unwrap_or_else(dpi_of_system)
        };
        let area = info.rcWork;
        Some(Self {
            x: area.left,
            y: area.top,
            width: area.right - area.left,
            height: area.bottom - area.top,
            scale: dpi as f32 / USER_DEFAULT_SCREEN_DPI as f32,
        })
    }

    /// For a window of that size. A bigger one keeps its title bar visible.
    fn center(&self, width: i32, height: i32) -> PhysicalPosition {
        PhysicalPosition::new(
            self.x + ((self.width - width) / 2).max(0),
            self.y + ((self.height - height) / 2).max(0),
        )
    }
}

type GetDpiForMonitor =
    unsafe extern "system" fn(HMONITOR, MONITOR_DPI_TYPE, *mut u32, *mut u32) -> HRESULT;

/// `None` in Windows 7 and 8, where the launcher would not even open if it asked
/// for this function in the usual way.
fn dpi_of(monitor: HMONITOR) -> Option<u32> {
    let (mut dpi, mut same_dpi) = (0, 0);
    // SAFETY: the names end in zero, the library is never unloaded, the function
    // has that type since it exists, and the pointers are to local values.
    let result = unsafe {
        let library = LoadLibraryExW(
            windows_sys::core::w!("shcore.dll"),
            std::ptr::null_mut(),
            LOAD_LIBRARY_SEARCH_SYSTEM32,
        );
        if library.is_null() {
            return None;
        }
        let function = GetProcAddress(library, windows_sys::core::s!("GetDpiForMonitor"))?;
        let function =
            std::mem::transmute::<unsafe extern "system" fn() -> isize, GetDpiForMonitor>(function);
        function(monitor, MDT_EFFECTIVE_DPI, &mut dpi, &mut same_dpi)
    };
    (result >= 0 && dpi > 0).then_some(dpi)
}

/// There, every screen has the same one.
fn dpi_of_system() -> u32 {
    // SAFETY: without a window it is the whole screen, which is released.
    let dpi = unsafe {
        let screen = GetDC(std::ptr::null_mut());
        let dpi = GetDeviceCaps(screen, LOGPIXELSX as i32);
        ReleaseDC(std::ptr::null_mut(), screen);
        dpi
    };
    u32::try_from(dpi).ok().filter(|dpi| *dpi > 0).unwrap_or(USER_DEFAULT_SCREEN_DPI)
}

/// Before the window exists, so it appears in its place.
pub fn center(window: &MainWindow) {
    let Some(area) = Area::current() else { return };
    // The window is smaller than usual where it would not fit.
    window.set_room_width(area.width as f32 / area.scale);
    window.set_room_height(area.height as f32 / area.scale);
    let pixels = |size: f32| (size * area.scale).round() as i32;
    let size = (pixels(window.get_open_width()), pixels(window.get_open_height()));
    window.window().set_position(area.center(size.0, size.1));

    // Its real size can be another one between screens with different scales.
    let weak = window.as_weak();
    let _ = slint::invoke_from_event_loop(move || {
        let Some(window) = weak.upgrade() else { return };
        let window = window.window();
        let Some(size) = window.with_winit_window(|window| window.outer_size()) else { return };
        let position = area.center(size.width as i32, size.height as i32);
        if window.position() != position {
            window.set_position(position);
        }
    });
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn centers_in_any_screen() {
        let area = |x, y, width, height| Area { x, y, width, height, scale: 1.0 };
        let center = |area: Area, width, height| {
            let position = area.center(width, height);
            (position.x, position.y)
        };
        assert_eq!(center(area(0, 0, 1600, 868), 1000, 700), (300, 84));
        assert_eq!(center(area(0, 0, 3840, 2088), 1500, 1050), (1170, 519));
        // With the taskbar at the left or at the top, and at the left of the main screen.
        assert_eq!(center(area(62, 0, 1858, 1080), 1000, 700), (491, 190));
        assert_eq!(center(area(-1920, 40, 1920, 1040), 1000, 700), (-1460, 210));
        assert_eq!(center(area(0, 0, 1366, 728), 1366, 875), (0, 0));
    }
}
