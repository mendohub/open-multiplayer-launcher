//! Makes a profile with a copy of the game of another one, to try things in it
//! without changing the first one.

use std::collections::HashSet;
use std::fs::{self, File};
use std::io::{Read, Write};
use std::os::windows::ffi::OsStrExt;
use std::path::{Path, PathBuf};
use std::rc::Rc;
use std::sync::atomic::{AtomicBool, Ordering};

use log::{info, warn};
use slint::{ComponentHandle, SharedString};
use windows_sys::Win32::Storage::FileSystem::GetDiskFreeSpaceExW;

use crate::constants::*;
use crate::errors::*;
use crate::store::Profile;
use crate::texts::Language;
use crate::{game, profiles, settings, with_ui, App, CloneStatus, Dialog, MainWindow, Notice, Ui};

const BUFFER_SIZE: usize = 1024 * 1024;

/// Only one is made at a time.
static CANCELLED: AtomicBool = AtomicBool::new(false);

#[derive(Debug)]
enum Failure {
    Cancelled,
    /// It exists and has something, or it is inside of the game.
    Place,
    Space,
    Other(LauncherError),
}

impl<E: Into<LauncherError>> From<E> for Failure {
    fn from(error: E) -> Self {
        Self::Other(error.into())
    }
}

/// Everything that a game has, from its folder.
#[derive(Default)]
struct Content {
    dirs: Vec<PathBuf>,
    files: Vec<(PathBuf, u64)>,
}

impl Content {
    fn of(game_dir: &Path) -> std::io::Result<Self> {
        let root = game_dir.canonicalize()?;
        let mut content = Self::default();
        let mut links = HashSet::new();
        let mut pending = vec![PathBuf::new()];
        while let Some(dir) = pending.pop() {
            for entry in fs::read_dir(game_dir.join(&dir))? {
                let entry = entry?;
                let path = dir.join(entry.file_name());
                let is_link = entry.file_type()?.is_symlink();
                // Of what a link leads to, which is copied as if it was there.
                let Ok(found) = fs::metadata(entry.path()) else {
                    warn!("{} leads to nothing, and is not copied", path.display());
                    continue;
                };
                if found.is_file() {
                    content.files.push((path, found.len()));
                    continue;
                }
                if is_link {
                    let target = entry.path().canonicalize()?;
                    // It would never end.
                    if root.starts_with(&target) || !links.insert(target) {
                        warn!("{} is a link to its own folder", path.display());
                        continue;
                    }
                }
                content.dirs.push(path.clone());
                pending.push(path);
            }
        }
        // The last one: without it, what is there is not taken for a game.
        content.files.sort_by_key(|(path, _)| path.as_os_str() == GTA_SA_EXECUTABLE);
        Ok(content)
    }

    fn size(&self) -> u64 {
        self.files.iter().map(|(_, size)| size).sum()
    }
}

/// What was created, to delete only that if it cannot be finished.
#[derive(Default)]
struct Created {
    dirs: Vec<PathBuf>,
    files: Vec<PathBuf>,
}

impl Created {
    fn create_dir(&mut self, dir: PathBuf) -> std::io::Result<()> {
        if !dir.is_dir() {
            fs::create_dir(&dir)?;
            self.dirs.push(dir);
        }
        Ok(())
    }

    fn undo(self) {
        for file in self.files {
            if let Err(error) = fs::remove_file(&file) {
                warn!("Could not delete {}: {error}", file.display());
            }
        }
        for dir in self.dirs.into_iter().rev() {
            // Only works in empty folders.
            let _ = fs::remove_dir(dir);
        }
    }
}

/// The closest folder that exists.
fn existing(dir: &Path) -> Option<&Path> {
    dir.ancestors().find(|dir| dir.is_dir())
}

fn is_free_place(from: &Path, to: &Path) -> bool {
    let is_empty = match fs::read_dir(to) {
        Ok(mut entries) => entries.next().is_none(),
        Err(_) => !to.exists(),
    };
    let is_inside = existing(to)
        .and_then(|dir| dir.canonicalize().ok())
        .zip(from.canonicalize().ok())
        .is_none_or(|(to, from)| to.starts_with(from));
    let has_dots = to.components().any(|part| matches!(part, std::path::Component::ParentDir));
    to.is_absolute() && is_empty && !is_inside && !has_dots
}

