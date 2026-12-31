//! What the game, SA-MP and the mods need from Windows: tells what is missing,
//! and installs it with the installers of Microsoft.

use std::ffi::OsString;
use std::fs::{self, File, OpenOptions};
use std::os::windows::ffi::OsStrExt;
use std::os::windows::fs::OpenOptionsExt;
use std::os::windows::process::CommandExt;
use std::path::{Path, PathBuf};
use std::process::Command;
use std::rc::Rc;
use std::time::Duration;

use log::{info, warn};
use slint::{ComponentHandle, ModelRc, SharedString, VecModel};
use windows_sys::Win32::Foundation::{CloseHandle, ERROR_CANCELLED, WAIT_OBJECT_0};
use windows_sys::Win32::Graphics::Gdi::{
    EnumDisplayDevicesW, DISPLAY_DEVICEW, DISPLAY_DEVICE_ATTACHED_TO_DESKTOP,
};
use windows_sys::Win32::Storage::FileSystem::FILE_SHARE_READ;
use windows_sys::Win32::System::Threading::{GetExitCodeProcess, WaitForSingleObject, INFINITE};
use windows_sys::Win32::UI::Shell::{
    ShellExecuteExW, ShellExecuteW, SEE_MASK_NOASYNC, SEE_MASK_NOCLOSEPROCESS, SHELLEXECUTEINFOW,
};
use windows_sys::Win32::UI::WindowsAndMessaging::SW_SHOWNORMAL;
use winreg::enums::*;
use winreg::RegKey;

use crate::args;
use crate::errors::*;
use crate::files::{matches, ClientFiles};
use crate::{system, with_ui, App, ComponentRow, Components, Dialog, MainWindow, Notice, Ui};

const SIDE_BY_SIDE: &str = r"SOFTWARE\Microsoft\Windows\CurrentVersion\SideBySide\Winners";

/// The driver that Windows uses for a graphics card when it has no other one.
const BASIC_DRIVER: &str = "display.inf";
/// How Windows 7 calls it, where the key of the card does not have its file.
const BASIC_DRIVER_SERVICES: [&str; 2] = ["vga", "VgaSave"];

// Exit codes of the installers.
const DONE: i32 = 0;
const NEWER_INSTALLED: i32 = 1638;
const DONE_AFTER_RESTART: i32 = 3010;
/// Ours: the installer could not be used.
const NOT_RUN: i32 = -1;

/// The name of the only one that is not an installer by itself.
const DIRECTX_PACKAGE: &str = "/directx_Jun2010_redist.exe";

const X86: &str = "x86";
const X64: &str = "x64";

struct Component {
    /// Also the name of its installer.
    id: &'static str,
    /// The same for all its architectures, which are shown together.
    name: &'static str,
    /// Empty when a single installer has all of them.
    architecture: &'static str,
    /// SA-MP does not start without it. The rest are for mods.
    is_essential: bool,
    installed_when: Trace,
    url: &'static str,
    md5: &'static str,
    /// To install without asking anything.
    arguments: &'static [&'static str],
    /// For Windows 7 and 8, where the other one does not work.
    before_windows_10: Option<Installer>,
}

struct Installer {
    url: &'static str,
    md5: &'static str,
}

enum Trace {
    /// Files in the system folder of its architecture.
    Files(&'static [&'static str]),
    /// Shared libraries that Windows keeps in versions, by their key.
    SideBySide(&'static str),
}

