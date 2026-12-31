//! ModernCore, an optional plugin that draws the game with Direct3D 11. It is
//! loaded from the folder of the launcher: nothing is added to the one of the
//! game.

use std::ffi::c_void;
use std::path::{Path, PathBuf};
use std::rc::Rc;

use log::{info, warn};
use windows_sys::Win32::Foundation::{FreeLibrary, HMODULE};
use windows_sys::Win32::System::LibraryLoader::{
    GetProcAddress, LoadLibraryExW, LOAD_LIBRARY_SEARCH_SYSTEM32,
};

use crate::errors::*;
use crate::files::{self, ClientFiles};
use crate::{github, with_ui, MainWindow, Notice, Ui};

const FILE_NAME: &str = "ModernCore.asi";
const SETTINGS_NAME: &str = "ModernCore.ini";
/// The ones it had up to the version 0.2.0 of the launcher.
const OLD_FILE_NAME: &str = "ModernRender.asi";
const OLD_SETTINGS_NAME: &str = "ModernRender.ini";
/// How the files of the plugins that do the same start. Two of them cannot be
/// loaded in the same game.
const SAME_KIND: [&str; 2] = ["modernrender", "moderncore"];
/// Folders of the game from where the plugins are loaded.
const PLUGIN_FOLDERS: [&str; 3] = ["", "scripts", "plugins"];

enum Failure {
    /// The graphics card, its driver or Windows are too old.
    Unsupported,
    Download(LauncherError),
}

pub fn connect(window: &MainWindow, ui: &Rc<Ui>) {
    let handler = ui.clone();
    window.on_toggle_dx11(move || handler.toggle_dx11());
}

/// The folder of the plugin, which had another name in the version 0.2.0: what
/// was there still works, so nobody has to turn the option on again.
fn folder(data_dir: &Path) -> PathBuf {
    let files = ClientFiles::new(data_dir);
    let (dir, old) = (files.dx11(), files.old_dx11());
    if old.is_dir() && !dir.exists() {
        let moved = std::fs::rename(&old, &dir)
            .and_then(|()| std::fs::rename(dir.join(OLD_FILE_NAME), dir.join(FILE_NAME)));
        if let Err(error) = moved {
            warn!("Could not move {}: {error}", old.display());
        }
    }
    dir
}

/// The settings that the user had with the previous name of the plugin.
fn bring_settings(dir: &Path) {
    let (old, new) = (dir.join(OLD_SETTINGS_NAME), dir.join(SETTINGS_NAME));
    if !old.is_file() || new.exists() {
        return;
    }
    let result = std::fs::read_to_string(&old).and_then(|settings| {
        let settings = settings
            .replace("ModernRender", "ModernCore")
            .replace("ChatCommand=mr\r\n", "ChatCommand=mc\r\n")
            .replace("/mr", "/mc");
        std::fs::write(&new, settings)?;
        std::fs::remove_file(&old)
    });
    if let Err(error) = result {
        warn!("Could not bring the settings of the plugin: {error}");
    }
}

/// The plugin to load in the game of that folder, once checked.
pub fn plugin(data_dir: &Path, game_dir: &Path, sha256: &str) -> Option<PathBuf> {
    if has_own_copy(game_dir) {
        info!("The game already has a plugin for Direct3D 11");
        return None;
    }
    let file = folder(data_dir).join(FILE_NAME);
    if files::sha256_of(&file).is_ok_and(|found| found == sha256) {
        return Some(file);
    }
    warn!("Starting without {FILE_NAME}: it is missing or damaged");
    None
}

fn has_own_copy(game_dir: &Path) -> bool {
    PLUGIN_FOLDERS.iter().any(|folder| {
        let files = std::fs::read_dir(game_dir.join(folder)).into_iter().flatten().flatten();
        files.map(|file| file.file_name().to_string_lossy().to_lowercase()).any(|name| {
            SAME_KIND.iter().any(|start| name.starts_with(start))
                && Path::new(&name).extension() == Some("asi".as_ref())
        })
    })
}