/// For this user, in the disk of that folder.
fn free_space(dir: &Path) -> Option<u64> {
    let dir: Vec<u16> = existing(dir)?.as_os_str().encode_wide().chain(Some(0)).collect();
    let mut free = 0;
    // SAFETY: the text ends in zero, and it only writes the number.
    let is_known = unsafe {
        GetDiskFreeSpaceExW(dir.as_ptr(), &mut free, std::ptr::null_mut(), std::ptr::null_mut())
    };
    (is_known != 0).then_some(free)
}

fn copy_game(
    from: &Path,
    to: &Path,
    is_cancelled: &dyn Fn() -> bool,
    progress: &dyn Fn(f32),
) -> std::result::Result<(), Failure> {
    if !game::has_game(from) {
        return Err(LauncherError::NotFound(GTA_SA_EXECUTABLE.to_string()).into());
    }
    if !is_free_place(from, to) {
        return Err(Failure::Place);
    }
    let content = Content::of(from)?;
    if free_space(to).is_some_and(|free| free < content.size()) {
        return Err(Failure::Space);
    }
    let mut created = Created::default();
    let result = copy_content(&content, from, to, &mut created, is_cancelled, progress);
    if result.is_err() {
        created.undo();
    }
    result
}

fn copy_content(
    content: &Content,
    from: &Path,
    to: &Path,
    created: &mut Created,
    is_cancelled: &dyn Fn() -> bool,
    progress: &dyn Fn(f32),
) -> std::result::Result<(), Failure> {
    let missing: Vec<_> = to.ancestors().take_while(|dir| !dir.is_dir()).collect();
    for dir in missing.into_iter().rev() {
        created.create_dir(dir.to_owned())?;
    }
    for dir in &content.dirs {
        created.create_dir(to.join(dir))?;
    }
    let total = content.size().max(1);
    let (mut copied, mut shown) = (0, 0);
    let mut buffer = vec![0; BUFFER_SIZE];
    for (path, _) in &content.files {
        let target = to.join(path);
        let mut source = File::open(from.join(path))?;
        let mut file = File::options().write(true).create_new(true).open(&target)?;
        created.files.push(target);
        loop {
            if is_cancelled() {
                return Err(Failure::Cancelled);
            }
            let read = source.read(&mut buffer)?;
            if read == 0 {
                break;
            }
            file.write_all(&buffer[..read])?;
            copied += read as u64;
            let percent = copied * 100 / total;
            if percent != shown {
                shown = percent;
                progress(percent.min(100) as f32 / 100.0);
            }
        }
        if let Ok(modified) = source.metadata().and_then(|found| found.modified()) {
            let _ = file.set_modified(modified);
        }
    }
    Ok(())
}

/// Next to the game, with a name that nothing has.
fn suggest(game_dir: &Path, suffix: &str) -> PathBuf {
    let name = game_dir.file_name().unwrap_or_default().to_string_lossy();
    let mut names = (1..100).map(|number| match number {
        1 => format!("{name} - {suffix}"),
        _ => format!("{name} - {suffix} {number}"),
    });
    let free = names.find(|name| !game_dir.with_file_name(name).exists());
    game_dir.with_file_name(free.unwrap_or_default())
}

pub fn connect(window: &MainWindow, ui: &Rc<Ui>) {
    let handler = ui.clone();
    window.on_ask_clone(move |index| handler.ask_clone(index as usize));
    window.on_browse_clone(|| {
        settings::pick_folder(|ui, dir| {
            let Some(window) = ui.window.upgrade() else { return };
            let is_empty = fs::read_dir(&dir).is_ok_and(|mut entries| entries.next().is_none());
            // Among other things, it needs a folder of its own.
            let previous = PathBuf::from(window.get_clone_dir().as_str());
            let dir = match previous.file_name().filter(|_| !is_empty) {
                Some(name) => dir.join(name),
                None => dir,
            };
            window.set_clone_dir(dir.to_string_lossy().as_ref().into());
            ui.update_clone(|status| status.error = SharedString::new());
            ui.refresh_free_space();
        });
    });
    let handler = ui.clone();
    window.on_start_clone(move || handler.start_clone());
    window.on_cancel_clone(|| CANCELLED.store(true, Ordering::Relaxed));
}