// The installers never change: each link leads to one version.
#[rustfmt::skip]
static COMPONENTS: [Component; 13] = [
    Component {
        id: "directx9",
        name: "DirectX 9",
        architecture: "",
        is_essential: true,
        // The one of SA-MP, and the one of most mods.
        installed_when: Trace::Files(&["d3dx9_25.dll", "d3dx9_43.dll"]),
        url: "https://download.microsoft.com/download/1/7/1/1718CCC4-6315-4D8E-9543-8E28A4E18C4C/dxwebsetup.exe",
        md5: "2cbd6ad183914a0c554f0739069e77d7",
        arguments: &["/Q"],
        // The whole package. The other one downloads the rest by itself, from a
        // site with a certificate that Windows 7 does not know.
        before_windows_10: Some(Installer {
            url: "https://download.microsoft.com/download/8/4/A/84A35BF1-DAFE-4AE8-82AF-AD2AE20B6B14/directx_Jun2010_redist.exe",
            md5: "822e4c516600e81dc7fb16d9a77ec6d4",
        }),
    },
    Component {
        id: "vc14x86",
        name: "Visual C++ 2015-2022",
        architecture: X86,
        is_essential: false,
        installed_when: Trace::Files(&["vcruntime140.dll", "msvcp140.dll", "ucrtbase.dll"]),
        url: "https://download.visualstudio.microsoft.com/download/pr/9b86116f-5f77-4f8f-8eba-bcea3cbdddc6/067B997E8E2D444EDA6F5ADCE816FCAB23154192C4C04F8EEBB24B01A757F4BF/VC_redist.x86.exe",
        md5: "cbbe814328c60d141922ec1285395369",
        arguments: &["/install", "/quiet", "/norestart"],
        // The last version for them.
        before_windows_10: Some(Installer {
            url: "https://download.visualstudio.microsoft.com/download/pr/ced55bd0-7b56-4221-832d-ba87f2f40e8c/0C09F2611660441084CE0DF425C51C11E147E6447963C3690F97E0B25C55ED64/VC_redist.x86.exe",
            md5: "99f52708b06b9c695a8d64a44740bf08",
        }),
    },
    Component {
        id: "vc14x64",
        name: "Visual C++ 2015-2022",
        architecture: X64,
        is_essential: false,
        installed_when: Trace::Files(&["vcruntime140.dll", "vcruntime140_1.dll", "msvcp140.dll", "ucrtbase.dll"]),
        url: "https://download.visualstudio.microsoft.com/download/pr/c5d455ba-0384-409f-a5c4-c8faba4b0205/7ACA0477C32519E54D888102ECF02495C8C05F83D61858A73BF75958DDC29835/VC_redist.x64.exe",
        md5: "fc7df67e201aec7abce734507c78a0e8",
        arguments: &["/install", "/quiet", "/norestart"],
        before_windows_10: Some(Installer {
            url: "https://download.visualstudio.microsoft.com/download/pr/ced55bd0-7b56-4221-832d-ba87f2f40e8c/CC0FF0EB1DC3F5188AE6300FAEF32BF5BEEBA4BDD6E8E445A9184072096B713B/VC_redist.x64.exe",
            md5: "486f81facf798678c3244c7cf35a557f",
        }),
    },
    Component {
        id: "vc2013x86",
        name: "Visual C++ 2013",
        architecture: X86,
        is_essential: false,
        installed_when: Trace::Files(&["msvcr120.dll", "msvcp120.dll"]),
        url: "https://download.visualstudio.microsoft.com/download/pr/10912113/5da66ddebb0ad32ebd4b922fd82e8e25/vcredist_x86.exe",
        md5: "38a1b890ce847167d16567cf7b7a5642",
        arguments: &["/install", "/quiet", "/norestart"],
        // The later ones are signed with a certificate that Windows 7 does not know.
        before_windows_10: Some(Installer {
            url: "https://download.microsoft.com/download/2/E/6/2E61CFA4-993B-4DD4-91DA-3737CD5CD6E3/vcredist_x86.exe",
            md5: "0fc525b6b7b96a87523daa7a0013c69d",
        }),
    },
    Component {
        id: "vc2013x64",
        name: "Visual C++ 2013",
        architecture: X64,
        is_essential: false,
        installed_when: Trace::Files(&["msvcr120.dll", "msvcp120.dll"]),
        url: "https://download.visualstudio.microsoft.com/download/pr/10912041/cee5d6bca2ddbcd039da727bf4acb48a/vcredist_x64.exe",
        md5: "49b1164f8e95ec6409ea83cdb352d8da",
        arguments: &["/install", "/quiet", "/norestart"],
        before_windows_10: Some(Installer {
            url: "https://download.microsoft.com/download/2/E/6/2E61CFA4-993B-4DD4-91DA-3737CD5CD6E3/vcredist_x64.exe",
            md5: "96b61b8e069832e6b809f24ea74567ba",
        }),
    },
    Component {
        id: "vc2012x86",
        name: "Visual C++ 2012",
        architecture: X86,
        is_essential: false,
        installed_when: Trace::Files(&["msvcr110.dll", "msvcp110.dll"]),
        url: "https://download.microsoft.com/download/1/6/B/16B06F60-3B20-4FF2-B699-5E9B7962F9AE/VSU_4/vcredist_x86.exe",
        md5: "7f52a19ecaf7db3c163dd164be3e592e",
        arguments: &["/install", "/quiet", "/norestart"],
        before_windows_10: None,
    },
    Component {
        id: "vc2012x64",
        name: "Visual C++ 2012",
        architecture: X64,
        is_essential: false,
        installed_when: Trace::Files(&["msvcr110.dll", "msvcp110.dll"]),
        url: "https://download.microsoft.com/download/1/6/B/16B06F60-3B20-4FF2-B699-5E9B7962F9AE/VSU_4/vcredist_x64.exe",
        md5: "3c03562b5af9ed347614053d459d7778",
        arguments: &["/install", "/quiet", "/norestart"],
        before_windows_10: None,
    },
    Component {
        id: "vc2010x86",
        name: "Visual C++ 2010",
        architecture: X86,
        is_essential: false,
        installed_when: Trace::Files(&["msvcr100.dll", "msvcp100.dll"]),
        url: "https://download.microsoft.com/download/1/6/5/165255E7-1014-4D0A-B094-B6A430A6BFFC/vcredist_x86.exe",
        md5: "f45ade105f9c4fe754976c820230a9e5",
        arguments: &["/q", "/norestart"],
        before_windows_10: None,
    },
    Component {
        id: "vc2010x64",
        name: "Visual C++ 2010",
        architecture: X64,
        is_essential: false,
        installed_when: Trace::Files(&["msvcr100.dll", "msvcp100.dll"]),
        url: "https://download.microsoft.com/download/1/6/5/165255E7-1014-4D0A-B094-B6A430A6BFFC/vcredist_x64.exe",
        md5: "02a945866cd1b13e2375c024f0e18301",
        arguments: &["/q", "/norestart"],
        before_windows_10: None,
    },
    Component {
        id: "vc2008x86",
        name: "Visual C++ 2008",
        architecture: X86,
        is_essential: false,
        installed_when: Trace::SideBySide("x86_microsoft.vc90.crt_1fc8b3b9a1e18e3b_none_ea33c8f0b247cd77"),
        url: "https://download.microsoft.com/download/5/D/8/5D8C65CB-C849-4025-8E95-C3966CAFD8AE/vcredist_x86.exe",
        md5: "a92a4d8e784d8f859217f828fe879047",
        arguments: &["/q"],
        before_windows_10: None,
    },
    Component {
        id: "vc2008x64",
        name: "Visual C++ 2008",
        architecture: X64,
        is_essential: false,
        installed_when: Trace::SideBySide("amd64_microsoft.vc90.crt_1fc8b3b9a1e18e3b_none_a28692199dcba471"),
        url: "https://download.microsoft.com/download/5/D/8/5D8C65CB-C849-4025-8E95-C3966CAFD8AE/vcredist_x64.exe",
        md5: "472c10efa75a30deb2a15ec8b777227b",
        arguments: &["/q"],
        before_windows_10: None,
    },
    Component {
        id: "vc2005x86",
        name: "Visual C++ 2005",
        architecture: X86,
        is_essential: false,
        installed_when: Trace::SideBySide("x86_microsoft.vc80.crt_1fc8b3b9a1e18e3b_none_bcc8f3fc9457ed28"),
        url: "https://download.microsoft.com/download/8/B/4/8B42259F-5D70-43F4-AC2E-4B208FD8D66A/vcredist_x86.EXE",
        md5: "4f1611f2d0ae799507f60c10ff8654c5",
        arguments: &["/Q"],
        before_windows_10: None,
    },
    Component {
        id: "vc2005x64",
        name: "Visual C++ 2005",
        architecture: X64,
        is_essential: false,
        installed_when: Trace::SideBySide("amd64_microsoft.vc80.crt_1fc8b3b9a1e18e3b_none_751bbd257fdbc422"),
        url: "https://download.microsoft.com/download/8/B/4/8B42259F-5D70-43F4-AC2E-4B208FD8D66A/vcredist_x64.EXE",
        md5: "e231fbcce2c2cb16dcc299d36c734df3",
        arguments: &["/Q"],
        before_windows_10: None,
    },
];

