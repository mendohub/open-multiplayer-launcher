//! Finds out why the game failed: from the messages that it shows, like the
//! one of SA-MP with its registers, and from the ones that Windows writes.

use std::os::windows::ffi::OsStringExt;
use std::os::windows::io::{AsRawHandle, OwnedHandle};
use std::path::PathBuf;
use std::time::{SystemTime, UNIX_EPOCH};

use log::info;
use windows_sys::Win32::Foundation::{BOOL, HMODULE, HWND, LPARAM};
use windows_sys::Win32::System::EventLog::{
    CloseEventLog, OpenEventLogW, ReadEventLogW, EVENTLOG_SEQUENTIAL_READ,
};
use windows_sys::Win32::System::ProcessStatus::{
    EnumProcessModules, GetModuleFileNameExW, GetModuleInformation, MODULEINFO,
};
use windows_sys::Win32::System::Threading::{PROCESS_QUERY_INFORMATION, PROCESS_VM_READ};
use windows_sys::Win32::UI::WindowsAndMessaging::{
    EnumChildWindows, EnumWindows, GetClassNameW, GetWindowTextW, GetWindowThreadProcessId,
    IsWindowVisible, SendMessageTimeoutW, SMTO_ABORTIFHUNG, WM_GETTEXT,
};

use crate::constants::PROCESS_MODULE_BUFFER_SIZE;
use crate::running;

/// Class of the windows that only show a message.
const DIALOG_CLASS: &str = "#32770";
/// Of ReadEventLogW: the newest events first.
const EVENTLOG_BACKWARDS_READ: u32 = 8;
/// What SA-MP writes before the place where the game failed.
const ADDRESS_LABEL: &str = "Exception At Address: 0x";
const MAX_TEXT_LEN: usize = 8192;
const TEXT_TIMEOUT_MS: u32 = 1000;

#[derive(Clone, Debug, Default, PartialEq)]
pub struct Failure {
    /// The program or library that failed. `None` when it was in none.
    pub file: Option<PathBuf>,
    pub code: Option<u32>,
    /// In a library that was already unloaded: the user was leaving the game.
    pub was_closing: bool,
}

/// Looks at the messages of an open game.
#[derive(Default)]
pub struct Watch {
    seen: Vec<usize>,
    pub failure: Option<Failure>,
}

impl Watch {
    /// Each message is only written once in the log.
    pub fn look(&mut self, id: u32) {
        for window in dialogs(id) {
            if self.seen.contains(&(window as usize)) {
                continue;
            }
            self.seen.push(window as usize);
            let text = text_of(window);
            info!("The game shows a message: {text}");
            if let Some(address) = failed_address(&text) {
                let modules = modules(id);
                let file = module_at(&modules, address);
                self.failure = Some(Failure { file, ..Default::default() });
                let involved = involved(&text, &modules);
                info!("Failed at {address:#x}: {:?}. In its stack: {involved:?}", self.failure);
            }
        }
    }
}

fn failed_address(text: &str) -> Option<usize> {
    let start = text.find(ADDRESS_LABEL)? + ADDRESS_LABEL.len();
    let address = text[start..].split(|c: char| !c.is_ascii_hexdigit()).next()?;
    usize::from_str_radix(address, 16).ok()
}

/// Files with something in the stack that the message shows, which may have
/// something to do with it.
fn involved(text: &str, modules: &[Module]) -> Vec<String> {
    let mut names: Vec<String> = Vec::new();
    for number in text.split("0x").skip(1) {
        let digits = number.split(|c: char| !c.is_ascii_hexdigit()).next().unwrap_or_default();
        let Ok(address) = usize::from_str_radix(digits, 16) else { continue };
        let Some(name) = module_at(modules, address)
            .and_then(|file| Some(file.file_name()?.to_string_lossy().into_owned()))
        else {
            continue;
        };
        if !names.contains(&name) {
            names.push(name);
        }
    }
    names
}

struct Module {
    file: PathBuf,
    start: usize,
    size: usize,
}

fn module_at(modules: &[Module], address: usize) -> Option<PathBuf> {
    let has = |module: &&Module| {
        address.checked_sub(module.start).is_some_and(|offset| offset < module.size)
    };
    modules.iter().find(has).map(|module| module.file.clone())
}

fn modules(id: u32) -> Vec<Module> {
    let Some(process) = running::open_with(id, PROCESS_QUERY_INFORMATION | PROCESS_VM_READ) else {
        return Vec::new();
    };
    list_modules(&process)
}

