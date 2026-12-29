//! Loads the SA-MP client into the game that the launcher has just started.

use std::ffi::c_void;
use std::os::windows::ffi::OsStrExt;
use std::os::windows::io::AsRawHandle;
use std::path::Path;
use std::process::Child;
use std::time::{Duration, Instant};

use log::info;
use windows_sys::Win32::Foundation::{HANDLE, HMODULE, WAIT_OBJECT_0};
use windows_sys::Win32::System::Diagnostics::Debug::{ReadProcessMemory, WriteProcessMemory};
use windows_sys::Win32::System::LibraryLoader::{GetModuleHandleW, GetProcAddress};
use windows_sys::Win32::System::Memory::{
    VirtualAllocEx, VirtualFreeEx, MEM_COMMIT, MEM_RELEASE, MEM_RESERVE, PAGE_READWRITE,
};
use windows_sys::Win32::System::ProcessStatus::{EnumProcessModules, GetModuleBaseNameW};
use windows_sys::Win32::System::Threading::{
    CreateRemoteThread, GetExitCodeThread, WaitForMultipleObjects,
};

use crate::constants::*;
use crate::errors::*;

const POLL_INTERVAL: Duration = Duration::from_millis(20);
const STARTUP_TIMEOUT: Duration = Duration::from_secs(10);
/// Some executables unpack themselves first: this is a library the game loads
/// once it really starts.
const GAME_READY_MODULE: &str = "vorbis";
const GAME_READY_TIMEOUT: Duration = Duration::from_secs(60);
const LOAD_TIMEOUT_MS: u32 = 30_000;

/// Loads `dll` in the game, insisting while it starts.
pub fn inject(game: &mut Child, dll: &Path) -> Result<()> {
    let name = dll.file_name().unwrap_or_default().to_string_lossy().into_owned();
    match inject_with_retries(game, dll) {
        Ok(()) => Ok(()),
        Err(error) => {
            info!("Could not load {name} yet, waiting for the game: {error}");
            wait_for_module(game, GAME_READY_MODULE, GAME_READY_TIMEOUT)?;
            inject_with_retries(game, dll)
        }
    }
}

fn inject_with_retries(game: &mut Child, dll: &Path) -> Result<()> {
    let mut attempt = 0;
    loop {
        let result = wait_for_module(game, "kernel32.dll", STARTUP_TIMEOUT)
            .and_then(|kernel32| load_library(game, kernel32, dll));
        attempt += 1;
        if result.is_ok() || attempt > INJECTION_MAX_RETRIES || has_exited(game) {
            return result;
        }
        std::thread::sleep(Duration::from_millis(INJECTION_RETRY_DELAY_MS));
    }
}

fn has_exited(game: &mut Child) -> bool {
    !matches!(game.try_wait(), Ok(None))
}

fn wait_for_module(game: &mut Child, name: &str, timeout: Duration) -> Result<HMODULE> {
    let started = Instant::now();
    loop {
        if let Some(module) = find_module(game, name) {
            return Ok(module);
        }
        if has_exited(game) {
            return Err(LauncherError::Process("The game closed while starting".to_string()));
        }
        if started.elapsed() > timeout {
            return Err(LauncherError::Injection(format!("{name} was not found in the game")));
        }
        std::thread::sleep(POLL_INTERVAL);
    }
}

fn find_module(game: &Child, name: &str) -> Option<HMODULE> {
    let process = game.as_raw_handle() as HANDLE;
    let mut modules: [HMODULE; PROCESS_MODULE_BUFFER_SIZE] =
        [std::ptr::null_mut(); PROCESS_MODULE_BUFFER_SIZE];
    let mut needed = 0u32;
    // SAFETY: `game` keeps its process handle open, and the size passed is the
    // one of the buffer.
    let listed = unsafe {
        EnumProcessModules(
            process,
            modules.as_mut_ptr(),
            std::mem::size_of_val(&modules) as u32,
            &mut needed,
        )
    };
    if listed == 0 {
        return None;
    }
    let count = (needed as usize / std::mem::size_of::<HMODULE>()).min(modules.len());
    modules[..count].iter().copied().find(|&module| {
        let mut buffer = [0u16; 260];
        // SAFETY: as above.
        let length = unsafe {
            GetModuleBaseNameW(process, module, buffer.as_mut_ptr(), buffer.len() as u32)
        };
        String::from_utf16_lossy(&buffer[..length as usize]).to_lowercase().contains(name)
    })
}