fn system_root() -> PathBuf {
    std::env::var_os("SystemRoot").unwrap_or_else(|| r"C:\Windows".into()).into()
}

pub fn is_64_bit() -> bool {
    // Windows only sets it for a 32-bit program in a 64-bit system.
    std::env::var("PROCESSOR_ARCHITEW6432").is_ok_and(|name| name == "AMD64")
}

/// What is missing, and whether SA-MP needs it.
pub fn missing() -> Vec<(String, bool)> {
    let missing = available().filter(|component| !component.is_installed());
    missing.map(|component| (component.full_name(), component.is_essential)).collect()
}

pub fn graphics_card() -> Option<String> {
    let Graphics { card, has_driver } = graphics()?;
    Some(if has_driver { card } else { format!("{card} (without a driver)") })
}

/// The ones that this Windows can use: a 32-bit one has nothing of 64 bits.
fn available() -> impl Iterator<Item = &'static Component> {
    let is_64_bit = is_64_bit();
    COMPONENTS.iter().filter(move |component| component.architecture != X64 || is_64_bit)
}

fn architectures<'a>(components: impl Iterator<Item = &'a Component>) -> String {
    components.map(|component| component.architecture).collect::<Vec<_>>().join(", ")
}

impl Component {
    fn full_name(&self) -> String {
        format!("{} {}", self.name, self.architecture).trim_end().to_string()
    }