fn list_modules(process: &OwnedHandle) -> Vec<Module> {
    let process = process.as_raw_handle();
    let mut found: [HMODULE; PROCESS_MODULE_BUFFER_SIZE] =
        [std::ptr::null_mut(); PROCESS_MODULE_BUFFER_SIZE];
    let mut needed = 0;
    // SAFETY: the handle is open while it is borrowed, and the size is the one
    // of the buffer.
    let listed = unsafe {
        EnumProcessModules(process, found.as_mut_ptr(), size_of_val(&found) as u32, &mut needed)
    };
    if listed == 0 {
        return Vec::new();
    }
    let count = (needed as usize / size_of::<HMODULE>()).min(found.len());
    let describe = |&module: &HMODULE| {
        let mut path = [0u16; 1024];
        // SAFETY: as above. The structure only has numbers and a pointer that
        // is not followed.
        unsafe {
            let mut place: MODULEINFO = std::mem::zeroed();
            let size = size_of::<MODULEINFO>() as u32;
            if GetModuleInformation(process, module, &mut place, size) == 0 {
                return None;
            }
            let len = GetModuleFileNameExW(process, module, path.as_mut_ptr(), path.len() as u32);
            Some(Module {
                file: std::ffi::OsString::from_wide(&path[..len as usize]).into(),
                start: place.lpBaseOfDll as usize,
                size: place.SizeOfImage as usize,
            })
        }
    };
    found[..count].iter().filter_map(describe).collect()
}

/// Windows of that process that show a message.
fn dialogs(id: u32) -> Vec<HWND> {
    struct Search {
        id: u32,
        found: Vec<HWND>,
    }
    unsafe extern "system" fn check(window: HWND, search: LPARAM) -> BOOL {
        // SAFETY: it is the search below, which outlives the enumeration.
        let search = unsafe { &mut *(search as *mut Search) };
        let mut id = 0;
        let mut class = [0u16; 32];
        // SAFETY: a window that no longer exists only makes them fail, and the
        // length is the one of the buffer.
        let len = unsafe {
            GetWindowThreadProcessId(window, &mut id);
            if id != search.id || IsWindowVisible(window) == 0 {
                return 1;
            }
            GetClassNameW(window, class.as_mut_ptr(), class.len() as i32)
        };
        if String::from_utf16_lossy(&class[..len as usize]) == DIALOG_CLASS {
            search.found.push(window);
        }
        1
    }
    let mut search = Search { id, found: Vec::new() };
    // SAFETY: the function is only called before this returns.
    unsafe { EnumWindows(Some(check), &raw mut search as LPARAM) };
    search.found
}

/// The title and everything that it says.
fn text_of(window: HWND) -> String {
    unsafe extern "system" fn add(window: HWND, texts: LPARAM) -> BOOL {
        // SAFETY: it is the list below, which outlives the enumeration.
        let texts = unsafe { &mut *(texts as *mut Vec<String>) };
        let mut buffer = vec![0u16; MAX_TEXT_LEN];
        let mut len = 0;
        // SAFETY: Windows copies the text from the other process, up to the
        // length of the buffer. A game that does not answer is not waited for.
        unsafe {
            SendMessageTimeoutW(
                window,
                WM_GETTEXT,
                buffer.len(),
                buffer.as_mut_ptr() as LPARAM,
                SMTO_ABORTIFHUNG,
                TEXT_TIMEOUT_MS,
                &mut len,
            );
        }
        let text = String::from_utf16_lossy(&buffer[..len.min(MAX_TEXT_LEN)]);
        let text = text.trim();
        if !text.is_empty() {
            texts.push(text.to_string());
        }
        1
    }
    let mut title = [0u16; 256];
    // SAFETY: the length is the one of the buffer.
    let len = unsafe { GetWindowTextW(window, title.as_mut_ptr(), title.len() as i32) };
    let mut texts = vec![String::from_utf16_lossy(&title[..len as usize])];
    // SAFETY: the function is only called before this returns.
    unsafe { EnumChildWindows(window, Some(add), &raw mut texts as LPARAM) };
    texts.join("\n")
}

/// What Windows wrote about a program with that name that failed after `since`.
pub fn reported(exe_name: &str, since: SystemTime) -> Option<Failure> {
    const APPLICATION_ERROR: u32 = 1000;
    const MAX_READS: usize = 20;

    let since = since.duration_since(UNIX_EPOCH).ok()?.as_secs();
    // SAFETY: the name is a valid string, and the log is closed below.
    let log = unsafe { OpenEventLogW(std::ptr::null(), windows_sys::core::w!("Application")) };
    if log.is_null() {
        return None;
    }
    let mut failure = None;
    let mut buffer = vec![0u8; 0x10000];
    'reads: for _ in 0..MAX_READS {
        let (mut read, mut needed) = (0, 0);
        // SAFETY: the length is the one of the buffer.
        let ok = unsafe {
            ReadEventLogW(
                log,
                EVENTLOG_SEQUENTIAL_READ | EVENTLOG_BACKWARDS_READ,
                0,
                buffer.as_mut_ptr().cast(),
                buffer.len() as u32,
                &mut read,
                &mut needed,
            )
        };
        if ok == 0 {
            break;
        }
        let mut rest = &buffer[..(read as usize).min(buffer.len())];
        while let Some(event) = Event::read(rest) {
            if u64::from(event.time) < since {
                break 'reads;
            }
            let is_same =
                event.texts.first().is_some_and(|name| name.eq_ignore_ascii_case(exe_name));
            if event.id & 0xffff == APPLICATION_ERROR && is_same {
                failure = event.failure();
                break 'reads;
            }
            rest = &rest[event.len..];
        }
    }
    // SAFETY: it was opened above, and it is not used again.
    unsafe { CloseEventLog(log) };
    failure
}

