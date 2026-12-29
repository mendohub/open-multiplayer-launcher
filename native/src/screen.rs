//! Where the window goes when it opens: the middle of the screen.

use slint::winit_030::WinitWindowAccessor;
use slint::{ComponentHandle, PhysicalPosition};
use windows_sys::Win32::Foundation::{POINT, RECT};
use windows_sys::Win32::Graphics::Gdi::{
    GetMonitorInfoW, MonitorFromPoint, MONITORINFO, MONITOR_DEFAULTTOPRIMARY,
};
use windows_sys::Win32::UI::HiDpi::{GetDpiForMonitor, MDT_EFFECTIVE_DPI};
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
        let (mut dpi, mut same_dpi) = (0, 0);
        // SAFETY: the pointers are to local values, which outlive the calls. If
        // the mouse is not available, its position is still the one of above.
        unsafe {
            GetCursorPos(&mut mouse);
            let monitor = MonitorFromPoint(mouse, MONITOR_DEFAULTTOPRIMARY);
            if GetMonitorInfoW(monitor, &mut info) == 0 {
                return None;
            }
            if GetDpiForMonitor(monitor, MDT_EFFECTIVE_DPI, &mut dpi, &mut same_dpi) < 0 {
                dpi = USER_DEFAULT_SCREEN_DPI;
            }
        }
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
