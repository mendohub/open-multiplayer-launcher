//! Looks for what can make the game fail, tells why it closed the last time,
//! and writes a report to share when asking for help.

use std::path::{Path, PathBuf};
use std::rc::Rc;
use std::thread::JoinHandle;
use std::time::Duration;

use log::{info, warn};
use slint::{ComponentHandle, SharedString};
use windows_sys::Win32::System::LibraryLoader::{GetModuleHandleW, GetProcAddress};
use windows_sys::Win32::System::SystemInformation::{GlobalMemoryStatusEx, MEMORYSTATUSEX};
use windows_sys::Win32::UI::Shell::ShellExecuteW;
use windows_sys::Win32::UI::WindowsAndMessaging::SW_SHOWNORMAL;
use winreg::enums::*;
use winreg::RegKey;

use crate::constants::*;
use crate::files::ClientFiles;
use crate::packages::{self, Installed};
use crate::running::{Closed, FIRST_ERROR_CODE};
use crate::texts::{self, Language};
use crate::{
    components, game, logger, profiles, samp, store, with_ui, App, CheckLevel, CheckRow, Crash,
    Diagnosis, Dialog, MainWindow, Notice, Texts, Ui, SETTINGS_DIAGNOSIS,
};

/// A game that closes sooner, and without a window, did not get to open.
const OPENING_TIME: Duration = Duration::from_secs(60);
const REPORT_LINES: usize = 120;
/// Of the mods that are named in a line.
const MAX_NAMES: usize = 12;

/// How the last game ended.
#[derive(Clone)]
pub struct LastClose {
    when: String,
    closed: Closed,
    cause: Cause,
}

#[derive(Clone, Debug, PartialEq)]
enum Cause {
    /// The user closed it, as far as it can be known.
    None,
    /// With an error code, which is also what some mods give when leaving.
    Leaving(u32),
    /// It did not get to open.
    Early,
    Unknown,
    /// One of the files that the launcher installed.
    Mod {
        name: String,
        file: String,
    },
    /// Another file of the game folder.
    Own(String),
    Game(String),
    /// Of SA-MP or open.mp.
    Client(String),
    /// Of Windows, or of a driver.
    System(String),
}

impl Cause {
    fn of(closed: &Closed, game_dir: &Path, installed: &[(Installed, bool)]) -> Self {
        let Some(failure) = &closed.failure else {
            let is_early = !closed.had_window && closed.lasted < OPENING_TIME;
            let code = closed.code.filter(|code| *code >= FIRST_ERROR_CODE);
            return match code {
                _ if is_early => Cause::Early,
                Some(code) => Cause::Leaving(code),
                None => Cause::None,
            };
        };
        if failure.was_closing {
            return Cause::None;
        }
        let Some(path) = &failure.file else { return Cause::Unknown };
        let file = path.file_name().unwrap_or_default().to_string_lossy().into_owned();
        if [SAMP_DLL, OMP_CLIENT_DLL].iter().any(|name| name.eq_ignore_ascii_case(&file)) {
            return Cause::Client(file);
        }
        // Windows does not always give the folder.
        let places = ["", "scripts", "plugins"].map(|dir| game_dir.join(dir).join(path));
        let found = places.into_iter().find(|place| place.is_file()).unwrap_or(path.clone());
        let Some(relative) = inside(&found, game_dir) else { return Cause::System(file) };
        if let Some((found, _)) =
            installed.iter().find(|(found, _)| !found.disabled && found.has(&relative))
        {
            return Cause::Mod { name: found.name.clone(), file };
        }
        if file.to_lowercase().ends_with(".exe") {
            return Cause::Game(file);
        }
        Cause::Own(file)
    }

    fn describe(&self, texts: &Texts) -> SharedString {
        match self {
            Cause::None => texts.crash_none.clone(),
            Cause::Leaving(code) => slint::format!("{} 0x{code:08X}", texts.crash_leaving),
            Cause::Early => texts.crash_early.clone(),
            Cause::Unknown => texts.crash_unknown.clone(),
            Cause::Mod { name, .. } => {
                slint::format!("{} {name}. {}", texts.crash_mod, texts.crash_mod_hint)
            }
            Cause::Own(file) => {
                slint::format!("{} {file}. {}", texts.crash_file, texts.crash_file_hint)
            }
            Cause::Game(_) => texts.crash_game.clone(),
            Cause::Client(_) => texts.crash_samp.clone(),
            Cause::System(file) => {
                slint::format!("{} {file}. {}", texts.crash_file, texts.crash_system_hint)
            }
        }
    }