/// An entry of the log of Windows: EVENTLOGRECORD, with its texts after it.
struct Event {
    len: usize,
    /// In seconds from 1970.
    time: u32,
    id: u32,
    texts: Vec<String>,
}

impl Event {
    fn read(data: &[u8]) -> Option<Self> {
        const HEADER_LEN: usize = 56;
        let number = |at: usize| Some(u32::from_le_bytes(data.get(at..at + 4)?.try_into().ok()?));
        let len = number(0)? as usize;
        if len < HEADER_LEN || len > data.len() {
            return None;
        }
        let count = number(26)? as usize & 0xffff;
        let texts = data.get(number(36)? as usize..len).unwrap_or_default();
        let texts: Vec<_> =
            texts.chunks_exact(2).map(|pair| u16::from_le_bytes([pair[0], pair[1]])).collect();
        let texts = texts.split(|&unit| unit == 0).take(count);
        Some(Self {
            len,
            time: number(12)?,
            id: number(20)?,
            texts: texts.map(String::from_utf16_lossy).collect(),
        })
    }

    /// Its texts: program, version, date, library, version, date, code, place,
    /// process, start, path of the program and path of the library.
    fn failure(&self) -> Option<Failure> {
        let code = self.texts.get(6)?;
        let was_closing = self.texts.get(3)?.ends_with("_unloaded");
        let file = self.texts.get(11).filter(|path| !path.is_empty()).or(self.texts.get(3))?;
        Some(Failure {
            file: (file != "unknown").then(|| PathBuf::from(file)),
            code: u32::from_str_radix(code.trim_start_matches("0x"), 16).ok(),
            was_closing,
        })
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const MESSAGE: &str = "SA:MP An exception occured\nSA-MP 0.3.7-R5\r\n\
        Exception At Address: 0x0F001234\r\nBase: 0x03A10000\r\n\r\nRegisters:\r\n\
        EAX: 0x00000000\tEBX: 0x10000010\r\n\r\nStack:\r\n+0000: 0x10000020   0x00401000";

    fn module(name: &str, start: usize) -> Module {
        Module { file: PathBuf::from(format!(r"C:\GTA\{name}")), start, size: 0x10000 }
    }

    #[test]
    fn understands_the_message_of_samp() {
        assert_eq!(failed_address(MESSAGE), Some(0x0f001234));
        assert_eq!(failed_address("Exception At Address: 0x"), None);
        assert_eq!(failed_address("Cannot find 800x600 video mode"), None);
        let modules = [module("gta_sa.exe", 0x400000), module("a.asi", 0x10000000)];
        assert_eq!(module_at(&modules, 0x0f001234), None);
        assert_eq!(module_at(&modules, 0x10000000), Some(r"C:\GTA\a.asi".into()));
        assert_eq!(module_at(&modules, 0x10010000), None);
        assert_eq!(involved(MESSAGE, &modules), ["a.asi", "gta_sa.exe"]);
    }

    #[test]
    fn finds_its_own_modules() {
        let modules = modules(std::process::id());
        let found = module_at(&modules, finds_its_own_modules as fn() as usize).unwrap();
        assert_eq!(found.file_name(), std::env::current_exe().unwrap().file_name());
    }

    #[test]
    fn understands_an_event() {
        let texts =
            "gta_sa.exe|1.0|427101ca|a.asi|0.0|5f|c0000005|00001234|0x1|0x2|C:\\g|C:\\a.asi|";
        let texts: Vec<u8> =
            texts.replace('|', "\0").encode_utf16().flat_map(u16::to_le_bytes).collect();
        let mut data = vec![0u8; 56];
        let mut write =
            |at: usize, value: u32| data[at..at + 4].copy_from_slice(&value.to_le_bytes());
        write(0, 56 + texts.len() as u32);
        write(12, 1000);
        write(20, 0x400003e8);
        write(26, 12);
        write(36, 56);
        data.extend(texts);
        let mut event = Event::read(&data).unwrap();
        assert_eq!((event.len, event.time, event.id & 0xffff), (data.len(), 1000, 1000));
        let mut failure =
            Failure { file: Some(r"C:\a.asi".into()), code: Some(0xc0000005), was_closing: false };
        assert_eq!(event.failure(), Some(failure.clone()));
        event.texts[3] = "a.asi_unloaded".to_string();
        failure.was_closing = true;
        assert_eq!(event.failure(), Some(failure));
        assert!(Event::read(&data[..40]).is_none() && Event::read(&[]).is_none());
        // None of the ones of this computer makes it fail.
        assert_eq!(reported("not-a-program.exe", UNIX_EPOCH), None);
    }

    /// `FAILED_PROGRAM`: name of one that failed in this computer.
    #[test]
    #[ignore]
    fn finds_real_events() {
        let name = std::env::var("FAILED_PROGRAM").unwrap();
        println!("{:?}", reported(&name, UNIX_EPOCH).unwrap());
    }
}
