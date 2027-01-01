//! samp:// and omp:// links, and keeping a single launcher open.

use std::io::Write;
use std::os::windows::ffi::OsStrExt;
use std::path::{Path, PathBuf};
use std::time::Duration;

use windows_sys::Win32::Foundation::{
    CloseHandle, GetLastError, ERROR_PIPE_CONNECTED, HANDLE, INVALID_HANDLE_VALUE,
};
use windows_sys::Win32::Storage::FileSystem::{
    ReadFile, FILE_FLAG_FIRST_PIPE_INSTANCE, PIPE_ACCESS_INBOUND,
};
use windows_sys::Win32::System::Pipes::{
    ConnectNamedPipe, CreateNamedPipeW, DisconnectNamedPipe, PIPE_READMODE_BYTE,
    PIPE_REJECT_REMOTE_CLIENTS, PIPE_TYPE_BYTE, PIPE_WAIT,
};
use windows_sys::Win32::UI::WindowsAndMessaging::{AllowSetForegroundWindow, ASFW_ANY};
use winreg::enums::HKEY_CURRENT_USER;
use winreg::RegKey;

const SCHEMES: [&str; 2] = ["samp", "omp"];
const MAX_MESSAGE: usize = 1024;

pub fn is_link(text: &str) -> bool {
    let text = text.to_ascii_lowercase();
    SCHEMES
        .iter()
        .any(|scheme| text.strip_prefix(scheme).is_some_and(|rest| rest.starts_with("://")))
}

fn pipe_name() -> String {
    // Every user of the computer has their own launcher.
    format!(r"\\.\pipe\omp-launcher-{}", std::env::var("USERNAME").unwrap_or_default())
}

/// Passes the link, a server to enter or nothing to the launcher that is already
/// open. Returns false when there is none. See `Ui::open_message`.
pub fn send_to_open_launcher(link: &str) -> bool {
    let Ok(mut pipe) = std::fs::OpenOptions::new().write(true).open(pipe_name()) else {
        return false;
    };
    // SAFETY: takes no pointers. The user has just opened this process, so it
    // may let the other one take the focus.
    unsafe { AllowSetForegroundWindow(ASFW_ANY) };
    let link = if link.len() < MAX_MESSAGE { link } else { "" };
    pipe.write_all(format!("{link}\n").as_bytes()).is_ok()
}

/// Waits for what other launchers send. Blocks, so it needs its own thread.
pub fn listen(on_message: impl Fn(String)) {
    let name: Vec<u16> = pipe_name().encode_utf16().chain(Some(0)).collect();
    let create = || {
        // SAFETY: the name ends in zero and outlives the call.
        unsafe {
            CreateNamedPipeW(
                name.as_ptr(),
                PIPE_ACCESS_INBOUND | FILE_FLAG_FIRST_PIPE_INSTANCE,
                PIPE_TYPE_BYTE | PIPE_READMODE_BYTE | PIPE_WAIT | PIPE_REJECT_REMOTE_CLIENTS,
                1,
                0,
                MAX_MESSAGE as u32,
                0,
                std::ptr::null(),
            )
        }
    };
    // After asking for administrator permissions the previous one may still be closing.
    let pipe = (0..10).find_map(|attempt| {
        if attempt > 0 {
            std::thread::sleep(Duration::from_millis(500));
        }
        Some(create()).filter(|pipe| *pipe != INVALID_HANDLE_VALUE)
    });
    let Some(pipe) = pipe else {
        log::warn!("Links from other launchers will not arrive");
        return;
    };
    loop {
        // SAFETY: the pipe stays open until the loop ends.
        let connected = unsafe {
            ConnectNamedPipe(pipe, std::ptr::null_mut()) != 0
                || GetLastError() == ERROR_PIPE_CONNECTED
        };
        if !connected {
            break;
        }
        if let Some(message) = read_line(pipe) {
            on_message(message);
        }
        // SAFETY: same pipe as above.
        unsafe { DisconnectNamedPipe(pipe) };
    }
    // SAFETY: nothing uses it after this.
    unsafe { CloseHandle(pipe) };
}

