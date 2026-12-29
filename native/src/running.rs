//! Finds a game that is already open, whoever started it.

use std::os::windows::ffi::OsStringExt;
use std::os::windows::io::{AsRawHandle, FromRawHandle, OwnedHandle};
use std::path::PathBuf;
use std::process::Child;
use std::sync::Mutex;
use std::time::{Duration, Instant, SystemTime, UNIX_EPOCH};

use log::{info, warn};
use windows_sys::Win32::Foundation::{
    BOOL, FILETIME, HWND, INVALID_HANDLE_VALUE, LPARAM, WAIT_OBJECT_0,
};
use windows_sys::Win32::System::Diagnostics::ToolHelp::{
    CreateToolhelp32Snapshot, Process32FirstW, Process32NextW, PROCESSENTRY32W, TH32CS_SNAPPROCESS,
};
use windows_sys::Win32::System::Threading::{
    GetProcessTimes, OpenProcess, QueryFullProcessImageNameW, TerminateProcess,
    WaitForSingleObject, PROCESS_QUERY_LIMITED_INFORMATION, PROCESS_SYNCHRONIZE, PROCESS_TERMINATE,
};
use windows_sys::Win32::UI::WindowsAndMessaging::{
    EnumWindows, GetWindowThreadProcessId, IsWindowVisible,
};

use crate::constants::GTA_SA_EXECUTABLE;
use crate::game;

const CHECK_INTERVAL: Duration = Duration::from_secs(3);
/// GTA San Andreas may stay in memory after closing its window. A game takes
/// less than this to end by itself.
const CLOSING_TIME: Duration = Duration::from_secs(10);
/// A game takes less than this to show its window.
const STARTING_TIME: Duration = Duration::from_secs(120);

/// Games without a window that could not be closed: they are not in use.
static LEFTOVERS: Mutex<Vec<u32>> = Mutex::new(Vec::new());

pub struct Running {
    id: u32,
    process: Option<OwnedHandle>,
}

/// `custom_exe` is the other name that the game may have, if any.
pub fn find(custom_exe: &str) -> Option<Running> {
    search(GTA_SA_EXECUTABLE, custom_exe)
}

fn search(game_exe: &str, custom_exe: &str) -> Option<Running> {
    processes().into_iter().find_map(|(id, name)| {
        let is_game = name.eq_ignore_ascii_case(game_exe);
        let is_custom = !custom_exe.is_empty() && name.eq_ignore_ascii_case(custom_exe);
        if (!is_game && !is_custom) || leftovers().contains(&id) {
            return None;
        }
        let process = open(id);
        if process.as_ref().is_some_and(|process| wait(process, 0)) {
            return None;
        }
        // Another program may have the custom name.
        let path = process.as_ref().and_then(path_of);
        let is_elsewhere = path
            .as_deref()
            .and_then(|path| path.parent())
            .is_some_and(|dir| !game::has_samp(dir) && !game::has_game(dir));
        (is_game || !is_elsewhere).then_some(Running { id, process })
    })
}

impl From<Child> for Running {
    fn from(game: Child) -> Self {
        Running { id: game.id(), process: Some(game.into()) }
    }
}

impl Running {
    /// Without a window, and not because it is starting.
    pub fn is_leftover(&self) -> bool {
        let started = self.process.as_ref().and_then(started);
        let is_old = started
            .and_then(|started| started.elapsed().ok())
            .is_some_and(|elapsed| elapsed > STARTING_TIME);
        is_old && !has_window(self.id)
    }

    /// Blocks until it is closed. Closes it when only its process is left.
    pub fn wait(self) {
        let mut had_window = self.is_leftover();
        let mut hidden_since = Instant::now();
        while !self.is_closed_after(CHECK_INTERVAL) {
            if has_window(self.id) {
                had_window = true;
                hidden_since = Instant::now();
                continue;
            }
            let limit = if had_window { CLOSING_TIME } else { STARTING_TIME };
            if hidden_since.elapsed() >= limit {
                return self.close();
            }
        }
    }

    fn is_closed_after(&self, time: Duration) -> bool {
        match &self.process {
            Some(process) => wait(process, time.as_millis() as u32),
            None => {
                std::thread::sleep(time);
                processes().iter().all(|(id, _)| *id != self.id)
            }
        }
    }

    fn close(&self) {
        let process = open_with(self.id, PROCESS_TERMINATE);
        // SAFETY: the handle is open. `self` keeps the number of the process
        // from being given to another one.
        let is_ending = self.process.is_some()
            && process
                .is_some_and(|game| unsafe { TerminateProcess(game.as_raw_handle(), 1) != 0 });
        if is_ending && self.is_closed_after(CHECK_INTERVAL) {
            info!("Closed a game that stayed in memory without a window");
        } else {
            warn!("A game without a window could not be closed");
            leftovers().push(self.id);
        }
    }
}

fn leftovers() -> std::sync::MutexGuard<'static, Vec<u32>> {
    LEFTOVERS.lock().unwrap_or_else(|error| error.into_inner())
}

/// A minimized window counts, and so does an error message of the game.
fn has_window(id: u32) -> bool {
    struct Search {
        id: u32,
        found: bool,
    }
    unsafe extern "system" fn check(window: HWND, search: LPARAM) -> BOOL {
        // SAFETY: it is the search below, which outlives the enumeration.
        let search = unsafe { &mut *(search as *mut Search) };
        let mut id = 0;
        // SAFETY: a window that no longer exists only makes them fail.
        let is_visible = unsafe {
            GetWindowThreadProcessId(window, &mut id);
            IsWindowVisible(window) != 0
        };
        search.found |= id == search.id && is_visible;
        BOOL::from(!search.found)
    }
    let mut search = Search { id, found: false };
    // SAFETY: the function is only called before this returns.
    unsafe { EnumWindows(Some(check), &raw mut search as LPARAM) };
    search.found
}

