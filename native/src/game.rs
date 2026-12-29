//! Starts GTA San Andreas connected to a server.

use std::net::Ipv4Addr;
use std::path::{Path, PathBuf};
use std::process::{Child, Command, Stdio};

use log::{info, warn};
use windows_sys::Win32::System::Threading::{GetCurrentProcess, SetProcessWorkingSetSize};
use winreg::enums::*;
use winreg::RegKey;

use crate::constants::*;
use crate::errors::*;
use crate::files::ClientFiles;
use crate::inject::Patch;
use crate::texts::Language;
use crate::{inject, omp_client};

const MODEL_CACHE_VALUE: &str = "model_cache";
const MAX_MODEL_CACHE_LEN: usize = 240;

/// Takes out of the loading screen of the game what draws it and waits for it.
/// Each change works on its own. What ends the screen has to stay: the game
/// waits for that, and SA-MP does not start without a frame drawn there.
const NO_LOADING_SCREEN: [Patch; 6] = [
    // The fade in returns right away.
    Patch { address: 0x590860, original: &[0x51, 0x56], replacement: &[0xc3] },
    // The wait before loading: one frame instead of 200,
    Patch {
        address: 0x5909aa,
        original: &[0xbe, 0xc8, 0x00, 0x00, 0x00],
        replacement: &[0xbe, 0x01, 0x00, 0x00, 0x00],
    },
    // with nothing in it (jumps to 0x590a00),
    Patch {
        address: 0x5909de,
        original: &[0xe8, 0x7d, 0xf5, 0xff, 0xff],
        replacement: &[0xeb, 0x20],
    },
    // and without the 50 of its fade out (jumps to 0x590aaf).
    Patch {
        address: 0x590a1d,
        original: &[0xbe, 0x32, 0x00, 0x00, 0x00],
        replacement: &[0xe9, 0x8d, 0x00, 0x00, 0x00],
    },
    // The one that draws it each time the bar moves returns right away too.
    Patch {
        address: 0x590570,
        original: &[0xa1, 0x3c, 0x70, 0xc1, 0x00, 0x50],
        replacement: &[0xc3],
    },
    // The one that changes the image, and frees them all at the end, jumps over
    // its fading (to 0x590c9e).
    Patch {
        address: 0x590acc,
        original: &[0xc6, 0x05, 0x1c, 0xb3, 0xba, 0x00, 0x01],
        replacement: &[0xe9, 0xcd, 0x01, 0x00, 0x00],
    },
];

pub struct Launch {
    pub nickname: String,
    pub password: String,
    pub ip: Ipv4Addr,
    pub port: u16,
    pub game_dir: PathBuf,
    /// Executable to use instead of gta_sa.exe, if any.
    pub custom_exe: String,
    pub data_dir: PathBuf,
    /// Load the open.mp plugin too.
    pub omp_client: bool,
    /// Of the texts that the plugin adds to the game.
    pub language: Language,
    /// Start without the loading screen of the game.
    pub skip_loading: bool,
}

pub fn has_game(dir: &Path) -> bool {
    dir.join(GTA_SA_EXECUTABLE).is_file()
}

pub fn has_samp(dir: &Path) -> bool {
    dir.join(SAMP_DLL).is_file()
}

/// The nickname goes in the command line of the game, which has no quoting.
pub fn is_valid_nickname(name: &str) -> bool {
    !name.is_empty() && !name.contains(|c: char| c.is_whitespace() || c.is_control() || c == '"')
}