/// Downloads the last version, unless it is already there. Returns its SHA-256.
fn install(data_dir: &Path, current: &str) -> std::result::Result<String, Failure> {
    if !is_supported() {
        return Err(Failure::Unsupported);
    }
    let dir = folder(data_dir);
    let file = dir.join(FILE_NAME);
    let is_there = |sha256: &str| files::sha256_of(&file).is_ok_and(|found| found == sha256);
    let download = || {
        let release = github::latest(github::DX11)?;
        let asset = release
            .as_ref()
            .and_then(|release| release.asset(|name| name.eq_ignore_ascii_case(FILE_NAME)));
        let Some((asset, sha256)) = asset.and_then(|asset| Some((asset, asset.sha256()?))) else {
            return Err(LauncherError::NotFound(FILE_NAME.to_string()));
        };
        if !is_there(sha256) {
            asset.download(github::DX11, &file, &|_| ())?;
        }
        bring_settings(&dir);
        Ok(sha256.to_string())
    };
    download().or_else(|error| {
        // Without connection, the one that was already checked is good.
        if is_there(current) {
            warn!("Could not look for a new {FILE_NAME}: {error}");
            return Ok(current.to_string());
        }
        Err(Failure::Download(error))
    })
}

/// Whether the plugin can draw with this computer. Otherwise it would only
/// leave the game as it is.
fn is_supported() -> bool {
    // It compiles the effects of the game with this one.
    let compiler = Library::open(windows_sys::core::w!("d3dcompiler_47.dll"));
    compiler.is_some() && has_direct3d_11().unwrap_or(false)
}

fn has_direct3d_11() -> Option<bool> {
    type CreateDevice = unsafe extern "system" fn(
        adapter: *mut c_void,
        driver_type: i32,
        software: HMODULE,
        flags: u32,
        levels: *const u32,
        level_count: u32,
        sdk_version: u32,
        device: *mut *mut c_void,
        level: *mut u32,
        context: *mut *mut c_void,
    ) -> i32;
    const DRIVER_TYPE_HARDWARE: i32 = 1;
    const FEATURE_LEVEL_11_0: u32 = 0xb000;
    const SDK_VERSION: u32 = 7;

    let library = Library::open(windows_sys::core::w!("d3d11.dll"))?;
    // SAFETY: the library stays open until the end, and that is the documented
    // signature of the function. It creates nothing when both of its outputs
    // are null, and only tells whether it could.
    let result = unsafe {
        let function = GetProcAddress(library.0, windows_sys::core::s!("D3D11CreateDevice"))?;
        let create =
            std::mem::transmute::<unsafe extern "system" fn() -> isize, CreateDevice>(function);
        create(
            std::ptr::null_mut(),
            DRIVER_TYPE_HARDWARE,
            std::ptr::null_mut(),
            0,
            &FEATURE_LEVEL_11_0,
            1,
            SDK_VERSION,
            std::ptr::null_mut(),
            std::ptr::null_mut(),
            std::ptr::null_mut(),
        )
    };
    Some(result >= 0)
}

/// A library of Windows, closed once it is not needed.
struct Library(HMODULE);

impl Library {
    fn open(name: windows_sys::core::PCWSTR) -> Option<Self> {
        // SAFETY: the names are constants that end in zero. Only the folder of
        // Windows is searched.
        let library =
            unsafe { LoadLibraryExW(name, std::ptr::null_mut(), LOAD_LIBRARY_SEARCH_SYSTEM32) };
        (!library.is_null()).then_some(Self(library))
    }
}

impl Drop for Library {
    fn drop(&mut self) {
        // SAFETY: only made with open libraries, and closed only here.
        unsafe { FreeLibrary(self.0) };
    }
}

impl Ui {
    fn toggle_dx11(&self) {
        let Some(window) = self.window.upgrade() else { return };
        if window.get_dx11_busy() {
            return;
        }
        if window.get_dx11() {
            self.state.borrow_mut().store.data.dx11 = false;
            window.set_dx11(false);
            self.save_later();
            return self.show_toast(Notice::Done, |texts| texts.done_dx11_off);
        }
        // The file is in use while the game is open.
        if self.blocked_by_game() {
            return;
        }
        let (dir, current) = {
            let state = self.state.borrow();
            (state.store.dir.clone(), state.store.data.dx11_sha256.clone())
        };
        window.set_dx11_busy(true);
        std::thread::spawn(move || {
            let result = install(&dir, &current);
            with_ui(move |ui| ui.dx11_installed(result));
        });
    }