fn started(process: &OwnedHandle) -> Option<SystemTime> {
    /// Seconds from 1601, where Windows starts to count.
    const UNIX_START: u64 = 11_644_473_600;
    let zero = FILETIME { dwLowDateTime: 0, dwHighDateTime: 0 };
    let (mut start, mut exit, mut kernel, mut user) = (zero, zero, zero, zero);
    // SAFETY: the handle is open, and the four values outlive the call.
    let ok = unsafe {
        GetProcessTimes(process.as_raw_handle(), &mut start, &mut exit, &mut kernel, &mut user)
    };
    // In units of 100 nanoseconds.
    let units = u64::from(start.dwHighDateTime) << 32 | u64::from(start.dwLowDateTime);
    let since_unix = Duration::from_micros(units / 10).checked_sub(Duration::from_secs(UNIX_START));
    (ok != 0).then_some(UNIX_EPOCH + since_unix?)
}

/// Number and file name of every process.
fn processes() -> Vec<(u32, String)> {
    let mut found = Vec::new();
    // SAFETY: the list is owned until the end, and the entry has the size that
    // it says, as documented.
    unsafe {
        let list = CreateToolhelp32Snapshot(TH32CS_SNAPPROCESS, 0);
        if list == INVALID_HANDLE_VALUE {
            return found;
        }
        let list = OwnedHandle::from_raw_handle(list);
        let mut entry: PROCESSENTRY32W = std::mem::zeroed();
        entry.dwSize = size_of::<PROCESSENTRY32W>() as u32;
        let mut more = Process32FirstW(list.as_raw_handle(), &mut entry);
        while more != 0 {
            let name = entry.szExeFile.split(|&unit| unit == 0).next().unwrap_or_default();
            found.push((entry.th32ProcessID, String::from_utf16_lossy(name)));
            more = Process32NextW(list.as_raw_handle(), &mut entry);
        }
    }
    found
}

fn open(id: u32) -> Option<OwnedHandle> {
    open_with(id, PROCESS_SYNCHRONIZE | PROCESS_QUERY_LIMITED_INFORMATION)
}

fn open_with(id: u32, access: u32) -> Option<OwnedHandle> {
    // SAFETY: without a process it returns null, and otherwise a handle that
    // only its owner closes.
    unsafe {
        let process = OpenProcess(access, 0, id);
        (!process.is_null()).then(|| OwnedHandle::from_raw_handle(process))
    }
}

/// Tells whether it is closed.
fn wait(process: &OwnedHandle, milliseconds: u32) -> bool {
    // SAFETY: the handle is open while it is borrowed.
    unsafe { WaitForSingleObject(process.as_raw_handle(), milliseconds) == WAIT_OBJECT_0 }
}

fn path_of(process: &OwnedHandle) -> Option<PathBuf> {
    let mut buffer = [0u16; 1024];
    let mut len = buffer.len() as u32;
    // SAFETY: the length is the one of the buffer, and the handle is open.
    let ok = unsafe {
        QueryFullProcessImageNameW(process.as_raw_handle(), 0, buffer.as_mut_ptr(), &mut len)
    };
    (ok != 0).then(|| std::ffi::OsString::from_wide(&buffer[..len as usize]).into())
}

#[cfg(test)]
mod tests {
    use std::os::windows::process::CommandExt;

    use windows_sys::Win32::System::Threading::CREATE_NO_WINDOW;

    use super::*;

    #[test]
    fn finds_an_open_game_until_it_closes() {
        let dir = std::env::temp_dir().join(format!("omp-launcher-game-{}", std::process::id()));
        std::fs::create_dir_all(&dir).unwrap();
        let name = format!("custom-{}.exe", std::process::id());
        let root = std::env::var("SystemRoot").unwrap();
        let source = PathBuf::from(root).join(r"System32\cmd.exe");
        std::fs::copy(source, dir.join(&name)).unwrap();
        let start = || {
            let mut command = std::process::Command::new(dir.join(&name));
            command.stdin(std::process::Stdio::piped()).stdout(std::process::Stdio::null());
            command.creation_flags(CREATE_NO_WINDOW).spawn().unwrap()
        };

        // A program with that name, but not in a game folder.
        let mut other = start();
        assert!(search("", &name).is_none());
        std::fs::write(dir.join("samp.dll"), "").unwrap();
        let running = search("", &name.to_uppercase()).unwrap();
        assert_eq!(running.id, other.id());
        // It has just started, so it may still show its window.
        let started = started(running.process.as_ref().unwrap()).unwrap();
        assert!(started.elapsed().unwrap() < Duration::from_secs(60));
        assert!(!has_window(running.id) && !running.is_leftover());
        other.kill().unwrap();
        running.wait();
        // Its handle is still open here.
        assert!(search("", &name).is_none());
        other.wait().unwrap();

        let stuck = start();
        Running { id: stuck.id(), process: open(stuck.id()) }.close();
        assert!(
            search("", &name).is_none() && Running::from(stuck).is_closed_after(Duration::ZERO)
        );
        std::fs::remove_dir_all(dir).unwrap();
    }
}