/// Blocks until SA-MP is loaded in the game. `progress` receives how much of a
/// download is done, from 0 to 1.
pub fn launch(launch: &Launch, progress: &dyn Fn(f32)) -> Result<Child> {
    let exe_name =
        if launch.custom_exe.is_empty() { GTA_SA_EXECUTABLE } else { &launch.custom_exe };
    if Path::new(exe_name).components().count() != 1 {
        return Err(LauncherError::InvalidInput("Invalid game executable name".to_string()));
    }
    let exe = launch.game_dir.join(exe_name);
    if !exe.is_file() {
        return Err(LauncherError::NotFound(exe_name.to_string()));
    }

    let samp = launch.game_dir.join(SAMP_DLL);
    if !samp.is_file() {
        return Err(LauncherError::NotFound(SAMP_DLL.to_string()));
    }
    let files = ClientFiles::new(&launch.data_dir);
    // The game works without this plugin, so its download never blocks it.
    let omp = match launch.omp_client.then(|| files.omp_client(progress)) {
        None => None,
        Some(Ok(dll)) => {
            Some(omp_client::prepare(&dll.to_string_lossy(), launch.language, launch.skip_loading))
        }
        Some(Err(error)) => {
            warn!("Starting without {OMP_CLIENT_DLL}: {error}");
            None
        }
    };
    if let Err(error) = ensure_model_cache() {
        warn!("Could not set the SA-MP model cache folder: {error}");
    }

    let mut command = Command::new(exe.canonicalize()?);
    command
        .stdin(Stdio::null())
        .stdout(Stdio::null())
        .stderr(Stdio::null())
        .current_dir(&launch.game_dir)
        .args(["-c", "-n", &launch.nickname])
        .args(["-h", &launch.ip.to_string()])
        .args(["-p", &launch.port.to_string()]);
    if !launch.password.is_empty() {
        command.args(["-z", &launch.password]);
    }
    let mut game = command.spawn().map_err(|error| match error.raw_os_error() {
        Some(ERROR_ELEVATION_REQUIRED | ERROR_ACCESS_DENIED) => {
            LauncherError::AccessDenied("Unable to open game process".to_string())
        }
        _ => LauncherError::Process(format!("Failed to start the game: {error}")),
    })?;

    inject::inject(&mut game, &samp)?;
    if launch.skip_loading {
        for patch in &NO_LOADING_SCREEN {
            if let Err(error) = inject::apply(&game, patch) {
                warn!("Could not skip all the loading screen: {error}");
            }
        }
    }
    if let Some(omp) = omp {
        inject::inject(&mut game, &omp)?;
    }
    info!("Game started");
    Ok(game)
}

/// Gives back to Windows the memory that the launcher does not need while the
/// user plays. What it uses again comes back by itself.
pub fn release_memory() {
    // SAFETY: the handle of the current process is always valid, and these
    // sizes are the documented way to empty its working set.
    unsafe { SetProcessWorkingSetSize(GetCurrentProcess(), usize::MAX, usize::MAX) };
}

/// Game folder and nickname that SA-MP itself remembers.
pub fn samp_settings() -> (Option<PathBuf>, String) {
    let Ok(key) = RegKey::predef(HKEY_CURRENT_USER).open_subkey(SAMP_REGISTRY_KEY) else {
        return (None, String::new());
    };
    let dir = key
        .get_value::<String, _>("gta_sa_exe")
        .ok()
        .and_then(|exe| Path::new(&exe).parent().map(Path::to_owned))
        .filter(|dir| has_game(dir));
    (dir, key.get_value("PlayerName").unwrap_or_default())
}

fn default_model_cache() -> Option<PathBuf> {
    let documents = dirs_next::document_dir()?;
    Some(documents.join("GTA San Andreas User Files").join("SAMP").join("cache"))
}

/// Where SA-MP keeps the models that servers send.
pub fn model_cache() -> Option<String> {
    let saved = RegKey::predef(HKEY_CURRENT_USER)
        .open_subkey(SAMP_REGISTRY_KEY)
        .and_then(|key| key.get_value::<String, _>(MODEL_CACHE_VALUE));
    saved.ok().or_else(|| Some(default_model_cache()?.to_string_lossy().into_owned()))
}

pub fn set_model_cache(folder: &str) -> Result<String> {
    let folder = folder.trim().replace('/', "\\");
    if folder.contains(char::is_control) || !Path::new(&folder).is_absolute() {
        return Err(LauncherError::InvalidInput("Not a full path".to_string()));
    }
    // samp.dll copies it into a fixed-size buffer and appends "\\local".
    if folder.len() > MAX_MODEL_CACHE_LEN {
        return Err(LauncherError::InvalidInput("Path too long".to_string()));
    }
    let (key, _) = RegKey::predef(HKEY_CURRENT_USER).create_subkey(SAMP_REGISTRY_KEY)?;
    key.set_value(MODEL_CACHE_VALUE, &folder)?;
    Ok(folder)
}

/// SA-MP does not work well without this value.
fn ensure_model_cache() -> std::io::Result<()> {
    let (key, _) = RegKey::predef(HKEY_CURRENT_USER).create_subkey(SAMP_REGISTRY_KEY)?;
    if key.get_value::<String, _>(MODEL_CACHE_VALUE).is_ok() {
        return Ok(());
    }
    let folder = default_model_cache().ok_or(std::io::ErrorKind::NotFound)?;
    key.set_value(MODEL_CACHE_VALUE, &folder.as_os_str())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn rejects_nicknames_that_would_add_arguments() {
        for name in ["Carl_Johnson", "[TAG]Player", "a.b$c@d=e(f)"] {
            assert!(is_valid_nickname(name), "{name}");
        }
        for name in ["", "a -z b", "a\tb", "a\"b"] {
            assert!(!is_valid_nickname(name), "{name}");
        }
    }
}
