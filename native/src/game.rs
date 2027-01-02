//! Starts GTA San Andreas connected to a server.

use std::borrow::Cow;
use std::ffi::OsString;
use std::fs::File;
use std::io::{Read, Seek, SeekFrom};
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
use crate::{camera, client_texts, inject, omp_client, pause_menu, screenshots};

/// Compatibility settings of Windows for the programs that are opened.
const COMPATIBILITY_VARIABLE: &str = "__COMPAT_LAYER";
const MODEL_CACHE_VALUE: &str = "model_cache";
const MAX_MODEL_CACHE_LEN: usize = 240;

/// Waits, for a second at most, while the game still has to open its main menu.
/// That is the last thing that SA-MP changes when it starts the game.
#[rustfmt::skip]
const WAIT_FOR_SAMP: [u8; 31] = [
    0xbe, 0xc8, 0x00, 0x00, 0x00,             // mov esi, 200
    0x80, 0x3d, 0x7b, 0x67, 0xba, 0x00, 0x00, // again: cmp byte [0xba677b], 0
    0x0f, 0x84, 0x80, 0x00, 0x00, 0x00,       // je 0x590aaf, the end of the function
    0x6a, 0x05,                               // push 5
    0xff, 0x15, 0xc4, 0x80, 0x85, 0x00,       // call [Sleep]
    0x4e,                                     // dec esi
    0x75, 0xe8,                               // jne again
    0xeb, 0x73,                               // jmp 0x590aaf
];

