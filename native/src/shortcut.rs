//! Icons on the desktop that enter a server right away.

use std::path::{Path, PathBuf};

use windows::core::{Interface, Result, HSTRING};
use windows::Win32::Foundation::{ERROR_FILE_NOT_FOUND, MAX_PATH};
use windows::Win32::System::Com::{
    CoCreateInstance, CoInitializeEx, CoUninitialize, IPersistFile, CLSCTX_INPROC_SERVER,
    COINIT_APARTMENTTHREADED, STGM_READ,
};
use windows::Win32::UI::Shell::{IShellLinkW, ShellLink};

use crate::{args, own_mods, packages};

/// What Windows needs while this thread uses its shortcuts.
struct Com;

impl Com {
    fn start() -> Result<Self> {
        // SAFETY: takes no pointers. It is undone once, when this is dropped.
        unsafe { CoInitializeEx(None, COINIT_APARTMENTTHREADED) }.ok()?;
        Ok(Self)
    }

    fn new_link(&self) -> Result<IShellLinkW> {
        // SAFETY: COM was started in this thread, and the object has that type.
        unsafe { CoCreateInstance(&ShellLink, None, CLSCTX_INPROC_SERVER) }
    }
}

impl Drop for Com {
    fn drop(&mut self) {
        // SAFETY: only exists when it was started in this thread.
        unsafe { CoUninitialize() };
    }
}

/// Puts it on the desktop. `address` was already checked. Blocks, and uses COM,
/// so it needs its own thread.
pub fn create(name: &str, address: &str) -> Result<PathBuf> {
    let not_found = || windows::core::Error::from(ERROR_FILE_NOT_FOUND);
    let desktop = dirs_next::desktop_dir().ok_or_else(not_found)?;
    let exe = std::env::current_exe().map_err(|_| not_found())?;
    create_in(&desktop, name, &exe, address)
}

fn create_in(dir: &Path, name: &str, exe: &Path, address: &str) -> Result<PathBuf> {
    let com = Com::start()?;
    let arguments = format!("{} {address}", args::PLAY);
    let file = free_name(&com, dir, &file_name(name, address), &arguments);
    let link = com.new_link()?;
    // SAFETY: the texts end in zero and outlive the calls.
    unsafe {
        link.SetPath(&HSTRING::from(exe.as_os_str()))?;
        link.SetArguments(&HSTRING::from(&arguments))?;
        link.SetDescription(&HSTRING::from(address))?;
        if let Some(dir) = exe.parent() {
            link.SetWorkingDirectory(&HSTRING::from(dir.as_os_str()))?;
        }
        link.cast::<IPersistFile>()?.Save(&HSTRING::from(file.as_os_str()), true)?;
    }
    Ok(file)
}

/// The name of the server, if it can be one of a file.
fn file_name(name: &str, address: &str) -> String {
    let name = own_mods::clean_name(name);
    if packages::is_safe_name(&name) {
        name
    } else {
        address.replace(':', " ")
    }
}

/// The one of the same server is replaced, and the rest are not touched.
fn free_name(com: &Com, dir: &Path, name: &str, arguments: &str) -> PathBuf {
    let file = |number: u32| match number {
        1 => dir.join(format!("{name}.lnk")),
        number => dir.join(format!("{name} ({number}).lnk")),
    };
    let is_usable = |file: &PathBuf| {
        !file.exists() || arguments_of(com, file).is_ok_and(|other| other == arguments)
    };
    (1..).map(file).find(is_usable).unwrap_or_else(|| file(1))
}

fn arguments_of(com: &Com, file: &Path) -> Result<String> {
    let link = com.new_link()?;
    let mut buffer = [0u16; MAX_PATH as usize];
    // SAFETY: the text ends in zero, and the size of the buffer goes with it.
    unsafe {
        link.cast::<IPersistFile>()?.Load(&HSTRING::from(file.as_os_str()), STGM_READ)?;
        link.GetArguments(&mut buffer)?;
    }
    let len = buffer.iter().position(|unit| *unit == 0).unwrap_or(buffer.len());
    Ok(String::from_utf16_lossy(&buffer[..len]))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn names_the_file_like_the_server() {
        assert_eq!(file_name("Los Santos | RP [0.3.7]", "1.2.3.4:7777"), "Los Santos RP [0.3.7]");
        assert_eq!(file_name("", "1.2.3.4:7777"), "1.2.3.4 7777");
        assert_eq!(file_name("../..", "a.b:1"), "a.b 1");
        assert_eq!(file_name("CON", "a.b:1"), "a.b 1");
    }

    #[test]
    fn creates_one_for_each_server() {
        let dir = std::env::temp_dir().join(format!("omp-shortcut-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(&dir).unwrap();
        let exe = std::env::current_exe().unwrap();
        let create = |address: &str| create_in(&dir, "Ñandú", &exe, address).unwrap();
        let first = create("1.2.3.4:7777");
        assert_eq!(first, dir.join("Ñandú.lnk"));
        assert_eq!(create("1.2.3.4:7778"), dir.join("Ñandú (2).lnk"));
        assert_eq!(create("1.2.3.4:7777"), first);
        let com = Com::start().unwrap();
        assert_eq!(arguments_of(&com, &first).unwrap(), "--play 1.2.3.4:7777");
        // Something else of the user with that name.
        std::fs::write(&first, "text").unwrap();
        assert_eq!(create("1.2.3.4:7777"), dir.join("Ñandú (3).lnk"));
        assert_eq!(std::fs::read(&first).unwrap(), b"text");
        std::fs::remove_dir_all(dir).unwrap();
    }
}
