//! The profiles: several copies of the game to choose from, each one with its
//! name, and the SA-MP that they have.

use std::path::{Path, PathBuf};
use std::rc::Rc;

use log::warn;
use slint::{ComponentHandle, SharedString};

use crate::errors::LauncherError;
use crate::files::ClientFiles;
use crate::samp::{self, Installed, INSTALLABLE, VERSIONS};
use crate::store::{Data, Profile};
use crate::texts::Language;
use crate::{
    game, join, settings, with_ui, App, Choice, Dialog, Install, MainWindow, Notice, ProfileRow,
    Texts, Ui,
};

const MAX_NAME_LEN: usize = 40;

/// What is known about a game folder.
#[derive(Clone)]
pub struct Details {
    has_game: bool,
    /// SA-MP does not work with its executable.
    wrong_exe: bool,
    samp: Installed,
    /// `None` until it is measured.
    size: Option<u64>,
}

impl Data {
    pub fn active_profile(&self) -> Option<usize> {
        self.profiles.iter().position(|profile| profile.game_dir == self.game_dir)
    }

    fn profile_of(&self, dir: &Path) -> Option<usize> {
        self.profiles.iter().position(|profile| is_same_dir(Path::new(&profile.game_dir), dir))
    }

    /// Plays with the game of that folder, which gets a profile if it has none.
    pub fn use_game_dir(&mut self, dir: &Path) {
        let index = self.profile_of(dir).unwrap_or_else(|| {
            let game_dir = dir.to_string_lossy().into_owned();
            self.profiles.push(Profile { name: folder_name(dir), game_dir });
            self.profiles.len() - 1
        });
        self.game_dir = self.profiles[index].game_dir.clone();
    }

    fn move_profile(&mut self, from: usize, to: usize) {
        if from < self.profiles.len() && to < self.profiles.len() {
            let profile = self.profiles.remove(from);
            self.profiles.insert(to, profile);
        }
    }

    fn remove_profile(&mut self, index: usize) {
        let was_active = self.active_profile() == Some(index);
        let removed = self.profiles.remove(index);
        self.move_own_profiles(&removed.game_dir, None);
        if was_active {
            self.game_dir = self.profiles.first().map(|p| p.game_dir.clone()).unwrap_or_default();
        }
    }
}

fn is_same_dir(a: &Path, b: &Path) -> bool {
    match (a.canonicalize(), b.canonicalize()) {
        (Ok(a), Ok(b)) => a == b,
        _ => a == b,
    }
}

pub fn folder_name(dir: &Path) -> String {
    dir.file_name().map(|name| clean_name(&name.to_string_lossy())).unwrap_or_default()
}

pub fn clean_name(name: &str) -> String {
    let name: String = name.chars().filter(|c| !c.is_control()).take(MAX_NAME_LEN).collect();
    name.trim().to_string()
}

/// Size of everything in a folder. Links are not followed: what they lead to
/// is somewhere else, and could be the folder itself.
fn size_of(dir: &Path) -> u64 {
    let mut pending = vec![dir.to_path_buf()];
    let mut size = 0;
    while let Some(dir) = pending.pop() {
        let Ok(entries) = std::fs::read_dir(dir) else { continue };
        for entry in entries.flatten() {
            match entry.file_type() {
                Ok(kind) if kind.is_dir() => pending.push(entry.path()),
                Ok(kind) if kind.is_file() => size += entry.metadata().map_or(0, |file| file.len()),
                _ => {}
            }
        }
    }
    size
}

/// Like Windows shows it.
pub fn format_size(bytes: u64, language: Language) -> String {
    let megabytes = bytes as f64 / (1024.0 * 1024.0);
    if megabytes < 1000.0 {
        return format!("{megabytes:.0} MB");
    }
    let text = format!("{:.2} GB", megabytes / 1024.0);
    if language == Language::English {
        text
    } else {
        text.replace('.', ",")
    }
}

pub fn describe(installed: Installed, texts: &Texts) -> SharedString {
    match installed {
        Installed::No => texts.samp_missing.clone(),
        Installed::Original(index) => VERSIONS[index].name.into(),
        Installed::Modified(index) => {
            slint::format!("{} ({})", VERSIONS[index].name, texts.samp_modified)
        }
        Installed::Unknown => texts.samp_unknown.clone(),
    }
}