fn read_line(pipe: HANDLE) -> Option<String> {
    let mut message = Vec::new();
    while message.len() < MAX_MESSAGE {
        let mut buffer = [0u8; MAX_MESSAGE];
        let mut len = 0u32;
        // SAFETY: the buffer has the size given and outlives the call.
        let ok = unsafe {
            ReadFile(pipe, buffer.as_mut_ptr(), buffer.len() as u32, &mut len, std::ptr::null_mut())
        };
        if ok == 0 || len == 0 {
            return None;
        }
        message.extend_from_slice(&buffer[..len as usize]);
        if let Some(end) = message.iter().position(|&byte| byte == b'\n') {
            message.truncate(end);
            return String::from_utf8(message).ok();
        }
    }
    None
}

fn class(scheme: &str) -> String {
    format!(r"Software\Classes\{scheme}")
}

/// The program that opens the links of this user.
fn registered(scheme: &str) -> Option<PathBuf> {
    let key = format!(r"{}\shell\open\command", class(scheme));
    let command: String =
        RegKey::predef(HKEY_CURRENT_USER).open_subkey(key).ok()?.get_value("").ok()?;
    let command = command.trim();
    let exe = match command.strip_prefix('"') {
        Some(rest) => rest.split('"').next()?,
        None => command.strip_suffix("\"%1\"").unwrap_or(command).trim(),
    };
    Some(PathBuf::from(exe))
}

fn is_same(a: &Path, b: &Path) -> bool {
    let lower = |path: &Path| path.to_string_lossy().to_lowercase();
    lower(a) == lower(b)
}

pub fn are_enabled() -> bool {
    let Ok(exe) = std::env::current_exe() else { return false };
    SCHEMES.iter().all(|scheme| registered(scheme).is_some_and(|other| is_same(&other, &exe)))
}

/// The user enabled the links and then moved the launcher. The links of
/// another launcher are respected.
pub fn follow_moved_launcher() {
    let lost = |scheme: &&str| registered(scheme).is_some_and(|exe| !exe.exists());
    if SCHEMES.iter().any(|scheme| lost(&scheme)) {
        if let Err(error) = enable() {
            log::warn!("Could not update the links: {error}");
        }
    }
}

pub fn enable() -> std::io::Result<()> {
    let exe = std::env::current_exe()?;
    let quoted = |after: &str| {
        let mut text = std::ffi::OsString::from("\"");
        text.push(&exe);
        text.push(after);
        text
    };
    debug_assert!(!exe.as_os_str().encode_wide().any(|unit| unit == u16::from(b'"')));
    let user = RegKey::predef(HKEY_CURRENT_USER);
    for scheme in SCHEMES {
        let (key, _) = user.create_subkey(class(scheme))?;
        key.set_value("", &format!("URL:{scheme}"))?;
        key.set_value("URL Protocol", &"")?;
        key.create_subkey("DefaultIcon")?.0.set_value("", &quoted("\",0").as_os_str())?;
        let (command, _) = key.create_subkey(r"shell\open\command")?;
        command.set_value("", &quoted("\" \"%1\"").as_os_str())?;
    }
    Ok(())
}

/// Leaves nothing in the registry, unless another launcher took the links.
pub fn disable() -> std::io::Result<()> {
    let exe = std::env::current_exe()?;
    for scheme in SCHEMES {
        if registered(scheme).is_some_and(|other| is_same(&other, &exe)) {
            RegKey::predef(HKEY_CURRENT_USER).delete_subkey_all(class(scheme))?;
        }
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn tells_links_apart() {
        assert!(is_link("samp://1.2.3.4:7777") && is_link("OMP://a.b"));
        assert!(!is_link("sampx://a") && !is_link("https://a.b") && !is_link("--host"));
    }
}