    /// The one for this Windows: where it is, and its MD5.
    fn installer(&self) -> (&'static str, &'static str) {
        match &self.before_windows_10 {
            Some(installer) if system::is_before_windows_10() => (installer.url, installer.md5),
            _ => (self.url, self.md5),
        }
    }

    fn is_installed(&self) -> bool {
        match self.installed_when {
            Trace::Files(files) => {
                // Windows gives the 32-bit folder to a 32-bit program, unless
                // it asks for the other one with this name.
                let name = if self.architecture == X64 { "Sysnative" } else { "System32" };
                let dir = system_root().join(name);
                files.iter().all(|file| dir.join(file).is_file())
            }
            Trace::SideBySide(key) => RegKey::predef(HKEY_LOCAL_MACHINE)
                .open_subkey_with_flags(
                    format!(r"{SIDE_BY_SIDE}\{key}"),
                    KEY_READ | KEY_WOW64_64KEY,
                )
                .is_ok(),
        }
    }
}

struct Graphics {
    card: String,
    has_driver: bool,
}

/// The card of the main screen, or the one without a driver if there is one.
fn graphics() -> Option<Graphics> {
    let mut found: Option<Graphics> = None;
    for index in 0.. {
        // SAFETY: it only has numbers and arrays of them, so zeros are valid.
        let mut device: DISPLAY_DEVICEW = unsafe { std::mem::zeroed() };
        device.cb = size_of::<DISPLAY_DEVICEW>() as u32;
        // SAFETY: the structure outlives the call and has its size.
        if unsafe { EnumDisplayDevicesW(std::ptr::null(), index, &mut device, 0) } == 0 {
            break;
        }
        if device.StateFlags & DISPLAY_DEVICE_ATTACHED_TO_DESKTOP == 0 {
            continue;
        }
        let has_driver = !uses_basic_driver(&read_text(&device.DeviceKey));
        if found.is_none() || !has_driver {
            found = Some(Graphics { card: read_text(&device.DeviceString), has_driver });
        }
        if !has_driver {
            break;
        }
    }
    found
}