impl Ui {
    fn update_clone(&self, change: impl FnOnce(&mut CloneStatus)) {
        let Some(window) = self.window.upgrade() else { return };
        let mut status = window.get_clone_status();
        change(&mut status);
        window.set_clone_status(status);
    }

    fn refresh_free_space(&self) {
        let Some(window) = self.window.upgrade() else { return };
        let language = Language::from_code(&self.state.borrow().store.data.language);
        let free = free_space(Path::new(window.get_clone_dir().as_str()));
        self.update_clone(|status| {
            status.free = match free {
                Some(free) => profiles::format_size(free, language).into(),
                None => "-".into(),
            };
        });
    }

    fn ask_clone(&self, index: usize) {
        let Some(window) = self.window.upgrade() else { return };
        // It shows how the one in progress is going.
        if !window.get_clone_status().running {
            if self.is_installing() {
                return self.show_toast(Notice::Warning, |texts| texts.error_installing);
            }
            let texts = window.global::<App>().get_texts();
            {
                let mut state = self.state.borrow_mut();
                let Some(profile) = state.store.data.profiles.get(index).cloned() else { return };
                let row = window.get_profiles();
                let size = slint::Model::row_data(&row, index).map(|row| row.size);
                let dir = PathBuf::from(&profile.game_dir);
                window.set_clone_name(slint::format!("{} ({})", profile.name, texts.copy_suffix));
                let target = suggest(&dir, &texts.copy_suffix);
                window.set_clone_dir(target.to_string_lossy().as_ref().into());
                window.set_clone_status(CloneStatus {
                    profile: profile.name.into(),
                    size: size.unwrap_or_default(),
                    progress: -1.0,
                    ..Default::default()
                });
                state.cloning = Some(dir);
            }
            self.refresh_free_space();
        }
        window.set_dialog(Dialog::Clone);
    }

    fn start_clone(&self) {
        let Some(window) = self.window.upgrade() else { return };
        // It would be changing its files.
        if window.get_clone_status().running || self.blocked_by_game() {
            return;
        }
        if self.is_installing() {
            return self.show_toast(Notice::Warning, |texts| texts.error_installing);
        }
        let Some(from) = self.state.borrow().cloning.clone() else { return };
        let to = window.get_clone_dir();
        let to = PathBuf::from(to.trim().trim_matches('"'));
        let name = match profiles::clean_name(&window.get_clone_name()) {
            name if name.is_empty() => profiles::folder_name(&to),
            name => name,
        };
        self.update_clone(|status| {
            status.running = true;
            status.progress = -1.0;
            status.error = SharedString::new();
        });
        CANCELLED.store(false, Ordering::Relaxed);
        info!("Cloning {} to {}", from.display(), to.display());
        std::thread::spawn(move || {
            let progress =
                |done| with_ui(move |ui| ui.update_clone(|status| status.progress = done));
            let is_cancelled = || CANCELLED.load(Ordering::Relaxed);
            let result = copy_game(&from, &to, &is_cancelled, &progress);
            with_ui(move |ui| ui.clone_finished(name, to, result));
        });
    }

