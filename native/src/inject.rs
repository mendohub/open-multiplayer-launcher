//! Loads the SA-MP client into the game that the launcher has just started.

use std::borrow::Cow;
use std::ffi::c_void;
use std::os::windows::ffi::OsStrExt;
use std::os::windows::io::AsRawHandle;
use std::os::windows::process::CommandExt;
use std::path::Path;
use std::process::{Child, Command};
use std::time::{Duration, Instant};

use log::info;
use windows_sys::Win32::Foundation::{HANDLE, HMODULE, INVALID_HANDLE_VALUE, WAIT_OBJECT_0};
use windows_sys::Win32::System::Diagnostics::Debug::{ReadProcessMemory, WriteProcessMemory};
use windows_sys::Win32::System::Diagnostics::ToolHelp::{
    CreateToolhelp32Snapshot, Thread32First, Thread32Next, TH32CS_SNAPTHREAD, THREADENTRY32,
};
use windows_sys::Win32::System::LibraryLoader::{GetModuleHandleW, GetProcAddress};
use windows_sys::Win32::System::Memory::{
    VirtualAllocEx, VirtualFreeEx, MEM_COMMIT, MEM_RELEASE, MEM_RESERVE, PAGE_READWRITE,
};
use windows_sys::Win32::System::ProcessStatus::{EnumProcessModules, GetModuleBaseNameW};
use windows_sys::Win32::System::Threading::{
    CreateRemoteThread, GetExitCodeThread, OpenThread, ResumeThread, WaitForMultipleObjects,
    CREATE_SUSPENDED, THREAD_SUSPEND_RESUME,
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

/// Opens the game with `dll` loaded before any of its code runs, like SA-MP
/// itself does. Loading it while Windows is still preparing the game closes it
/// with some compatibility settings, like the one that turns off the fullscreen
/// optimizations.
pub fn start(command: &mut Command, dll: &Path) -> Result<Child> {
    let mut game = command.creation_flags(CREATE_SUSPENDED).spawn().map_err(|error| match error
        .raw_os_error()
    {
        Some(ERROR_ELEVATION_REQUIRED | ERROR_ACCESS_DENIED) => {
            LauncherError::AccessDenied("Unable to open game process".to_string())
        }
        _ => LauncherError::Process(format!("Failed to start the game: {error}")),
    })?;
    let main_thread = match main_thread(&game) {
        Ok(thread) => thread,
        Err(error) => {
            // It would stay open and paused forever.
            let _ = game.kill();
            return Err(error);
        }
    };
    // Windows has kernel32 at the same address in every 32-bit process, and
    // this one does not list its libraries yet.
    // SAFETY: the name is a valid string, and kernel32 is never unloaded.
    let kernel32 = unsafe { GetModuleHandleW(windows_sys::core::w!("kernel32.dll")) };
    let loaded = load_library(&game, kernel32, dll);
    // SAFETY: the handle is open, with the right to resume the thread.
    if unsafe { ResumeThread(main_thread.0) } == u32::MAX {
        let error = last_error("resume the game");
        let _ = game.kill();
        return Err(error);
    }
    if let Err(error) = loaded {
        info!("Could not load the client before the game starts: {error}");
        inject(&mut game, dll)?;
    }
    Ok(game)
}

/// The thread of a game that has just been created, when it is the only one.
fn main_thread(game: &Child) -> Result<OwnedHandle> {
    // SAFETY: the entry has its size set, as these functions need, and every
    // handle is checked before it is used.
    unsafe {
        let snapshot = CreateToolhelp32Snapshot(TH32CS_SNAPTHREAD, 0);
        if snapshot == INVALID_HANDLE_VALUE {
            return Err(last_error("list the threads"));
        }
        let snapshot = OwnedHandle(snapshot);
        let mut entry: THREADENTRY32 = std::mem::zeroed();
        entry.dwSize = std::mem::size_of::<THREADENTRY32>() as u32;
        let mut found = Thread32First(snapshot.0, &mut entry);
        while found != 0 {
            if entry.th32OwnerProcessID == game.id() {
                let thread = OpenThread(THREAD_SUSPEND_RESUME, 0, entry.th32ThreadID);
                if thread.is_null() {
                    return Err(last_error("open the thread of the game"));
                }
                return Ok(OwnedHandle(thread));
            }
            found = Thread32Next(snapshot.0, &mut entry);
        }
    }
    Err(LauncherError::Process("The game has no threads".to_string()))
}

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

/// Where the library of that name is in the game.
pub fn find_module(game: &Child, name: &str) -> Option<HMODULE> {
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
pub struct Patch<'a> {
    pub address: usize,
    pub original: &'a [u8],
    /// Never longer than the original.
    pub replacement: Cow<'a, [u8]>,
}

/// Changes the code of the game only where it is the expected one: other mods
/// and versions of the game change it.
pub fn apply(game: &Child, patch: &Patch) -> Result<()> {
    apply_all(game, std::slice::from_ref(patch))
}

/// The same with changes that need each other: all of them, or none.
pub fn apply_all(game: &Child, patches: &[Patch]) -> Result<()> {
    let process = game.as_raw_handle() as HANDLE;
    for patch in patches {
        let mut current = vec![0u8; patch.original.len()];
        read_into(game, patch.address, &mut current)?;
        if current != patch.original {
            let error = format!("unexpected code at {:#x}", patch.address);
            return Err(LauncherError::Injection(error));
        }
    }
    for patch in patches {
        // SAFETY: as above.
        let written = unsafe {
            let (address, code) = (patch.address as *const c_void, &patch.replacement);
            let len = code.len();
            WriteProcessMemory(process, address, code.as_ptr().cast(), len, std::ptr::null_mut())
        };
        if written == 0 {
            return Err(last_error("change the game"));
        }
    }
    Ok(())
}

/// What the game has in its memory at that address.
pub fn read<const LEN: usize>(game: &Child, address: usize) -> Result<[u8; LEN]> {
    let mut bytes = [0; LEN];
    read_into(game, address, &mut bytes)?;
    Ok(bytes)
}

fn read_into(game: &Child, address: usize, bytes: &mut [u8]) -> Result<()> {
    let process = game.as_raw_handle() as HANDLE;
    // SAFETY: the process handle is valid while `game` lives, and the size is
    // the one of the buffer. An address that the game does not have only makes
    // the call fail.
    let read = unsafe {
        let (address, buffer) = (address as *const c_void, bytes.as_mut_ptr().cast());
        ReadProcessMemory(process, address, buffer, bytes.len(), std::ptr::null_mut())
    };
    if read == 0 {
        return Err(last_error("read the game"));
    }
    Ok(())
}

struct OwnedHandle(HANDLE);

impl Drop for OwnedHandle {
    fn drop(&mut self) {
        // SAFETY: only made with open handles, and closed only here.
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