    fn is_failure(&self) -> bool {
        !matches!(self, Cause::None | Cause::Leaving(_))
    }

    fn file(&self) -> &str {
        match self {
            Cause::None | Cause::Leaving(_) | Cause::Early | Cause::Unknown => "",
            Cause::Mod { file, .. }
            | Cause::Own(file)
            | Cause::Game(file)
            | Cause::Client(file)
            | Cause::System(file) => file,
        }
    }
}

/// The path from that folder, with `/`.
fn inside(path: &Path, dir: &Path) -> Option<String> {
    // The one that Windows gives may be written in another way.
    let clean = |path: &Path| {
        let path = path.canonicalize().unwrap_or_else(|_| path.to_path_buf());
        path.to_string_lossy().trim_start_matches(r"\\?\").replace('\\', "/")
    };
    let (path, dir) = (clean(path), clean(dir));
    let dir = format!("{}/", dir.trim_end_matches('/'));
    let start = path.get(..dir.len())?;
    (start.to_lowercase() == dir.to_lowercase()).then(|| path[dir.len()..].to_string())
}

/// What there is to look at, taken from the window.
struct Subject {
    profile: String,
    game_dir: PathBuf,
    custom_exe: String,
    data_dir: PathBuf,
    language: Language,
    /// Like the one of the window: 1 is loaded, and 2 failed.
    list_state: i32,
    last_close: Option<LastClose>,
}

impl Subject {
    fn check(&self, texts: &Texts) -> Vec<CheckRow> {
        let mut rows = Vec::new();
        let mut add = |level, name: &SharedString, detail: SharedString| {
            rows.push(CheckRow { level, name: name.clone(), detail });
        };
        let (good, warning, bad) = (CheckLevel::Good, CheckLevel::Warning, CheckLevel::Bad);
        let dir = &self.game_dir;
        let exe = game::executable(dir, &self.custom_exe);
        let has_game = game::has_game(dir) && exe.is_file();

        if !has_game {
            let name = exe.file_name().unwrap_or_default().to_string_lossy();
            add(bad, &texts.check_game, slint::format!("{} {name}", texts.check_game_missing));
        } else if game::has_wrong_exe(dir, &self.custom_exe) {
            add(bad, &texts.check_game, texts.wrong_exe.clone());
        } else {
            add(good, &texts.check_game, slint::format!("{}: {}", self.profile, dir.display()));
        }

        if has_game {
            let samp = samp::installed(dir);
            let level = match samp {
                samp::Installed::Original(_) => good,
                samp::Installed::No => bad,
                _ => warning,
            };
            add(level, &texts.samp_version, profiles::describe(samp, texts));
            if store::is_writable(dir) {
                add(good, &texts.check_folder, texts.check_folder_fine.clone());
            } else {
                add(warning, &texts.check_folder, texts.error_install_admin.clone());
            }
        }

        let missing = components::missing();
        let names = missing.iter().map(|(name, _)| name.as_str()).collect::<Vec<_>>();
        if missing.is_empty() {
            add(good, &texts.components_title, texts.nothing_missing.clone());
        } else {
            let is_essential = missing.iter().any(|(_, is_essential)| *is_essential);
            let detail = slint::format!("{}: {}", texts.missing, list(&names));
            add(if is_essential { bad } else { warning }, &texts.components_title, detail);
        }

        if has_game {
            let installed = packages::installed(dir);
            let damaged = installed.iter().filter(|(_, is_complete)| !is_complete);
            let damaged: Vec<_> = damaged.map(|(found, _)| found.name.as_str()).collect();
            if damaged.is_empty() {
                let count = installed.len();
                add(good, &texts.mods, slint::format!("{} {count}", texts.check_mods_fine));
            } else {
                let detail = slint::format!("{}: {}", texts.mod_damaged, list(&damaged));
                add(warning, &texts.mods, detail);
            }
            let plugins = own_plugins(dir, &installed);
            if !plugins.is_empty() {
                let names: Vec<_> = plugins.iter().map(String::as_str).collect();
                add(good, &texts.check_plugins, list(&names).into());
            }
        }

        let has_client = ClientFiles::new(&self.data_dir).has_omp_client();
        let client = if has_client { &texts.check_client_fine } else { &texts.check_client_later };
        add(good, &texts.check_client, client.clone());

        match self.list_state {
            1 => add(good, &texts.check_internet, texts.check_internet_fine.clone()),
            2 => add(warning, &texts.check_internet, texts.load_failed.clone()),
            _ => {}
        }

        match &self.last_close {
            None => add(good, &texts.check_close, texts.check_close_none.clone()),
            Some(last) => {
                let level = if last.cause.is_failure() { bad } else { good };
                let lasted = texts::duration(last.closed.lasted.as_secs());
                let detail = slint::format!("{} ({lasted})", last.cause.describe(texts));
                add(level, &texts.check_close, detail);
            }
        }
        rows
    }

    /// Made to be pasted somewhere, so it does not say who the user is.
    fn report(&self, texts: &Texts) -> String {
        let mut lines = vec![
            format!("Open Multiplayer Launcher {} · {}", env!("CARGO_PKG_VERSION"), logger::now()),
            system(),
            format!("Language: {}", self.language.code()),
            String::new(),
        ];
        for row in self.check(texts) {
            let mark = match row.level {
                CheckLevel::Good => "OK",
                CheckLevel::Warning => "! ",
                CheckLevel::Bad => "X ",
            };
            lines.push(format!("[{mark}] {}: {}", row.name, row.detail));
        }
        if let Some(LastClose { when, closed, .. }) = &self.last_close {
            lines.push(format!("\nLast game: closed on {when}, {closed:?}"));
        }
        lines.push(format!("\n{}:", logger::FILE_NAME));
        lines.push(logger::last_lines(&self.data_dir, REPORT_LINES));
        logger::without_user(&lines.join("\n"))
    }
}

fn list(names: &[&str]) -> String {
    let shown = names.iter().take(MAX_NAMES).copied().collect::<Vec<_>>().join(", ");
    match names.len().saturating_sub(MAX_NAMES) {
        0 => shown,
        rest => format!("{shown} (+{rest})"),
    }
}

/// Plugins that the game loads, and that the launcher did not install.
fn own_plugins(dir: &Path, installed: &[(Installed, bool)]) -> Vec<String> {
    let mut found = Vec::new();
    for folder in ["", "scripts/", "plugins/"] {
        for file in std::fs::read_dir(dir.join(folder)).into_iter().flatten().flatten() {
            let name = file.file_name().to_string_lossy().into_owned();
            let path = format!("{folder}{name}");
            let is_plugin = name.to_lowercase().ends_with(".asi");
            if is_plugin && !installed.iter().any(|(other, _)| other.has(&path)) {
                found.push(name);
            }
        }
    }
    found.sort_by_key(|name| name.to_lowercase());
    found
}

/// The computer, in a line.
pub fn system() -> String {
    let mut parts = vec![windows()];
    // SAFETY: the structure only has numbers, and says its size as it needs.
    let memory = unsafe {
        let mut memory: MEMORYSTATUSEX = std::mem::zeroed();
        memory.dwLength = size_of::<MEMORYSTATUSEX>() as u32;
        (GlobalMemoryStatusEx(&mut memory) != 0).then_some(memory.ullTotalPhys)
    };
    if let Some(memory) = memory {
        parts.push(format!("{:.0} GB of memory", memory as f64 / f64::from(1 << 30)));
    }
    if let Some(card) = components::graphics_card() {
        parts.push(card);
    }
    parts.join(" · ")
}

fn windows() -> String {
    /// Windows 11 still says that it is Windows 10 there.
    const FIRST_WINDOWS_11: u32 = 22000;
    let key = RegKey::predef(HKEY_LOCAL_MACHINE).open_subkey_with_flags(
        r"SOFTWARE\Microsoft\Windows NT\CurrentVersion",
        KEY_READ | KEY_WOW64_64KEY,
    );
    let text = |name: &str| {
        key.as_ref().ok().and_then(|key| key.get_value::<String, _>(name).ok()).unwrap_or_default()
    };
    let build = text("CurrentBuildNumber");
    let mut name = text("ProductName");
    if build.parse().is_ok_and(|build: u32| build >= FIRST_WINDOWS_11) {
        name = name.replace("Windows 10", "Windows 11");
    }
    // SAFETY: the names are valid strings, and ntdll is never unloaded.
    let is_wine = unsafe {
        let ntdll = GetModuleHandleW(windows_sys::core::w!("ntdll.dll"));
        GetProcAddress(ntdll, windows_sys::core::s!("wine_get_version")).is_some()
    };
    let bits = if components::is_64_bit() { 64 } else { 32 };
    let name = format!("{name} {} ({build}), {bits} bits", text("DisplayVersion"));
    if is_wine {
        format!("Wine, as {name}")
    } else {
        name
    }
}

pub fn connect(window: &MainWindow, ui: &Rc<Ui>) {
    let handler = ui.clone();
    window.on_run_diagnosis(move || handler.run_diagnosis());
    let handler = ui.clone();
    window.on_copy_report(move || {
        let Some(window) = handler.window.upgrade() else { return };
        let texts = window.global::<App>().get_texts();
        let subject = handler.subject(&window);
        std::thread::spawn(move || {
            let report = subject.report(&texts);
            with_ui(move |ui| {
                let Some(window) = ui.window.upgrade() else { return };
                window.invoke_copy_text(report.into());
                ui.show_toast(Notice::Done, |texts| texts.done_report);
            });
        });
    });
    let handler = ui.clone();
    window.on_open_log(move || {
        open(&handler.state.borrow().store.dir.join(logger::FILE_NAME));
    });
    let handler = ui.clone();
    window.on_open_diagnosis(move || {
        let Some(window) = handler.window.upgrade() else { return };
        window.invoke_open_settings();
        window.set_settings_tab(SETTINGS_DIAGNOSIS);
        handler.run_diagnosis();
    });
}

/// Opens a file or a folder with the program that the user has for it.
pub fn open(path: &Path) {
    use std::os::windows::ffi::OsStrExt;
    let file: Vec<u16> = path.as_os_str().encode_wide().chain(Some(0)).collect();
    // SAFETY: the texts end in zero and outlive the call.
    let result = unsafe {
        ShellExecuteW(
            std::ptr::null_mut(),
            windows_sys::core::w!("open"),
            file.as_ptr(),
            std::ptr::null(),
            std::ptr::null(),
            SW_SHOWNORMAL,
        )
    };
    // Documented: more than 32 means that it worked.
    if result as usize <= 32 {
        warn!("Could not open {}", path.display());
    }
}

impl Ui {
    fn subject(&self, window: &MainWindow) -> Subject {
        let state = self.state.borrow();
        let data = &state.store.data;
        let profile = data.active_profile().map(|index| data.profiles[index].name.clone());
        Subject {
            profile: profile.unwrap_or_default(),
            game_dir: PathBuf::from(&data.game_dir),
            custom_exe: data.custom_exe.clone(),
            data_dir: state.store.dir.clone(),
            language: Language::from_code(&data.language),
            list_state: window.get_load_state(),
            last_close: state.last_close.clone(),
        }
    }

    fn run_diagnosis(&self) {
        let Some(window) = self.window.upgrade() else { return };
        let texts = window.global::<App>().get_texts();
        let subject = self.subject(&window);
        let previous = window.get_diagnosis();
        window.set_diagnosis(Diagnosis { running: true, ..previous });
        std::thread::spawn(move || {
            let rows = subject.check(&texts);
            for row in rows.iter().filter(|row| row.level != CheckLevel::Good) {
                info!("Diagnosis: {}: {}", row.name, row.detail);
            }
            with_ui(move |ui| {
                let Some(window) = ui.window.upgrade() else { return };
                window.set_diagnosis(Diagnosis { running: false, checks: rows.as_slice().into() });
            });
        });
    }

    /// Tells the user why the game closed, when it was not on purpose.
    /// `chat` is what is being saved, if anything.
    pub fn explain_close(&self, closed: Closed, game_dir: PathBuf, chat: Option<JoinHandle<()>>) {
        std::thread::spawn(move || {
            let cause = Cause::of(&closed, &game_dir, &packages::installed(&game_dir));
            if cause.is_failure() {
                info!("Cause of the failure: {cause:?}");
            }
            // The launcher may be closed after this.
            if chat.is_some_and(|chat| chat.join().is_err()) {
                warn!("The chat could not be saved");
            }
            with_ui(move |ui| ui.show_close(LastClose { when: logger::now(), closed, cause }));
        });
    }

    fn show_close(&self, last: LastClose) {
        let Some(window) = self.window.upgrade() else { return };
        if last.cause.is_failure() {
            let texts = window.global::<App>().get_texts();
            let code = last
                .closed
                .failure
                .as_ref()
                .and_then(|f| f.code)
                .or(last.closed.code.filter(|code| *code != 0));
            window.set_crash(Crash {
                cause: last.cause.describe(&texts),
                file: last.cause.file().into(),
                code: code.map(|code| slint::format!("0x{code:08X}")).unwrap_or_default(),
                lasted: texts::duration(last.closed.lasted.as_secs()).into(),
            });
            window.set_dialog(Dialog::Crash);
            self.show_if_away();
        } else if self.hidden.get() {
            // It was only opened to play.
            let _ = slint::quit_event_loop();
        }
        self.state.borrow_mut().last_close = Some(last);
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::crash::Failure;

    fn closed(file: Option<&str>) -> Closed {
        let failure =
            Failure { file: file.map(PathBuf::from), code: Some(0xc0000005), was_closing: false };
        Closed { had_window: true, failure: Some(failure), ..Default::default() }
    }

    #[test]
    fn tells_who_failed() {
        let installed = serde_json::json!({
            "id": "a", "name": "A Mod", "files": [{ "path": "scripts/A.asi" }]
        });
        let installed = [(serde_json::from_value(installed).unwrap(), true)];
        let dir = Path::new(r"C:\no-existe\GTA");
        let cause = |file: &str| Cause::of(&closed(Some(file)), dir, &installed);
        let a_mod = Cause::Mod { name: "A Mod".into(), file: "a.asi".into() };
        assert_eq!(cause(r"c:\no-existe\gta\Scripts\a.asi"), a_mod);
        assert_eq!(cause(r"C:\no-existe\GTA\b.asi"), Cause::Own("b.asi".into()));
        assert_eq!(cause(r"C:\no-existe\GTA\gta_sa.exe"), Cause::Game("gta_sa.exe".into()));
        assert_eq!(cause(r"C:\no-existe\GTA\samp.dll"), Cause::Client("samp.dll".into()));
        assert_eq!(cause(r"C:\no-existe\GTA 2\b.dll"), Cause::System("b.dll".into()));
        assert_eq!(cause("d3d9.dll"), Cause::System("d3d9.dll".into()));
        assert_eq!(Cause::of(&closed(None), dir, &[]), Cause::Unknown);
        let mut leaving = closed(Some("samp.dll"));
        leaving.failure.as_mut().unwrap().was_closing = true;
        assert_eq!(Cause::of(&leaving, dir, &[]), Cause::None);

        let mut normal = Closed { had_window: true, ..Default::default() };
        assert_eq!(Cause::of(&normal, dir, &[]), Cause::None);
        normal.code = Some(0xc0000409);
        let leaving = Cause::of(&normal, dir, &[]);
        assert!(leaving == Cause::Leaving(0xc0000409) && !leaving.is_failure());
        normal.code = Some(0);
        normal.had_window = false;
        assert_eq!(Cause::of(&normal, dir, &[]), Cause::Early);
        normal.lasted = OPENING_TIME;
        assert_eq!(Cause::of(&normal, dir, &[]), Cause::None);
    }

    #[test]
    fn shortens_the_lists() {
        assert_eq!(list(&["a", "b"]), "a, b");
        assert!(list(&["a"; 20]).ends_with("a, a (+8)"));
    }

    #[test]
    fn describes_this_computer() {
        let system = system();
        assert!(system.contains("Windows") && system.contains("GB of memory"), "{system}");
    }
}