fn uses_basic_driver(device_key: &str) -> bool {
    const ROOT: &str = r"\Registry\Machine\";
    let Some(key) = device_key.get(ROOT.len()..) else { return false };
    let value = |key: &str, name: &str| {
        RegKey::predef(HKEY_LOCAL_MACHINE)
            .open_subkey_with_flags(key, KEY_READ | KEY_WOW64_64KEY)
            .and_then(|key| key.get_value::<String, _>(name))
    };
    if let Ok(file) = value(key, "InfPath") {
        return file.eq_ignore_ascii_case(BASIC_DRIVER);
    }
    let Some((card, _)) = key.rsplit_once('\\') else { return false };
    value(&format!(r"{card}\Video"), "Service").is_ok_and(|service| {
        BASIC_DRIVER_SERVICES.iter().any(|basic| service.eq_ignore_ascii_case(basic))
    })
}

/// Up to its final zero.
fn read_text(text: &[u16]) -> String {
    let end = text.iter().position(|&c| c == 0).unwrap_or(text.len());
    String::from_utf16_lossy(&text[..end])
}

/// Downloads and installs them. Blocks until it is done.
fn install(components: &[&Component], files: &ClientFiles, progress: &dyn Fn(f32)) -> Result<i32> {
    let mut dir = PathBuf::new();
    for (index, component) in components.iter().enumerate() {
        let part = |done| progress((index as f32 + done) / components.len() as f32);
        let name = format!("{}.exe", component.id);
        let (url, md5) = component.installer();
        dir = files.installer(&name, url, md5, &part)?;
    }
    progress(1.0);
    let ids: Vec<_> = components.iter().map(|component| component.id).collect();
    let code = run_elevated(&ids.join(","), &dir);
    remove_installers(&dir);
    info!("Installed {}: code {code:?}", ids.join(", "));
    code
}

/// Windows can keep an installer busy for a moment after it ends.
fn remove_installers(dir: &Path) {
    const TRIES: u32 = 10;
    for _ in 0..TRIES {
        if fs::remove_dir_all(dir).is_ok() || !dir.exists() {
            return;
        }
        std::thread::sleep(Duration::from_millis(500));
    }
    warn!("The installers could not be removed from {}", dir.display());
}

/// Opens this same launcher with administrator permissions to run the
/// installers, so Windows only asks once for all of them.
fn run_elevated(ids: &str, dir: &Path) -> Result<i32> {
    let wide = |text: &std::ffi::OsStr| text.encode_wide().chain(Some(0)).collect::<Vec<u16>>();
    let exe = wide(std::env::current_exe()?.as_os_str());
    let mut arguments = OsString::from(format!("{}={ids} \"", args::INSTALL_COMPONENTS));
    arguments.push(format!("{}=", args::COMPONENTS_DIR));
    arguments.push(dir);
    arguments.push("\"");
    let arguments = wide(&arguments);
    // SAFETY: it only has numbers and pointers, which can be null.
    let mut info: SHELLEXECUTEINFOW = unsafe { std::mem::zeroed() };
    info.cbSize = size_of::<SHELLEXECUTEINFOW>() as u32;
    info.fMask = SEE_MASK_NOCLOSEPROCESS | SEE_MASK_NOASYNC;
    info.lpVerb = windows_sys::core::w!("runas");
    info.lpFile = exe.as_ptr();
    info.lpParameters = arguments.as_ptr();
    info.nShow = SW_SHOWNORMAL;
    // SAFETY: the texts end in zero and outlive the call.
    if unsafe { ShellExecuteExW(&mut info) } == 0 {
        let error = std::io::Error::last_os_error();
        return Err(match error.raw_os_error() {
            Some(code) if code as u32 == ERROR_CANCELLED => {
                LauncherError::AccessDenied(error.to_string())
            }
            _ => error.into(),
        });
    }
    if info.hProcess.is_null() {
        return Err(LauncherError::Process("The installer did not start".to_string()));
    }
    let mut code = 0u32;
    // SAFETY: the handle is ours, and is not used after closing it.
    let finished = unsafe {
        let finished = WaitForSingleObject(info.hProcess, INFINITE) == WAIT_OBJECT_0
            && GetExitCodeProcess(info.hProcess, &mut code) != 0;
        CloseHandle(info.hProcess);
        finished
    };
    if !finished {
        return Err(std::io::Error::last_os_error().into());
    }
    Ok(code as i32)
}