    fn dx11_installed(&self, result: std::result::Result<String, Failure>) {
        let Some(window) = self.window.upgrade() else { return };
        window.set_dx11_busy(false);
        match result {
            Ok(sha256) => {
                {
                    let data = &mut self.state.borrow_mut().store.data;
                    data.dx11 = true;
                    data.dx11_sha256 = sha256;
                }
                window.set_dx11(true);
                self.save_later();
                self.show_toast(Notice::Done, |texts| texts.done_dx11_on);
            }
            Err(Failure::Unsupported) => {
                self.show_toast(Notice::Warning, |texts| texts.error_dx11_unsupported);
            }
            Err(Failure::Download(error)) => {
                warn!("Could not get {FILE_NAME}: {error}");
                self.show_toast(Notice::Warning, |texts| texts.error_dx11_download);
            }
        }
    }

    /// Its file may have been deleted.
    pub fn show_dx11(&self, window: &MainWindow) {
        let state = self.state.borrow();
        let file = folder(&state.store.dir).join(FILE_NAME);
        window.set_dx11(state.store.data.dx11 && file.is_file());
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn only_loads_the_checked_plugin() {
        let root = std::env::temp_dir().join(format!("omp-launcher-dx11-{}", std::process::id()));
        let game = root.join("game");
        let dir = ClientFiles::new(&root).dx11();
        std::fs::create_dir_all(&dir).unwrap();
        std::fs::create_dir_all(game.join("scripts")).unwrap();
        let sha256 = "ba7816bf8f01cfea414140de5dae2223b00361a396177a9cb410ff61f20015ad";
        assert_eq!(plugin(&root, &game, sha256), None);
        std::fs::write(dir.join(FILE_NAME), "abc").unwrap();
        assert_eq!(plugin(&root, &game, sha256), Some(dir.join(FILE_NAME)));
        assert_eq!(plugin(&root, &game, ""), None);
        std::fs::write(dir.join(FILE_NAME), "abd").unwrap();
        assert_eq!(plugin(&root, &game, sha256), None);

        // The one that the user already has goes first.
        std::fs::write(dir.join(FILE_NAME), "abc").unwrap();
        std::fs::write(game.join(SETTINGS_NAME), "").unwrap();
        assert!(plugin(&root, &game, sha256).is_some());
        std::fs::write(game.join("scripts").join("ModernCore(1).ASI"), "").unwrap();
        assert_eq!(plugin(&root, &game, sha256), None);
        std::fs::remove_dir_all(root).unwrap();
    }

    #[test]
    fn keeps_what_had_the_previous_name() {
        let root = std::env::temp_dir().join(format!("omp-launcher-old-{}", std::process::id()));
        let game = root.join("game");
        let old = ClientFiles::new(&root).old_dx11();
        std::fs::create_dir_all(old.join("cache")).unwrap();
        std::fs::create_dir_all(&game).unwrap();
        std::fs::write(old.join(OLD_FILE_NAME), "abc").unwrap();
        let settings = "\u{feff}; ModernRender (/mr)\r\n[ModernRender]\r\nVSync=1\r\n\
                        ChatCommand=mr\r\nLanguage=en\r\n";
        std::fs::write(old.join(OLD_SETTINGS_NAME), settings).unwrap();

        let sha256 = "ba7816bf8f01cfea414140de5dae2223b00361a396177a9cb410ff61f20015ad";
        let dir = ClientFiles::new(&root).dx11();
        assert_eq!(plugin(&root, &game, sha256), Some(dir.join(FILE_NAME)));
        assert!(!old.exists() && dir.join("cache").is_dir());
        // They are for the version that has the new name.
        assert!(dir.join(OLD_SETTINGS_NAME).is_file());
        bring_settings(&dir);
        let expected = "\u{feff}; ModernCore (/mc)\r\n[ModernCore]\r\nVSync=1\r\n\
                        ChatCommand=mc\r\nLanguage=en\r\n";
        assert_eq!(std::fs::read_to_string(dir.join(SETTINGS_NAME)).unwrap(), expected);
        assert!(!dir.join(OLD_SETTINGS_NAME).exists());
        // The new ones are not replaced.
        std::fs::write(dir.join(OLD_SETTINGS_NAME), "old").unwrap();
        bring_settings(&dir);
        assert_eq!(std::fs::read_to_string(dir.join(SETTINGS_NAME)).unwrap(), expected);
        std::fs::remove_dir_all(root).unwrap();
    }

    #[test]
    fn looks_for_direct3d_11_without_failing() {
        // The answer depends on the computer.
        info!("Direct3D 11: {:?}", has_direct3d_11());
        assert!(Library::open(windows_sys::core::w!("omp-launcher-none.dll")).is_none());
    }
}
