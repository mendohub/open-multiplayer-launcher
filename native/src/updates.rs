//! New versions of this launcher, from the releases of its own repository. The
//! user decides: either each time, or once and for all in the settings.

use std::fs;
use std::path::{Path, PathBuf};
use std::process::Command;
use std::rc::Rc;
use std::time::Duration;

use log::{info, warn};
use slint::{ComponentHandle, SharedString};

use crate::errors::*;
use crate::github::{self, Asset, Release};
use crate::{args, files, samp, with_ui, App, Dialog, MainWindow, Notice, Ui, Update};

/// The file that a release has to have.
const FILE_NAME: &str = "omp-launcher.exe";
const MAX_NOTES_LEN: usize = 3000;

pub struct NewVersion {
    name: String,
    notes: String,
    file: Asset,
}

/// Of a tag like `v1.2.0` or `1.2`.
fn parse_version(tag: &str) -> Option<[u32; 3]> {
    let mut version = [0; 3];
    let parts: Vec<_> = tag.trim_start_matches(['v', 'V']).split('.').collect();
    if parts.len() > version.len() {
        return None;
    }
    for (number, part) in version.iter_mut().zip(parts) {
        *number = part.parse().ok()?;
    }
    Some(version)
}

/// What a release has, when it is newer than that version.
fn newer(release: &Release, current: &str) -> Option<NewVersion> {
    let version = parse_version(&release.tag_name)?;
    if Some(version) <= parse_version(current) {
        return None;
    }
    let file = release.asset(|name| name == FILE_NAME)?;
    if file.sha256().is_none() {
        warn!("The file of {} has no checksum", release.tag_name);
        return None;
    }
    Some(NewVersion {
        name: version.map(|number| number.to_string()).join("."),
        notes: readable(release.body.as_deref().unwrap_or_default()),
        file: file.clone(),
    })
}

fn find() -> Result<Option<NewVersion>> {
    let release = github::latest(github::LAUNCHER)?;
    let found = release.and_then(|release| newer(&release, env!("CARGO_PKG_VERSION")));
    // The number inside of it was not changed: it would be installed forever.
    let is_this_one = |found: &NewVersion| {
        let exe = std::env::current_exe().and_then(|exe| files::sha256_of(&exe));
        exe.is_ok_and(|sha256| found.file.sha256() == Some(sha256.as_str()))
    };
    Ok(found.filter(|found| !is_this_one(found)))
}

/// The notes are written with the marks of GitHub, which are not shown.
pub fn readable(notes: &str) -> String {
    let mut text = String::new();
    for line in notes.lines() {
        let line = line.trim_end().trim_start_matches('#').replace("**", "").replace('`', "");
        let content = line.trim_start();
        let item = content.strip_prefix("- ").or_else(|| content.strip_prefix("* "));
        match item {
            Some(item) => {
                text.push_str(&line[..line.len() - content.len()]);
                text.push_str("• ");
                text.push_str(item);
            }
            None => text.push_str(content),
        }
        text.push('\n');
    }
    let text: String = text.chars().filter(|c| *c == '\n' || !c.is_control()).collect();
    text.trim().chars().take(MAX_NOTES_LEN).collect()
}

/// Leaves the new version in the place of this one, which keeps running from
/// a file with another name until it is closed.
fn install(file: &Asset, exe: &Path, progress: &dyn Fn(f32)) -> Result<()> {
    let new = samp::with_suffix(exe, ".new");
    file.download(github::LAUNCHER, &new, progress)?;
    let result = replace(exe, &new);
    if result.is_err() {
        let _ = fs::remove_file(new);
    }
    result
}

fn replace(exe: &Path, new: &Path) -> Result<()> {
    if samp::entry_point(new).is_none() {
        return Err(LauncherError::InvalidInput("The new version is not a program".to_string()));
    }
    let old = old_name(exe);
    if old.exists() {
        fs::remove_file(&old)?;
    }
    fs::rename(exe, &old)?;
    if let Err(error) = fs::rename(new, exe) {
        let _ = fs::rename(&old, exe);
        return Err(error.into());
    }
    Ok(())
}

fn old_name(exe: &Path) -> PathBuf {
    samp::with_suffix(exe, ".old")
}

/// Deletes the previous version, which may still be closing.
pub fn remove_old() {
    let Ok(old) = std::env::current_exe().map(|exe| old_name(&exe)) else { return };
    if !old.exists() || fs::remove_file(&old).is_ok() {
        return;
    }
    std::thread::spawn(move || {
        for _ in 0..20 {
            if fs::remove_file(&old).is_ok() {
                return;
            }
            std::thread::sleep(Duration::from_millis(500));
        }
        warn!("Could not delete {}", old.display());
    });
}

pub fn connect(window: &MainWindow, ui: &Rc<Ui>) {
    let handler = ui.clone();
    window.on_open_update(move || {
        let Some(window) = handler.window.upgrade() else { return };
        if window.get_update().ready {
            handler.restart();
        } else {
            window.set_dialog(Dialog::Update);
        }
    });
    let handler = ui.clone();
    window.on_install_update(move || handler.install_update(true));
}

/// Asks GitHub, without blocking the window. Without a connection there is
/// nothing to tell: the launcher works the same.
pub fn check() {
    std::thread::spawn(|| match find() {
        Ok(Some(found)) => with_ui(move |ui| ui.update_found(found)),
        Ok(None) => {}
        Err(error) => warn!("Could not look for a new version: {error}"),
    });
}