/// What the launcher opened by `run_elevated` does. Returns its exit code: the
/// first one that is an error, if any.
pub fn run_installers(ids: &str, dir: &Path) -> i32 {
    let mut result = DONE;
    for id in ids.split(',') {
        let component = COMPONENTS.iter().find(|component| component.id == id);
        let code = component.map_or(NOT_RUN, |component| {
            let file = dir.join(format!("{id}.exe"));
            let (url, md5) = component.installer();
            let result = if url.ends_with(DIRECTX_PACKAGE) {
                run_directx_package(&file, md5)
            } else {
                run_installer(&file, md5, component.arguments)
            };
            result.unwrap_or(NOT_RUN)
        });
        result = match (result, code) {
            (DONE | DONE_AFTER_RESTART, DONE | NEWER_INSTALLED) => result,
            (DONE | DONE_AFTER_RESTART, _) => code,
            _ => result,
        };
    }
    result
}

/// While it is open nobody can change it after it has been checked.
fn checked(file: &Path, md5: &str) -> Result<File> {
    let lock = OpenOptions::new().read(true).share_mode(FILE_SHARE_READ).open(file)?;
    if !matches(file, md5) {
        return Err(LauncherError::InvalidInput("The installer failed its check".to_string()));
    }
    Ok(lock)
}

fn run_installer(file: &Path, md5: &str, arguments: &[&str]) -> Result<i32> {
    let _lock = checked(file, md5)?;
    let status = Command::new(file).args(arguments).status()?;
    Ok(status.code().unwrap_or(NOT_RUN))
}

/// This one only takes out its files, and one of them is the installer.
fn run_directx_package(file: &Path, md5: &str) -> Result<i32> {
    // Only administrators can change what is there, so nobody replaces a file
    // before it runs. The registry tells where it is, as a user cannot change it.
    let programs: String = RegKey::predef(HKEY_LOCAL_MACHINE)
        .open_subkey(r"SOFTWARE\Microsoft\Windows\CurrentVersion")?
        .get_value("ProgramFilesDir")?;
    let dir = Path::new(&programs).join("omp-launcher-directx");
    if dir.exists() {
        fs::remove_dir_all(&dir)?;
    }
    fs::create_dir(&dir)?;
    let mut target = OsString::from("/T:\"");
    target.push(&dir);
    target.push("\"");
    let result = checked(file, md5).and_then(|_lock| {
        let status = Command::new(file).arg("/Q").raw_arg(target).status()?;
        if !status.success() {
            return Ok(status.code().unwrap_or(NOT_RUN));
        }
        let status = Command::new(dir.join("DXSETUP.exe")).arg("/silent").status()?;
        Ok(status.code().unwrap_or(NOT_RUN))
    });
    remove_installers(&dir);
    result
}

/// Windows Update has the drivers of most cards.
fn open_windows_update() {
    if system::is_before_windows_10() {
        let control = system_root().join("System32").join("control.exe");
        if let Err(error) = Command::new(control).args(["/name", "Microsoft.WindowsUpdate"]).spawn()
        {
            warn!("Windows Update cannot be opened: {error}");
        }
        return;
    }
    // SAFETY: the texts are constants that end in zero.
    unsafe {
        ShellExecuteW(
            std::ptr::null_mut(),
            windows_sys::core::w!("open"),
            windows_sys::core::w!("ms-settings:windowsupdate"),
            std::ptr::null(),
            std::ptr::null(),
            SW_SHOWNORMAL,
        );
    }
}