    fn clone_finished(&self, name: String, dir: PathBuf, result: std::result::Result<(), Failure>) {
        let Some(window) = self.window.upgrade() else { return };
        self.update_clone(|status| {
            status.running = false;
            status.progress = -1.0;
        });
        match result {
            Ok(()) => {
                info!("Cloned to {}", dir.display());
                let game_dir = dir.to_string_lossy().into_owned();
                let custom_exe = {
                    let data = &mut self.state.borrow_mut().store.data;
                    data.profiles.push(Profile { name, game_dir: game_dir.clone() });
                    data.custom_exe.clone()
                };
                if window.get_dialog() == Dialog::Clone {
                    window.set_dialog(Dialog::None);
                }
                self.profiles_changed();
                profiles::check(vec![game_dir], &custom_exe);
                self.show_toast(Notice::Done, |texts| texts.done_profile_cloned);
            }
            Err(Failure::Cancelled) => {
                info!("The user cancelled the copy");
                self.show_toast(Notice::Removed, |texts| texts.done_clone_cancelled);
            }
            Err(failure) => {
                let texts = window.global::<App>().get_texts();
                info!("Cloning ended with {failure:?}");
                self.update_clone(|status| {
                    status.error = match failure {
                        Failure::Place => texts.error_clone_place,
                        Failure::Space => texts.error_clone_space,
                        Failure::Cancelled => SharedString::new(),
                        Failure::Other(error) => {
                            warn!("The profile could not be cloned: {error}");
                            texts.error_clone
                        }
                    };
                });
                window.set_dialog(Dialog::Clone);
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    struct Folder(PathBuf);

    impl Folder {
        fn new(name: &str) -> Self {
            let dir = std::env::temp_dir().join(format!("omp-clone-{name}-{}", std::process::id()));
            let _ = fs::remove_dir_all(&dir);
            fs::create_dir_all(dir.join("GTA/models/empty")).unwrap();
            fs::write(dir.join("GTA").join(GTA_SA_EXECUTABLE), "gta").unwrap();
            fs::write(dir.join("GTA/models/gta3.img"), vec![7; 3 * BUFFER_SIZE / 2]).unwrap();
            Self(dir)
        }

        fn dir(&self, name: &str) -> PathBuf {
            self.0.join(name)
        }
    }

    impl Drop for Folder {
        fn drop(&mut self) {
            let _ = fs::remove_dir_all(&self.0);
        }
    }

    #[test]
    fn copies_the_whole_game() {
        let folder = Folder::new("whole");
        let (from, to) = (folder.dir("GTA"), folder.dir("new/GTA ñ"));
        let shown = std::cell::Cell::new(0.0);
        copy_game(&from, &to, &|| false, &|done| {
            assert!(done > shown.replace(done));
        })
        .unwrap();
        assert_eq!(shown.get(), 1.0);
        assert!(game::has_game(&to) && to.join("models/empty").is_dir());
        let img = |dir: &Path| {
            let file = dir.join("models/gta3.img");
            (fs::metadata(&file).unwrap().modified().unwrap(), fs::read(file).unwrap())
        };
        assert!(img(&from) == img(&to));
        // It is there now.
        assert!(matches!(copy_game(&from, &to, &|| false, &|_| {}), Err(Failure::Place)));
    }

    #[test]
    fn leaves_nothing_behind_when_it_is_cancelled() {
        let folder = Folder::new("cancel");
        let from = folder.dir("GTA");
        let shown = std::cell::Cell::new(0.0);
        let cancel = |to: &Path| {
            shown.set(0.0);
            copy_game(&from, to, &|| shown.get() > 0.0, &|done| shown.set(done))
        };
        assert!(matches!(cancel(&folder.dir("a/b")), Err(Failure::Cancelled)));
        assert!(!folder.dir("a").exists());
        // The empty folder of the user stays.
        fs::create_dir(folder.dir("mine")).unwrap();
        assert!(matches!(cancel(&folder.dir("mine")), Err(Failure::Cancelled)));
        assert_eq!(fs::read_dir(folder.dir("mine")).unwrap().count(), 0);
    }

    #[test]
    fn only_uses_places_that_are_free() {
        let folder = Folder::new("place");
        let from = folder.dir("GTA");
        assert!(is_free_place(&from, &folder.dir("other")));
        assert!(is_free_place(&from, &folder.dir("GTA 2")));
        for name in ["GTA", "GTA/copy", "gta/a/b", "other/../GTA/copy", ""] {
            assert!(!is_free_place(&from, &folder.dir(name)), "{name}");
        }
        assert!(!is_free_place(&from, Path::new("relative")));
        assert!(free_space(&folder.dir("other/one")).unwrap() > 0);

        assert_eq!(suggest(&from, "copy"), folder.dir("GTA - copy"));
        fs::create_dir(folder.dir("GTA - copy")).unwrap();
        assert_eq!(suggest(&from, "copy"), folder.dir("GTA - copy 2"));
    }
}