/// Runs `LoadLibraryW(dll)` in the game. Launcher and game are both 32-bit, so
/// the function is at the same distance from the start of kernel32 in both.
fn load_library(game: &Child, remote_kernel32: HMODULE, dll: &Path) -> Result<()> {
    let process = game.as_raw_handle() as HANDLE;
    let path: Vec<u16> = dll.as_os_str().encode_wide().chain(Some(0)).collect();
    let size = std::mem::size_of_val(path.as_slice());

    // SAFETY: the process handle is valid while `game` lives. The memory is
    // allocated in the game with the size that is written, and it is released
    // only when the thread that reads it has finished. The start address is
    // LoadLibraryW, which takes one pointer like a thread function does.
    unsafe {
        let kernel32 = GetModuleHandleW(windows_sys::core::w!("kernel32.dll"));
        let function = GetProcAddress(kernel32, windows_sys::core::s!("LoadLibraryW"))
            .ok_or_else(|| last_error("find LoadLibraryW"))?;
        let offset = function as usize - kernel32 as usize;
        let start = remote_kernel32 as usize + offset;

        let memory = VirtualAllocEx(
            process,
            std::ptr::null(),
            size,
            MEM_COMMIT | MEM_RESERVE,
            PAGE_READWRITE,
        );
        if memory.is_null() {
            return Err(last_error("reserve memory"));
        }
        let release = || {
            VirtualFreeEx(process, memory, 0, MEM_RELEASE);
        };
        if WriteProcessMemory(process, memory, path.as_ptr().cast(), size, std::ptr::null_mut())
            == 0
        {
            let error = last_error("write the path");
            release();
            return Err(error);
        }

        let thread = CreateRemoteThread(
            process,
            std::ptr::null(),
            0,
            Some(std::mem::transmute::<usize, unsafe extern "system" fn(*mut c_void) -> u32>(
                start,
            )),
            memory,
            0,
            std::ptr::null_mut(),
        );
        if thread.is_null() {
            let error = last_error("start the loading thread");
            release();
            return Err(error);
        }
        let thread = OwnedHandle(thread);
        let waited = WaitForMultipleObjects(2, [thread.0, process].as_ptr(), 0, LOAD_TIMEOUT_MS);
        if waited != WAIT_OBJECT_0 {
            return Err(LauncherError::Injection(
                "The game did not finish loading the library".to_string(),
            ));
        }
        release();

        let mut module = 0u32;
        if GetExitCodeThread(thread.0, &mut module) == 0 || module == 0 {
            return Err(LauncherError::Injection("The game rejected the library".to_string()));
        }
    }
    Ok(())
}

/// A change in the code of the game.
pub struct Patch {
    pub address: usize,
    pub original: &'static [u8],
    /// Never longer than the original.
    pub replacement: &'static [u8],
}

/// Changes the code of the game only where it is the expected one: other mods
/// and versions of the game change it.
pub fn apply(game: &Child, patch: &Patch) -> Result<()> {
    let process = game.as_raw_handle() as HANDLE;
    let address = patch.address as *const c_void;
    let mut current = vec![0u8; patch.original.len()];
    // SAFETY: the process handle is valid while `game` lives, and the sizes are
    // the ones of the buffers. An address that the game does not have only
    // makes the calls fail.
    let read = unsafe {
        let buffer = current.as_mut_ptr().cast();
        ReadProcessMemory(process, address, buffer, current.len(), std::ptr::null_mut())
    };
    if read == 0 {
        return Err(last_error("read the game"));
    }
    if current != patch.original {
        return Err(LauncherError::Injection(format!("unexpected code at {:#x}", patch.address)));
    }
    // SAFETY: as above.
    let written = unsafe {
        let code = patch.replacement;
        WriteProcessMemory(process, address, code.as_ptr().cast(), code.len(), std::ptr::null_mut())
    };
    if written == 0 {
        return Err(last_error("change the game"));
    }
    Ok(())
}

struct OwnedHandle(HANDLE);

impl Drop for OwnedHandle {
    fn drop(&mut self) {
        // SAFETY: created by `load_library`, and closed only here.
        unsafe { windows_sys::Win32::Foundation::CloseHandle(self.0) };
    }
}

fn last_error(action: &str) -> LauncherError {
    let error = std::io::Error::last_os_error();
    match error.raw_os_error() {
        Some(ERROR_ACCESS_DENIED) => LauncherError::AccessDenied(action.to_string()),
        _ => LauncherError::Injection(format!("Failed to {action}: {error}")),
    }
}