pub fn connect(window: &MainWindow, ui: &Rc<Ui>) {
    let weak = window.as_weak();
    window.on_open_components(move || {
        let Some(window) = weak.upgrade() else { return };
        check();
        window.set_dialog(Dialog::Components);
    });
    let handler = ui.clone();
    window.on_install_component(move |name| handler.install_components(Some(&name)));
    let handler = ui.clone();
    window.on_install_components(move || handler.install_components(None));
    window.on_find_driver(open_windows_update);
}

/// Looks for all of them, without blocking the window.
pub fn check() {
    std::thread::spawn(|| {
        let components: Vec<_> = available().map(|c| (c, c.is_installed())).collect();
        let graphics = graphics();
        with_ui(move |ui| ui.show_components(&components, graphics));
    });
}

impl Ui {
    fn show_components(&self, components: &[(&Component, bool)], graphics: Option<Graphics>) {
        let Some(window) = self.window.upgrade() else { return };
        let texts = window.global::<App>().get_texts();
        // The architectures of a component go one after the other.
        let (mut essentials, mut for_mods) = (Vec::new(), Vec::new());
        for group in components.chunk_by(|(a, _), (b, _)| a.name == b.name) {
            let (component, _) = group[0];
            let missing: Vec<_> =
                group.iter().filter(|(_, installed)| !installed).map(|(c, _)| *c).collect();
            let row = ComponentRow {
                name: component.name.into(),
                detail: if component.is_essential {
                    texts.needed_by_samp.clone()
                } else if missing.is_empty() {
                    architectures(group.iter().map(|(c, _)| *c)).into()
                } else {
                    slint::format!("{}: {}", texts.missing, architectures(missing.iter().copied()))
                },
                installed: missing.is_empty(),
                is_driver: false,
            };
            if component.is_essential { &mut essentials } else { &mut for_mods }.push(row);
        }
        essentials.extend(graphics.map(|graphics| ComponentRow {
            name: texts.graphics_driver,
            detail: match graphics.has_driver {
                true => graphics.card.into(),
                false => texts.driver_missing,
            },
            installed: graphics.has_driver,
            is_driver: true,
        }));
        self.update_components(|status| {
            status.lacks_essential = essentials.iter().any(|row| !row.installed);
            let rows = essentials.iter().chain(&for_mods);
            status.missing = rows.filter(|row| !row.installed && !row.is_driver).count() as i32;
            status.essentials = ModelRc::new(VecModel::from(essentials));
            status.for_mods = ModelRc::new(VecModel::from(for_mods));
        });
    }

    fn update_components(&self, change: impl FnOnce(&mut Components)) {
        let Some(window) = self.window.upgrade() else { return };
        let mut status = window.get_components();
        change(&mut status);
        window.set_components(status);
    }

    /// Installs what is missing of that one, or of all of them.
    fn install_components(&self, name: Option<&str>) {
        let Some(window) = self.window.upgrade() else { return };
        if window.get_components().running || self.blocked_by_game() {
            return;
        }
        let wanted: Vec<_> = available()
            .filter(|component| name.is_none_or(|name| component.name == name))
            .filter(|component| !component.is_installed())
            .collect();
        if wanted.is_empty() {
            return check();
        }
        self.update_components(|status| {
            status.running = true;
            status.progress = 0.0;
            status.error = SharedString::new();
        });
        let files = ClientFiles::new(&self.state.borrow().store.dir);
        std::thread::spawn(move || {
            let progress = |done| {
                with_ui(move |ui| ui.update_components(|status| status.progress = done));
            };
            let result = install(&wanted, &files, &progress);
            let failed: Vec<_> =
                wanted.iter().filter(|c| !c.is_installed()).map(|c| c.full_name()).collect();
            check();
            with_ui(move |ui| ui.components_finished(result, &failed));
        });
    }

