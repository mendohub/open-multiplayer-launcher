//! What changes between versions of Windows.

use std::sync::OnceLock;

use winreg::enums::*;
use winreg::RegKey;

/// Windows 7, 8 and 8.1.
pub fn is_before_windows_10() -> bool {
    static IS_BEFORE: OnceLock<bool> = OnceLock::new();
    *IS_BEFORE.get_or_init(|| {
        // This value only exists since Windows 10. The functions that give the
        // version do not always tell the real one.
        let version = RegKey::predef(HKEY_LOCAL_MACHINE)
            .open_subkey_with_flags(
                r"SOFTWARE\Microsoft\Windows NT\CurrentVersion",
                KEY_READ | KEY_WOW64_64KEY,
            )
            .and_then(|key| key.get_value::<u32, _>("CurrentMajorVersionNumber"));
        matches!(version, Err(error) if error.kind() == std::io::ErrorKind::NotFound)
    })
}