pub fn connect(window: &MainWindow, ui: &Rc<Ui>) {
    let handler = ui.clone();
    window.on_use_profile(move |index| {
        if handler.blocked_by_game() {
            return;
        }
        let name = {
            let data = &mut handler.state.borrow_mut().store.data;
            let Some(profile) = data.profiles.get(index as usize) else { return };
            data.game_dir = profile.game_dir.clone();
            profile.name.clone()
        };
        handler.profiles_changed();
        handler
            .show_toast(Notice::Done, |texts| slint::format!("{} {name}", texts.done_profile_used));
    });
    let handler = ui.clone();
    window.on_move_profile(move |from, to| {
        let (Ok(from), Ok(to)) = (usize::try_from(from), usize::try_from(to)) else { return };
        handler.state.borrow_mut().store.data.move_profile(from, to);
        handler.refresh_profiles();
        handler.save_later();
    });
    let handler = ui.clone();
    window.on_remove_profile(move || {
        if handler.blocked_by_game() {
            return;
        }
        let Some(window) = handler.window.upgrade() else { return };
        {
            let mut state = handler.state.borrow_mut();
            let Some(index) = state.editing_profile.take() else { return };
            state.store.data.remove_profile(index);
        }
        window.set_dialog(Dialog::None);
        handler.profiles_changed();
        handler.show_toast(Notice::Removed, |texts| texts.done_profile_removed);
    });
    let handler = ui.clone();
    window.on_edit_profile(move |index| handler.edit_profile(usize::try_from(index).ok()));
    window.on_browse_profile(|| {
        settings::pick_folder(|ui, dir| {
            let Some(window) = ui.window.upgrade() else { return };
            window.set_profile_dir(dir.to_string_lossy().as_ref().into());
            if window.get_profile_name().trim().is_empty() {
                window.set_profile_name(folder_name(&dir).into());
            }
            let missing = !game::has_game(&dir);
            let wrong_exe = game::has_wrong_exe(&dir, &ui.state.borrow().store.data.custom_exe);
            ui.show_error(|texts| match (missing, wrong_exe) {
                (true, _) => texts.error_no_game,
                (_, true) => texts.wrong_exe,
                _ => SharedString::new(),
            });
        });
    });
    let handler = ui.clone();
    window.on_save_profile(move || handler.save_profile());
    let handler = ui.clone();
    window.on_open_install(move |index| handler.open_install(index as usize));
    let handler = ui.clone();
    window.on_install(move |choice| handler.install(choice as usize));
    let handler = ui.clone();
    window.on_install_as_admin(move || handler.restart_as_admin());
}

impl Ui {
    /// Gives a profile to the game folder that was written or saved before.
    pub fn adopt_game_dir(&self) {
        {
            let data = &mut self.state.borrow_mut().store.data;
            let dir = PathBuf::from(&data.game_dir);
            if data.active_profile().is_some() || !game::has_game(&dir) {
                return;
            }
            data.use_game_dir(&dir);
        }
        self.profiles_changed();
    }

    /// Shows and saves them.
    pub fn profiles_changed(&self) {
        self.refresh_profiles();
        self.check_mods();
        self.save_later();
    }

    pub fn refresh_profiles(&self) {
        let Some(window) = self.window.upgrade() else { return };
        let texts = window.global::<App>().get_texts();
        let state = self.state.borrow();
        let data = &state.store.data;
        let language = Language::from_code(&data.language);
        let active = data.active_profile();
        let rows = data.profiles.iter().enumerate().map(|(index, profile)| {
            let details = state.game_details.get(&profile.game_dir);
            let size = details.and_then(|details| details.size);
            ProfileRow {
                title: slint::format!("{} {}", texts.profile, index + 1),
                name: profile.name.as_str().into(),
                path: profile.game_dir.as_str().into(),
                size: match size {
                    Some(size) => format_size(size, language).into(),
                    None => texts.measuring.clone(),
                },
                samp: details.map(|d| describe(d.samp, &texts)).unwrap_or_default(),
                has_samp: details.is_none_or(|details| details.samp != Installed::No),
                has_game: details.is_none_or(|details| details.has_game),
                wrong_exe: details.is_some_and(|details| details.wrong_exe),
                active: active == Some(index),
            }
        });
        self.profiles.set_vec(rows.collect::<Vec<_>>());
    }

    /// Looks again at every game folder, without blocking the window.
    pub fn check_profiles(&self) {
        let state = self.state.borrow();
        let dirs = state.store.data.profiles.iter().map(|profile| profile.game_dir.clone());
        check(dirs.collect(), &state.store.data.custom_exe);
    }

    /// `None` to create one.
    fn edit_profile(&self, index: Option<usize>) {
        if index.is_some() && self.blocked_by_game() {
            return;
        }
        let Some(window) = self.window.upgrade() else { return };
        {
            let mut state = self.state.borrow_mut();
            let profile = index.and_then(|index| state.store.data.profiles.get(index)).cloned();
            state.editing_profile = index.filter(|_| profile.is_some());
            let profile = profile.unwrap_or_default();
            window.set_profile_is_new(state.editing_profile.is_none());
            window.set_profile_name(profile.name.into());
            window.set_profile_dir(profile.game_dir.into());
        }
        window.set_dialog_error(SharedString::new());
        window.set_dialog(Dialog::Profile);
    }