    fn components_finished(&self, result: Result<i32>, failed: &[String]) {
        let Some(window) = self.window.upgrade() else { return };
        let texts = window.global::<App>().get_texts();
        let needs_restart = matches!(result, Ok(DONE_AFTER_RESTART));
        let error = match result {
            Err(LauncherError::AccessDenied(_)) => texts.error_components_denied,
            Err(LauncherError::Network(error)) => {
                warn!("Components could not be downloaded: {error}");
                texts.error_components_download
            }
            Err(error) => {
                warn!("Components could not be installed: {error}");
                slint::format!("{} {}.", texts.error_components, failed.join(", "))
            }
            // Some files are only in place after restarting.
            Ok(_) if !failed.is_empty() && !needs_restart => {
                slint::format!("{} {}.", texts.error_components, failed.join(", "))
            }
            Ok(_) => SharedString::new(),
        };
        let is_done = error.is_empty();
        self.update_components(|status| {
            status.running = false;
            status.error = error;
        });
        if !is_done {
            window.set_dialog(Dialog::Components);
        } else if needs_restart {
            self.show_toast(Notice::Warning, |texts| texts.done_components_restart);
        } else {
            self.show_toast(Notice::Done, |texts| texts.done_components);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// The ones of every Windows: component, address and MD5.
    fn installers() -> Vec<(&'static Component, &'static str, &'static str)> {
        let new = COMPONENTS.iter().map(|c| (c, c.url, c.md5));
        let old = COMPONENTS
            .iter()
            .filter_map(|c| c.before_windows_10.as_ref().map(|old| (c, old.url, old.md5)));
        new.chain(old).collect()
    }

    #[test]
    fn components_can_be_told_apart() {
        for (index, component) in COMPONENTS.iter().enumerate() {
            assert!(COMPONENTS[..index].iter().all(|other| other.id != component.id));
            assert!(component.id.bytes().all(|byte| byte.is_ascii_alphanumeric()));
        }
        let all = installers();
        for (index, (component, url, md5)) in all.iter().enumerate() {
            assert!(url.starts_with("https://download."));
            assert_eq!(md5.len(), 32);
            assert!(all[..index].iter().all(|(_, _, other)| other != md5));
            // The two of a pair are really of their architecture.
            let file = url.to_lowercase();
            assert!(file.contains(component.architecture), "{file}");
        }
    }

    #[test]
    fn only_runs_the_installer_that_was_checked() {
        let dir = std::env::temp_dir().join(format!("omp-launcher-setup-{}", std::process::id()));
        fs::create_dir_all(&dir).unwrap();
        let file = dir.join("directx9.exe");
        let root = std::env::var("SystemRoot").unwrap();
        fs::copy(Path::new(&root).join(r"System32\cmd.exe"), &file).unwrap();
        let md5 = format!("{:x}", md5::compute(fs::read(&file).unwrap()));
        let run = |md5: &str| run_installer(&file, md5, &["/c", "exit 3010"]);
        assert_eq!(run(&md5).unwrap(), DONE_AFTER_RESTART);
        assert!(run(COMPONENTS[0].md5).is_err());

        // Neither another program with the name of an installer, nor others.
        assert_eq!(run_installers("directx9", &dir), NOT_RUN);
        assert_eq!(run_installers("vc14x64", &dir), NOT_RUN);
        assert_eq!(run_installers("nope", &dir), NOT_RUN);
        fs::remove_dir_all(dir).unwrap();
    }

    /// Uses the network: `cargo test -- --ignored`.
    #[test]
    #[ignore]
    fn downloads_every_installer() {
        let root = std::env::temp_dir().join(format!("omp-launcher-msi-{}", std::process::id()));
        let files = ClientFiles::new(&root);
        std::thread::scope(|scope| {
            for (_, url, md5) in installers() {
                let files = &files;
                scope.spawn(move || {
                    files.installer(&format!("{md5}.exe"), url, md5, &|_| ()).unwrap();
                });
            }
        });
        fs::remove_dir_all(root).unwrap();
    }
}