/// Takes out of the loading screen of the game what draws it and waits for it.
/// Each change works on its own. What ends the screen has to stay: the game
/// waits for that, and SA-MP does not start without a frame drawn there.
const NO_LOADING_SCREEN: [Patch; 6] = [
    // The fade in returns right away.
    Patch { address: 0x590860, original: &[0x51, 0x56], replacement: Cow::Borrowed(&[0xc3]) },
    // The wait before loading: one frame instead of 200,
    Patch {
        address: 0x5909aa,
        original: &[0xbe, 0xc8, 0x00, 0x00, 0x00],
        replacement: Cow::Borrowed(&[0xbe, 0x01, 0x00, 0x00, 0x00]),
    },
    // with nothing in it (jumps to 0x590a00),
    Patch {
        address: 0x5909de,
        original: &[0xe8, 0x7d, 0xf5, 0xff, 0xff],
        replacement: Cow::Borrowed(&[0xeb, 0x20]),
    },
    // and, instead of the 50 of its fade out, only until SA-MP starts the game.
    // Without that time the main menu of the game can open first. SA-MP closes
    // it, but not its pause: the game would be left black, and paused.
    Patch {
        address: 0x590a1d,
        original: &[
            0xbe, 0x32, 0x00, 0x00, 0x00, 0x85, 0xf6, 0x89, 0x74, 0x24, 0x04, 0xdb, 0x44, 0x24,
            0x04, 0x7d, 0x06, 0xd8, 0x05, 0x54, 0x8c, 0x85, 0x00, 0xd8, 0x0d, 0x80, 0x8c, 0x85,
            0x00, 0xe8, 0x01,
        ],
        replacement: Cow::Borrowed(&WAIT_FOR_SAMP),
    },
    // The one that draws it each time the bar moves returns right away too.
    Patch {
        address: 0x590570,
        original: &[0xa1, 0x3c, 0x70, 0xc1, 0x00, 0x50],
        replacement: Cow::Borrowed(&[0xc3]),
    },
    // The one that changes the image, and frees them all at the end, jumps over
    // its fading (to 0x590c9e).
    Patch {
        address: 0x590acc,
        original: &[0xc6, 0x05, 0x1c, 0xb3, 0xba, 0x00, 0x01],
        replacement: Cow::Borrowed(&[0xe9, 0xcd, 0x01, 0x00, 0x00]),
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
    /// Start without the loading screen of the game.
    pub skip_loading: bool,
    /// Two more of each screenshot: see `screenshots.rs`.
    pub extra_shots: bool,
    /// The pause menu with only what is used in SA-MP.
    pub pause_menu: bool,
    pub camera: camera::Options,
    /// Of the messages that the client writes in the chat, and of that menu.
    pub language: Language,
}

pub fn has_game(dir: &Path) -> bool {
    dir.join(GTA_SA_EXECUTABLE).is_file()
}

pub fn has_samp(dir: &Path) -> bool {
    dir.join(SAMP_DLL).is_file()
}

/// The executable that is used to play with the game of that folder.
pub fn executable(dir: &Path, custom_exe: &str) -> PathBuf {
    dir.join(if custom_exe.is_empty() { GTA_SA_EXECUTABLE } else { custom_exe })
}

/// Tells whether SA-MP cannot work with the executable of that folder. Only
/// when it is certain: some are packed, and only show their code once open.
pub fn has_wrong_exe(dir: &Path, custom_exe: &str) -> bool {
    let exe = File::open(executable(dir, custom_exe)).ok();
    exe.and_then(|mut exe| is_wrong_exe(&mut exe)).unwrap_or(false)
}

/// `None` when it cannot be known.
fn is_wrong_exe(exe: &mut (impl Read + Seek)) -> Option<bool> {
    // What samp.dll itself looks at: 0x89 in the 1.0 US, 0xc8 in the 1.0 EU.
    const VERSION_ADDRESS: u32 = 0x747483 - 0x400000;
    // Protections of the original disc and of Steam, which encrypt the code.
    const PROTECTIONS: [&[u8]; 2] = [b".securom", b".bind\0\0\0"];
    const SAMPLE_LEN: usize = 0x10000;

    let mut header = Vec::new();
    exe.take(4096).read_to_end(&mut header).ok()?;
    let read = |at: usize| {
        let bytes = header.get(at..at.checked_add(4)?)?;
        Some(u32::from_le_bytes(bytes.try_into().ok()?))
    };
    let pe = read(0x3c)? as usize;
    if !header.starts_with(b"MZ") || read(pe)? != 0x4550 {
        return None;
    }
    let count = read(pe + 6)? as usize & 0xffff;
    let table = pe + 24 + (read(pe + 20)? as usize & 0xffff);
    let sections = header.get(table..)?.chunks_exact(40).take(count);
    if sections.clone().any(|section| PROTECTIONS.contains(&&section[..8])) {
        return Some(true);
    }

    let code = (0..count.min(sections.len())).map(|i| table + i * 40).find_map(|section| {
        let (start, len) = (read(section + 12)?, read(section + 16)?);
        let offset = VERSION_ADDRESS.checked_sub(start).filter(|offset| *offset < len)?;
        Some((u64::from(read(section + 20)?), offset))
    });
    let (code, offset) = code?;
    let mut version = [0];
    exe.seek(SeekFrom::Start(code + u64::from(offset))).ok()?;
    exe.read_exact(&mut version).ok()?;
    if matches!(version[0], 0x89 | 0xc8) {
        return Some(false);
    }
    // Real code has many zeros (1 of 10 in this game), and packed code almost
    // none (1 of 256).
    let mut sample = Vec::new();
    exe.seek(SeekFrom::Start(code)).ok()?;
    exe.take(SAMPLE_LEN as u64).read_to_end(&mut sample).ok()?;
    let zeros = sample.iter().filter(|byte| **byte == 0).count();
    let is_readable = sample.len() == SAMPLE_LEN && (3..50).contains(&(zeros * 100 / SAMPLE_LEN));
    is_readable.then_some(true)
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
    let exe = executable(&launch.game_dir, &launch.custom_exe);
    if !exe.is_file() {
        return Err(LauncherError::NotFound(exe_name.to_string()));
    }

    if has_wrong_exe(&launch.game_dir, &launch.custom_exe) {
        warn!("SA-MP does not work with this {exe_name}: it needs the 1.0 US one, unprotected");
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
            let dll = dll.to_string_lossy();
            Some(omp_client::prepare(&dll, launch.skip_loading, launch.language))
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
    if has_moderncore(&launch.game_dir) {
        command.env(
            COMPATIBILITY_VARIABLE,
            with_real_screen_size(std::env::var_os(COMPATIBILITY_VARIABLE)),
        );
    }

    info!("Opening {} with {SAMP_DLL}", exe.display());
    let mut reconnects = launch.pause_menu && omp.as_deref().is_some_and(omp_client::is_patched);
    let mut game = inject::start(&mut command, &samp, |game, is_running| {
        // Some executables unpack themselves when they start.
        if !is_running && !is_unpacked(game) {
            return false;
        }
        reconnects = prepare(game, launch, reconnects);
        true
    })?;
    info!("{SAMP_DLL} is loaded in the process {}", game.id());
    if let Some(omp) = omp {
        inject::inject(&mut game, &omp)?;
        info!("{OMP_CLIENT_DLL} is loaded");
    }
    if reconnects {
        if let Err(error) = pause_menu::connect(&game) {
            warn!("The pause menu will not reconnect: {error}");
        }
    }
    info!("Game started");
    Ok(game)
}

/// The code of the game is already in its memory.
fn is_unpacked(game: &Child) -> bool {
    /// Where the game draws its first loading screen.
    const KNOWN: (usize, [u8; 5]) = (0x5909aa, [0xbe, 0xc8, 0x00, 0x00, 0x00]);
    inject::read(game, KNOWN.0).is_ok_and(|code: [u8; 5]| code == KNOWN.1)
}

/// Makes every change of the launcher in the game and in its SA-MP. The game can
/// be played without any of them. All of them go before `omp-client.dll`, which
/// looks for some of the texts and makes its own copy of the menus. Returns if the
/// menu is ready to reconnect with it.
fn prepare(game: &Child, launch: &Launch, reconnects: bool) -> bool {
    if launch.skip_loading {
        for patch in &NO_LOADING_SCREEN {
            if let Err(error) = inject::apply(game, patch) {
                warn!("Could not skip all the loading screen: {error}");
            }
        }
    }
    if let Err(error) = camera::apply(game, &launch.camera) {
        warn!("Could not change the cameras: {error}");
    }
    if let Err(error) = client_texts::translate_samp(game, launch.language) {
        warn!("Could not translate the messages of {SAMP_DLL}: {error}");
    }
    if let Err(error) = screenshots::start(game, launch.extra_shots, launch.language) {
        warn!("The screenshots will stop the game for a moment: {error}");
    }
    if !launch.pause_menu {
        return false;
    }
    match pause_menu::apply(game, reconnects, launch.language) {
        Ok(()) => reconnects,
        Err(error) => {
            warn!("Could not change the pause menu: {error}");
            false
        }
    }
}

/// ModernCore is in one of the folders of the game where plugins are loaded.
/// Each version of its file has a different end in the name.
fn has_moderncore(game_dir: &Path) -> bool {
    ["", "scripts", "plugins"].iter().any(|folder| {
        let files = std::fs::read_dir(game_dir.join(folder)).into_iter().flatten().flatten();
        files
            .map(|file| file.file_name().to_string_lossy().to_lowercase())
            .any(|name| name.starts_with("moderncore") && name.ends_with(".asi"))
    })
}

/// That mod closes the game when Windows scales the screen, unless the game is
/// told the real size of it. This only lasts while the game is open, and what
/// the user chose in the properties of the game is kept.
fn with_real_screen_size(current: Option<OsString>) -> OsString {
    let mut settings = current.unwrap_or_default();
    if !settings.is_empty() {
        settings.push(" ");
    }
    settings.push("HIGHDPIAWARE");
    settings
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
    Some(documents.join(USER_FILES_DIR).join("SAMP").join("cache"))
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

/// The game goes back to its own folder: see `ensure_model_cache`.
pub fn reset_model_cache() -> std::io::Result<()> {
    let key =
        RegKey::predef(HKEY_CURRENT_USER).open_subkey_with_flags(SAMP_REGISTRY_KEY, KEY_WRITE)?;
    key.delete_value(MODEL_CACHE_VALUE)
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

    /// The start of a gta_sa.exe, with that name for its last section.
    fn exe(section: &[u8; 8], version: u8, code: impl Fn(usize) -> u8) -> Vec<u8> {
        const CODE: usize = 0x1000;
        let mut data = vec![0; CODE];
        data[..2].copy_from_slice(b"MZ");
        let mut write = |at: usize, value: u32| {
            data[at..at + 4].copy_from_slice(&value.to_le_bytes());
        };
        write(0x3c, 64);
        write(64, 0x4550);
        write(64 + 6, 2);
        write(64 + 20, 224);
        // Where it goes in memory, its size, and where it is in the file.
        write(64 + 248 + 12, 0x1000);
        write(64 + 248 + 16, 0x456000);
        write(64 + 248 + 20, CODE as u32);
        data[64 + 288..64 + 296].copy_from_slice(section);
        data.extend((0..0x456000).map(code));
        data[CODE + 0x347483 - 0x1000] = version;
        data
    }

    /// A wrong number there would send the game to the middle of an instruction.
    #[test]
    fn waits_for_samp_and_goes_on() {
        const START: usize = 0x590a1d;
        const END: usize = 0x590aaf;
        let code = &WAIT_FOR_SAMP;
        let far = i32::from_le_bytes(code[14..18].try_into().unwrap());
        assert_eq!(START + 18 + far as usize, END);
        assert_eq!(START + 31 + code[30] as usize, END);
        assert_eq!((29 + code[28] as i8 as isize) as usize, 5);

        for patch in &NO_LOADING_SCREEN {
            assert!(patch.replacement.len() <= patch.original.len());
        }
    }

    #[test]
    fn finds_moderncore() {
        let dir = std::env::temp_dir().join(format!("omp-launcher-core-{}", std::process::id()));
        std::fs::create_dir_all(dir.join("scripts")).unwrap();
        std::fs::write(dir.join("ModernCore.ini"), "").unwrap();
        assert!(!has_moderncore(&dir));
        let plugin = dir.join("scripts").join("ModernCore(tg @softik_inquisitor).ASI");
        std::fs::write(plugin, "").unwrap();
        assert!(has_moderncore(&dir));
        std::fs::remove_dir_all(&dir).unwrap();
        assert!(!has_moderncore(&dir));
        assert_eq!(with_real_screen_size(None), "HIGHDPIAWARE");
        assert_eq!(with_real_screen_size(Some("WIN7RTM".into())), "WIN7RTM HIGHDPIAWARE");
    }

    #[test]
    fn warns_only_about_games_that_cannot_work() {
        let check = |data: Vec<u8>| is_wrong_exe(&mut std::io::Cursor::new(data));
        let real = |i: usize| if i.is_multiple_of(10) { 0 } else { 0x8b };
        let packed = |i: usize| (i % 256) as u8;
        let hoodlum = b".HOODLUM";
        assert_eq!(check(exe(hoodlum, 0x89, real)), Some(false));
        assert_eq!(check(exe(hoodlum, 0xc8, real)), Some(false));
        // Another version, the original disc, and Steam.
        assert_eq!(check(exe(hoodlum, 0x8b, real)), Some(true));
        assert_eq!(check(exe(b".securom", 0x16, packed)), Some(true));
        assert_eq!(check(exe(b".bind\0\0\0", 0x16, packed)), Some(true));
        // Nobody knows what is inside of these.
        assert_eq!(check(exe(hoodlum, 0x16, packed)), None);
        assert_eq!(check(exe(hoodlum, 0, |_| 0)), None);
        let short = exe(hoodlum, 0x8b, real);
        for len in [0, 2, 0x40, 0x200, 0x1000, 0x8000] {
            assert_eq!(check(short[..len].to_vec()), None, "{len}");
        }
        let mut broken = short;
        broken[0x3c..0x40].fill(0xff);
        assert_eq!(check(broken), None);
    }

    /// `GTA_EXES`: game folders of this computer that have to be `GTA_WRONG`.
    #[test]
    #[ignore]
    fn checks_real_games() {
        let wrong = std::env::var("GTA_WRONG").is_ok();
        for dir in std::env::var("GTA_EXES").unwrap().split(';') {
            assert_eq!(has_wrong_exe(Path::new(dir), ""), wrong, "{dir}");
        }
    }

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