    fn save_profile(&self) {
        let Some(window) = self.window.upgrade() else { return };
        let is_new = self.state.borrow().editing_profile.is_none();
        if !is_new && self.blocked_by_game() {
            return;
        }
        let dir = window.get_profile_dir();
        let dir = Path::new(dir.trim().trim_matches('"'));
        if !dir.is_absolute() || !game::has_game(dir) {
            return self.show_error(|texts| texts.error_no_game);
        }
        let name = match clean_name(&window.get_profile_name()) {
            name if name.is_empty() => folder_name(dir),
            name => name,
        };
        let game_dir = dir.to_string_lossy().into_owned();
        let is_duplicate = {
            let state = self.state.borrow();
            let other = state.store.data.profile_of(dir);
            other.is_some() && other != state.editing_profile
        };
        if is_duplicate {
            return self.show_error(|texts| texts.error_profile_exists);
        }
        {
            let mut state = self.state.borrow_mut();
            let editing = state.editing_profile.take();
            let data = &mut state.store.data;
            let active = data.active_profile();
            let profile = Profile { name, game_dir: game_dir.clone() };
            match editing.and_then(|index| data.profiles.get_mut(index)) {
                Some(edited) => {
                    let previous = std::mem::replace(edited, profile);
                    data.move_own_profiles(&previous.game_dir, Some(&game_dir));
                }
                None => data.profiles.push(profile),
            }
            // The first one is used right away.
            if active.is_none() || active == editing {
                data.game_dir = game_dir.clone();
            }
        }
        window.set_dialog(Dialog::None);
        self.profiles_changed();
        self.show_toast(Notice::Done, |texts| {
            if is_new {
                texts.done_profile_added
            } else {
                texts.done_profile_saved
            }
        });
        check(vec![game_dir], &self.state.borrow().store.data.custom_exe);
    }

    fn open_install(&self, index: usize) {
        let Some(window) = self.window.upgrade() else { return };
        // It shows how the one in progress is going.
        if !window.get_install_status().running {
            if self.blocked_by_game() {
                return;
            }
            let texts = window.global::<App>().get_texts();
            let mut state = self.state.borrow_mut();
            let Some(profile) = state.store.data.profiles.get(index).cloned() else { return };
            let dir = PathBuf::from(&profile.game_dir);
            let installed = samp::installed(&dir);
            let versions = INSTALLABLE.map(|version| Choice {
                name: VERSIONS[version].name.into(),
                selected: installed == Installed::Original(version),
            });
            window.set_install_status(Install {
                profile: profile.name.into(),
                current: describe(installed, &texts),
                has_samp: installed != Installed::No,
                wrong_exe: game::has_wrong_exe(&dir, &state.store.data.custom_exe),
                versions: versions.as_slice().into(),
                progress: -1.0,
                ..Default::default()
            });
            state.installing_in = Some(dir);
        }
        window.set_dialog(Dialog::Install);
    }

    fn install(&self, choice: usize) {
        let Some(window) = self.window.upgrade() else { return };
        if self.blocked_by_game() {
            return;
        }
        if window.get_mods_status().busy {
            return self.show_toast(Notice::Warning, |texts| texts.error_installing);
        }
        let Some(version) = INSTALLABLE.get(choice).map(|&index| &VERSIONS[index]) else { return };
        let mut status = window.get_install_status();
        let state = self.state.borrow();
        let Some(dir) = state.installing_in.clone().filter(|_| !status.running) else { return };
        status.running = true;
        status.progress = -1.0;
        status.error = SharedString::new();
        status.needs_admin = false;
        window.set_install_status(status);

        let files = ClientFiles::new(&state.store.dir);
        let custom_exe = state.store.data.custom_exe.clone();
        std::thread::spawn(move || {
            let progress = |done| {
                with_ui(move |ui| ui.update_install(|status| status.progress = done));
            };
            let result = samp::install(version, &dir, &files, &progress);
            check(vec![dir.to_string_lossy().into_owned()], &custom_exe);
            with_ui(move |ui| ui.install_finished(result.err()));
        });
    }

    fn update_install(&self, change: impl FnOnce(&mut Install)) {
        let Some(window) = self.window.upgrade() else { return };
        let mut status = window.get_install_status();
        change(&mut status);
        window.set_install_status(status);
    }