impl Ui {
    fn change_update(&self, change: impl FnOnce(&mut Update)) {
        let Some(window) = self.window.upgrade() else { return };
        let mut update = window.get_update();
        change(&mut update);
        window.set_update(update);
    }

    fn update_found(&self, found: NewVersion) {
        info!("There is a new version: {}", found.name);
        self.change_update(|update| {
            update.version = found.name.into();
            update.notes = found.notes.into();
        });
        let is_automatic = {
            let mut state = self.state.borrow_mut();
            state.new_version = Some(found.file);
            state.store.data.auto_update_launcher
        };
        if is_automatic {
            self.install_update(false);
        }
    }

    /// The one that the user asks for is opened as soon as it is ready. The
    /// automatic one waits for the next time.
    pub fn install_update(&self, opens: bool) {
        let Some(window) = self.window.upgrade() else { return };
        let update = window.get_update();
        if update.running || update.ready {
            return;
        }
        let Some(file) = self.state.borrow().new_version.clone() else { return };
        self.change_update(|update| {
            update.running = true;
            update.progress = 0.0;
            update.error = SharedString::new();
            update.needs_admin = false;
        });
        std::thread::spawn(move || {
            let progress = |done| {
                with_ui(move |ui| ui.change_update(|update| update.progress = done));
            };
            let exe = std::env::current_exe().map_err(LauncherError::from);
            let result = exe.and_then(|exe| install(&file, &exe, &progress));
            with_ui(move |ui| ui.update_installed(result, opens));
        });
    }

    fn update_installed(&self, result: Result<()>, opens: bool) {
        let Some(window) = self.window.upgrade() else { return };
        let texts = window.global::<App>().get_texts();
        self.change_update(|update| {
            update.running = false;
            update.ready = result.is_ok();
            let Err(error) = &result else { return };
            warn!("Could not update the launcher: {error}");
            update.needs_admin = matches!(error, LauncherError::AccessDenied(_));
            update.error = match error {
                LauncherError::AccessDenied(_) => texts.error_update_admin,
                LauncherError::Network(_) => texts.error_update_download,
                _ => texts.error_update,
            };
        });
        if result.is_err() {
            return;
        }
        if window.get_dialog() == Dialog::Update {
            window.set_dialog(Dialog::None);
        }
        if !opens || !self.restart() {
            self.show_toast(Notice::Done, |texts| texts.done_update);
        }
    }

    /// Opens the launcher again, or the version that took the place of this
    /// one. Not while something depends on this one.
    pub fn restart(&self) -> bool {
        if self.is_installing() {
            self.show_toast(Notice::Warning, |texts| texts.error_installing);
            return false;
        }
        if self.blocked_by_game() {
            return false;
        }
        self.state.borrow_mut().save();
        // This one is still open for a moment.
        let result = std::env::current_exe()
            .and_then(|exe| Command::new(exe).arg(args::NEW_INSTANCE).spawn());
        match result {
            Ok(_) => {
                let _ = slint::quit_event_loop();
                true
            }
            Err(error) => {
                warn!("Could not open the launcher again: {error}");
                false
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn release(tag: &str, file: &str) -> Release {
        let digest = format!("sha256:{}", "a".repeat(64));
        Release {
            tag_name: tag.to_string(),
            assets: vec![github::tests::asset(file, &digest, "")],
            ..Default::default()
        }
    }

    #[test]
    fn only_offers_newer_versions() {
        let offered =
            |tag: &str, file: &str| newer(&release(tag, file), "1.9.0").map(|version| version.name);
        assert_eq!(offered("v1.10.0", FILE_NAME).as_deref(), Some("1.10.0"));
        assert_eq!(offered("2", FILE_NAME).as_deref(), Some("2.0.0"));
        assert_eq!(offered("v1.9.0", FILE_NAME), None);
        assert_eq!(offered("v1.8.9", FILE_NAME), None);
        assert_eq!(offered("beta", FILE_NAME), None);
        assert_eq!(offered("v1.10.0.1", FILE_NAME), None);
        assert_eq!(offered("v2.0.0", "omp-launcher.msi"), None);
        assert!(parse_version(env!("CARGO_PKG_VERSION")).is_some());
    }

    #[test]
    fn notes_have_no_marks() {
        let notes = "## New\r\n- **Mods** tab\n  * `cleo`\n\nBye\u{7}\n";
        assert_eq!(readable(notes), "New\n• Mods tab\n  • cleo\n\nBye");
        assert_eq!(readable(&"a".repeat(MAX_NOTES_LEN * 2)).len(), MAX_NOTES_LEN);
    }

    #[test]
    fn only_a_program_takes_the_place_of_another() {
        let dir = std::env::temp_dir().join(format!("omp-launcher-swap-{}", std::process::id()));
        fs::create_dir_all(&dir).unwrap();
        let (exe, new) = (dir.join("launcher.exe"), dir.join("launcher.exe.new"));
        fs::write(&exe, "old").unwrap();
        fs::write(&new, "<html>").unwrap();
        assert!(replace(&exe, &new).is_err());
        assert_eq!(fs::read(&exe).unwrap(), b"old");

        let program = fs::read(std::env::current_exe().unwrap()).unwrap();
        for _ in 0..2 {
            fs::write(&new, &program).unwrap();
            replace(&exe, &new).unwrap();
        }
        assert!(fs::read(&exe).unwrap() == program && old_name(&exe).exists() && !new.exists());
        fs::remove_dir_all(dir).unwrap();
    }
}