    fn install_finished(&self, error: Option<LauncherError>) {
        let Some(window) = self.window.upgrade() else { return };
        let texts = window.global::<App>().get_texts();
        self.update_install(|status| {
            status.running = false;
            status.progress = -1.0;
            let Some(error) = &error else { return };
            warn!("SA-MP could not be installed: {error}");
            status.needs_admin = matches!(error, LauncherError::AccessDenied(_));
            status.error = match error {
                LauncherError::AccessDenied(_) => texts.error_install_admin,
                LauncherError::InUse(_) => texts.error_install_in_use,
                LauncherError::Network(_) => texts.error_install_download,
                LauncherError::NotFound(_) => texts.error_no_game,
                _ => texts.error_install,
            };
        });
        if error.is_some() {
            window.set_dialog(Dialog::Install);
            return;
        }
        if window.get_dialog() == Dialog::Install {
            window.set_dialog(Dialog::None);
        }
        self.show_toast(Notice::Done, |texts| texts.done_installed);
    }

    pub fn restart_as_admin(&self) {
        if self.blocked_by_game() {
            return;
        }
        self.state.borrow_mut().save();
        if join::run_as_admin() {
            let _ = slint::quit_event_loop();
        }
    }
}

/// First what is quick to know, and then the sizes.
pub fn check(dirs: Vec<String>, custom_exe: &str) {
    let custom_exe = custom_exe.to_string();
    std::thread::spawn(move || {
        let show = |dir: &str, change: fn(&mut Details, Details), details: Details| {
            let dir = dir.to_string();
            with_ui(move |ui| {
                {
                    let mut state = ui.state.borrow_mut();
                    let known = state.game_details.entry(dir).or_insert(details.clone());
                    change(known, details);
                }
                ui.refresh_profiles();
            });
        };
        let look = |dir: &str| Details {
            has_game: game::has_game(Path::new(dir)),
            wrong_exe: game::has_wrong_exe(Path::new(dir), &custom_exe),
            samp: samp::installed(Path::new(dir)),
            size: None,
        };
        for dir in &dirs {
            let change = |known: &mut Details, new: Details| {
                *known = Details { size: known.size, ..new };
            };
            show(dir, change, look(dir));
        }
        for dir in &dirs {
            let details = Details { size: Some(size_of(Path::new(dir))), ..look(dir) };
            show(dir, |known, new| *known = new, details);
        }
    });
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_folder_in_use_always_has_a_profile() {
        let mut data = Data::default();
        data.use_game_dir(Path::new(r"C:\no-existe\GTA Lite"));
        data.use_game_dir(Path::new(r"C:\no-existe\GTA HD"));
        assert_eq!(data.profiles.len(), 2);
        assert_eq!((data.profiles[0].name.as_str(), data.active_profile()), ("GTA Lite", Some(1)));
        data.use_game_dir(Path::new(r"C:\no-existe\GTA Lite"));
        assert_eq!((data.profiles.len(), data.active_profile()), (2, Some(0)));

        // It is still the same one after moving them.
        data.move_profile(0, 1);
        assert_eq!((data.profiles[0].name.as_str(), data.active_profile()), ("GTA HD", Some(1)));
        data.move_profile(1, 0);
        data.move_profile(0, 2);
        assert_eq!((data.profiles[0].name.as_str(), data.active_profile()), ("GTA Lite", Some(0)));

        data.remove_profile(0);
        assert_eq!((data.profiles[0].name.as_str(), data.active_profile()), ("GTA HD", Some(0)));
        data.remove_profile(0);
        assert!(data.game_dir.is_empty() && data.active_profile().is_none());
    }

    #[test]
    fn finds_the_same_folder_with_another_spelling() {
        let dir = std::env::temp_dir();
        let upper = PathBuf::from(dir.to_string_lossy().to_uppercase());
        assert!(is_same_dir(&dir, &upper));
        assert!(!is_same_dir(&dir, Path::new(r"C:\no-existe")));
    }

    #[test]
    fn names_and_sizes_are_readable() {
        assert_eq!(clean_name(" GTA\n Lite "), "GTA Lite");
        assert_eq!(clean_name(&"a".repeat(100)).len(), MAX_NAME_LEN);
        assert_eq!(format_size(734_003_200, Language::Spanish), "700 MB");
        assert_eq!(format_size(5_046_586_573, Language::Spanish), "4,70 GB");
        assert_eq!(format_size(5_046_586_573, Language::English), "4.70 GB");
    }

    #[test]
    fn measures_a_folder() {
        let dir = std::env::temp_dir().join(format!("omp-launcher-size-{}", std::process::id()));
        std::fs::create_dir_all(dir.join("models/deep")).unwrap();
        std::fs::write(dir.join("a"), [0; 100]).unwrap();
        std::fs::write(dir.join("models/deep/b"), [0; 23]).unwrap();
        assert_eq!(size_of(&dir), 123);
        std::fs::remove_dir_all(dir).unwrap();
    }
}
