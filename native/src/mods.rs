//! The tab of the mods: shows the catalog, and what the game of the active
//! profile has of it.

use std::collections::{HashMap, HashSet};
use std::path::{Path, PathBuf};
use std::rc::Rc;
use std::time::{Duration, Instant};

use log::warn;
use slint::{ComponentHandle, Image, Model, SharedString, VecModel};

use crate::archives;
use crate::catalog::{self, Catalog, Category, Mod};
use crate::errors::*;
use crate::files::ClientFiles;
use crate::own_mods::{self, Refused};
use crate::packages::{self, Installed, Package};
use crate::samp::{self, VERSIONS};
use crate::texts::{self, Language};
use crate::{
    game, icons, with_ui, App, Dialog, MainWindow, ModAction, ModCategory, ModRow, ModState,
    ModsStatus, Notice, OwnMod, Texts, Ui, TAB_MODS,
};

/// The catalog is asked for again when it is older than this.
const CATALOG_AGE: Duration = Duration::from_secs(10 * 60);
/// While the window changes its size, the covers wait.
const COVERS_DELAY: Duration = Duration::from_millis(200);
/// Not an identifier of the catalog: the category of the mods that the user
/// installed from a file, and what waits for the notice before choosing one.
const OWN: &str = "own_";
/// How many folders and files of a mod are shown.
const MAX_SHOWN_FILES: usize = 10;
/// Like the one of `ModCard`.
const COVER_RADIUS: f32 = 5.0;

#[derive(Default)]
pub struct Mods {
    catalog: Vec<Mod>,
    categories: Vec<Category>,
    /// The one that is shown. Empty for all the mods.
    category: String,
    loaded: Option<Instant>,
    is_loading: bool,
    game: Game,
    /// By mod.
    covers: HashMap<String, Image>,
    /// In pixels of the screen.
    cover_size: (u32, u32),
    /// Only the last covers that were asked for are used.
    covers_request: u32,
    /// The one to install if the notice is accepted.
    waiting: String,
    /// Automatic updates that were already tried.
    tried: HashSet<String>,
    /// The file that the user is being asked about, and the game for it.
    own: Option<(own_mods::OwnMod, PathBuf)>,
}

/// What the game of a profile has.
#[derive(Default, Clone)]
struct Game {
    dir: PathBuf,
    exists: bool,
    /// `None` when it is not known.
    samp: Option<&'static str>,
    installed: Vec<(Installed, bool)>,
    /// Mods that something else installed.
    detected: HashSet<String>,
}

impl Game {
    fn look(dir: PathBuf, catalog: &[Mod]) -> Self {
        let has_all = |found: &&Mod| {
            let files = &found.info.detect;
            !files.is_empty() && files.iter().all(|file| dir.join(file).exists())
        };
        let samp = samp_of(&dir);
        let exists = game::has_game(&dir);
        Self {
            exists,
            samp,
            installed: if exists { packages::installed(&dir) } else { Vec::new() },
            detected: catalog.iter().filter(has_all).map(|found| found.id.clone()).collect(),
            dir,
        }
    }

    fn find(&self, id: &str) -> Option<&(Installed, bool)> {
        self.installed.iter().find(|(installed, _)| installed.id == id)
    }

    /// What the launcher put in the game and is working there.
    fn enabled(&self) -> impl Iterator<Item = &Installed> {
        self.installed.iter().map(|(installed, _)| installed).filter(|i| !i.disabled)
    }

    fn is_enabled(&self, id: &str) -> bool {
        self.enabled().any(|installed| installed.id == id)
    }

    fn is_disabled(&self, id: &str) -> bool {
        self.find(id).is_some_and(|(installed, _)| installed.disabled)
    }
}

/// The version of SA-MP of a game. `None` when it is not known.
fn samp_of(game_dir: &Path) -> Option<&'static str> {
    match samp::installed(game_dir) {
        samp::Installed::Original(index) | samp::Installed::Modified(index) => {
            Some(VERSIONS[index].name)
        }
        _ => None,
    }
}

impl Mods {
    /// The installed pack that put that mod in the game.
    fn pack_with(&self, id: &str) -> Option<&Installed> {
        let files = &self.catalog.iter().find(|found| found.id == id)?.info.detect;
        let is_pack = |id: &str| self.catalog.iter().any(|other| other.id == id && other.info.pack);
        self.game.enabled().find(|other| {
            other.id != id
                && is_pack(&other.id)
                && !files.is_empty()
                && files.iter().all(|file| other.has(file))
        })
    }

    /// The game has it, whoever put it there. Its version does not matter: the
    /// one that the user chose is not replaced because another mod needs it.
    fn has(&self, id: &str) -> bool {
        self.game.is_enabled(id) || self.pack_with(id).is_some() || self.is_own(id)
    }

    /// The user put it in the game without the launcher.
    fn is_own(&self, id: &str) -> bool {
        self.game.detected.contains(id)
            && self.game.find(id).is_none()
            && self.pack_with(id).is_none()
    }

    /// What has to be installed for a mod to work, itself the last, and what it
    /// needs that stays as the user has it.
    fn plan(&self, id: &str) -> std::result::Result<(Vec<Mod>, Vec<String>), String> {
        let ids = self.catalog.iter().map(|found| found.id.as_str());
        let present = ids.filter(|id| self.has(id)).collect();
        let wanted = catalog::with_requirements(&self.catalog, &present, id)?;
        let mut kept: Vec<&String> = Vec::new();
        for required in wanted.iter().flat_map(|found| &found.info.requires) {
            if required != id && self.is_own(required) && !kept.contains(&required) {
                kept.push(required);
            }
        }
        let kept = kept.into_iter().map(|id| self.name_of(id).to_string()).collect();
        Ok((wanted.into_iter().cloned().collect(), kept))
    }

    /// Installed mods that need that one, or something that only it has.
    fn users_of(&self, id: &str) -> Vec<&str> {
        let is_needed = |required: &String| {
            let pack = self.pack_with(required);
            if required == id {
                pack.is_none()
            } else {
                pack.is_some_and(|pack| pack.id == id) && !self.game.is_enabled(required)
            }
        };
        let users = self
            .game
            .enabled()
            .filter(|other| other.id != id && other.requires.iter().any(is_needed));
        users.map(|other| other.name.as_str()).collect()
    }

    /// The disabled ones that have to be enabled for that one to work, itself
    /// the last.
    fn disabled_with(&self, id: &str) -> Vec<String> {
        let mut found = Vec::new();
        let mut pending = vec![id];
        while let Some(id) = pending.pop() {
            let installed = self.game.find(id).map(|(installed, _)| installed);
            let Some(installed) = installed.filter(|i| i.disabled) else { continue };
            if !found.contains(&installed.id) {
                found.push(installed.id.clone());
                pending.extend(installed.requires.iter().map(String::as_str));
            }
        }
        found.reverse();
        found
    }

    /// There is another package, which has something for the SA-MP of the game.
    fn is_outdated(&self, found: &Mod) -> bool {
        found.info.variant_for(self.game.samp).is_some()
            && self
                .game
                .find(&found.id)
                .is_some_and(|(installed, _)| found.package.sha256() != Some(&installed.sha256))
    }

    /// The SA-MP of the game was changed after installing it.
    fn is_for_other_samp(&self, found: &Mod) -> bool {
        let variant = found.info.variant_for(self.game.samp);
        let installed = self.game.find(&found.id);
        installed.is_some_and(|(installed, _)| variant.is_some_and(|v| v != installed.variant))
    }

    fn name_of<'a>(&'a self, id: &'a str) -> &'a str {
        self.catalog.iter().find(|found| found.id == id).map_or(id, |found| &found.info.name)
    }

    /// The ones of the catalog, and then the installed ones that left it.
    fn rows(&self, language: Language) -> Vec<ModRow> {
        let listed = self.catalog.iter().map(|found| {
            let installed = self.game.find(&found.id);
            let pack = self.pack_with(&found.id);
            let state = match installed {
                _ if pack.is_some() => ModState::Included,
                Some((installed, _)) if installed.disabled => ModState::Disabled,
                Some((_, false)) => ModState::Damaged,
                Some(_) if self.is_outdated(found) => ModState::Outdated,
                Some(_) if self.is_for_other_samp(found) => ModState::OtherSamp,
                Some(_) => ModState::Installed,
                None if self.game.detected.contains(&found.id) => ModState::Detected,
                None => ModState::Absent,
            };
            let is_available = found.info.variant_for(self.game.samp).is_some();
            let works = |samp| found.info.works_with(samp);
            let requires: Vec<_> = found.info.requires.iter().map(|id| self.name_of(id)).collect();
            ModRow {
                id: found.id.as_str().into(),
                name: found.info.name.as_str().into(),
                version: found.version.as_str().into(),
                installed_version: installed
                    .map(|(installed, _)| installed.version.as_str().into())
                    .unwrap_or_default(),
                author: found.info.author.as_str().into(),
                website: found.info.website.as_str().into(),
                description: found.info.description(language).into(),
                samp: found.info.samp.join(", ").into(),
                incompatible: !is_available || self.game.samp.is_some_and(|samp| !works(samp)),
                unavailable: !is_available,
                requires: requires.join(", ").into(),
                size: format_size(found.package.size, language).into(),
                cover: self.covers.get(&found.id).cloned().unwrap_or_default(),
                pack: pack.map(|pack| pack.name.as_str().into()).unwrap_or_default(),
                own: false,
                state,
            }
        });
        let is_listed = |id: &str| self.catalog.iter().any(|found| found.id == id);
        let others = self.game.installed.iter().filter(|(installed, _)| !is_listed(&installed.id));
        let others = others.map(|(installed, is_complete)| {
            let own = own_mods::is_own(&installed.id);
            ModRow {
                id: installed.id.as_str().into(),
                name: installed.name.as_str().into(),
                version: if own { "" } else { installed.version.as_str() }.into(),
                installed_version: installed.version.as_str().into(),
                own,
                state: match installed.disabled {
                    true => ModState::Disabled,
                    false if own && !is_complete => ModState::Damaged,
                    false => ModState::Unlisted,
                },
                ..Default::default()
            }
        });
        listed.chain(others).collect()
    }

    /// The last mod that was uploaded goes first. A new version does not move
    /// it, and the ones that left the catalog stay at the end.
    fn sort_by_upload(&self, rows: &mut [ModRow]) {
        let uploaded = |row: &ModRow| {
            let found = self.catalog.iter().find(|found| found.id == row.id.as_str());
            found.map(|found| found.uploaded.as_str())
        };
        rows.sort_by(|a, b| uploaded(b).cmp(&uploaded(a)));
    }

    /// Of the catalog, without the ones that have nothing to show.
    fn category_rows(&self, language: Language) -> Vec<ModCategory> {
        let categories = self.categories.iter().map(|category| {
            let mods = self.catalog.iter().filter(|found| category.mods.contains(&found.id));
            ModCategory {
                id: category.id.as_str().into(),
                name: category.name(language).into(),
                count: mods.count() as i32,
            }
        });
        let own = self.game.installed.iter().filter(|(i, _)| own_mods::is_own(&i.id));
        let own = ModCategory {
            id: OWN.into(),
            name: texts::load(language).own_category,
            count: own.count() as i32,
        };
        categories.chain([own]).filter(|category| category.count > 0).collect()
    }
}

fn format_size(bytes: u64, language: Language) -> String {
    let megabytes = bytes as f64 / (1024.0 * 1024.0);
    if megabytes < 0.95 {
        return format!("{} KB", bytes.div_ceil(1024));
    }
    let text = format!("{megabytes:.1} MB");
    if language == Language::English {
        text
    } else {
        text.replace('.', ",")
    }
}

pub fn connect(window: &MainWindow, ui: &Rc<Ui>) {
    let handler = ui.clone();
    window.on_ask_mod(move |row, action| handler.ask_mod(row, action));
    let handler = ui.clone();
    window.on_install_mod(move |id| handler.install_mod(&id));
    let handler = ui.clone();
    window.on_accept_mods_notice(move || handler.accept_mods_notice());
    let handler = ui.clone();
    window.on_choose_own_mod(move || handler.choose_own_mod());
    let handler = ui.clone();
    window.on_own_mod_renamed(move |name| handler.own_mod_renamed(&name));
    let handler = ui.clone();
    window.on_own_mod_closed(move || handler.state.borrow_mut().mods.own = None);
    let handler = ui.clone();
    window.on_install_own_mod(move || handler.install_own_mod());
    let handler = ui.clone();
    window.on_uninstall_mod(move |id| handler.uninstall_mod(&id));
    let handler = ui.clone();
    window.on_disable_mod(move |id| handler.disable_mod(&id));
    let handler = ui.clone();
    window.on_retry_mods(move || handler.load_catalog());
    let handler = ui.clone();
    window.on_choose_mod_category(move |id| {
        handler.state.borrow_mut().mods.category = id.into();
        handler.refresh_mods();
    });
    let handler = ui.clone();
    window.on_restart_as_admin(move || handler.restart_as_admin());
    let weak = window.as_weak();
    window.on_show_mod(move |row| {
        let Some(window) = weak.upgrade() else { return };
        window.set_shown_mod(row);
        window.set_dialog(Dialog::Mod);
    });
    let handler = ui.clone();
    window.on_covers_resized(move |width, height| {
        let Some(window) = handler.window.upgrade() else { return };
        let scale = window.window().scale_factor();
        let pixels = |size: f32| (size * scale).round().max(0.0) as u32;
        let size = (pixels(width), pixels(height));
        let previous = std::mem::replace(&mut handler.state.borrow_mut().mods.cover_size, size);
        if previous != size {
            handler.covers_timer.start(slint::TimerMode::SingleShot, COVERS_DELAY, || {
                with_ui(|ui| ui.load_covers());
            });
        }
    });
}

impl Ui {
    fn change_mods_status(&self, change: impl FnOnce(&mut ModsStatus)) {
        let Some(window) = self.window.upgrade() else { return };
        let mut status = window.get_mods_status();
        change(&mut status);
        window.set_mods_status(status);
    }

    /// The tab was opened.
    pub fn open_mods(&self) {
        self.check_mods();
        let is_recent = {
            let mods = &self.state.borrow().mods;
            mods.loaded.is_some_and(|loaded| loaded.elapsed() < CATALOG_AGE)
        };
        if is_recent {
            self.load_covers();
        } else {
            self.load_catalog();
        }
    }

    /// The covers are only in memory while they can be seen.
    pub fn leave_mods(&self) {
        {
            let mods = &mut self.state.borrow_mut().mods;
            mods.covers.clear();
            mods.covers_request += 1;
        }
        self.refresh_mods();
    }

    /// When the launcher opens, only if there is something to update.
    pub fn look_for_mod_updates(&self) {
        let game_dir = PathBuf::from(&self.state.borrow().store.data.game_dir);
        std::thread::spawn(move || {
            if game::has_game(&game_dir) && !packages::installed(&game_dir).is_empty() {
                with_ui(|ui| ui.load_catalog());
            }
        });
    }

    /// Something of the launcher is changing files of a game.
    pub fn is_installing(&self) -> bool {
        self.window.upgrade().is_some_and(|window| {
            window.get_install_status().running
                || window.get_components().running
                || window.get_clone_status().running
                || window.get_mods_status().busy
        })
    }

    fn load_catalog(&self) {
        let dir = {
            let mut state = self.state.borrow_mut();
            if state.mods.is_loading {
                return;
            }
            state.mods.is_loading = true;
            ClientFiles::new(&state.store.dir).mods()
        };
        self.change_mods_status(|status| status.load_failed = false);
        self.refresh_mods();
        std::thread::spawn(move || {
            let result = catalog::load(&dir);
            with_ui(move |ui| ui.catalog_loaded(result));
        });
    }

    fn catalog_loaded(&self, result: Result<Catalog>) {
        let is_visible = {
            let mut state = self.state.borrow_mut();
            let is_visible = state.tab == TAB_MODS;
            let mods = &mut state.mods;
            mods.is_loading = false;
            match result {
                Ok(catalog) => {
                    mods.catalog = catalog.mods;
                    mods.categories = catalog.categories;
                    mods.loaded = Some(Instant::now());
                }
                Err(error) => {
                    warn!("Could not load the mods: {error}");
                    drop(state);
                    self.change_mods_status(|status| status.load_failed = true);
                    self.refresh_mods();
                    return;
                }
            }
            is_visible
        };
        self.refresh_mods();
        self.check_mods();
        if is_visible {
            self.load_covers();
        }
    }

    /// Looks at the game of the active profile, without blocking the window.
    pub fn check_mods(&self) {
        let state = self.state.borrow();
        let dir = PathBuf::from(&state.store.data.game_dir);
        let catalog = state.mods.catalog.clone();
        std::thread::spawn(move || {
            let game = Game::look(dir, &catalog);
            with_ui(move |ui| {
                {
                    let mut state = ui.state.borrow_mut();
                    // Another profile was chosen in the meantime.
                    if game.dir != Path::new(&state.store.data.game_dir) {
                        return;
                    }
                    state.mods.game = game;
                }
                ui.refresh_mods();
                ui.update_mods_if_wanted();
            });
        });
    }

    pub fn refresh_mods(&self) {
        let Some(window) = self.window.upgrade() else { return };
        let state = self.state.borrow();
        let (data, mods) = (&state.store.data, &state.mods);
        let language = Language::from_code(&data.language);
        let mut rows = mods.rows(language);
        let total = rows.len();
        let is_shown = |row: &&ModRow| row.id == window.get_shown_mod().id;
        if let Some(row) = rows.iter().find(is_shown) {
            window.set_shown_mod(row.clone());
        }
        let has_update =
            |row: &&ModRow| matches!(row.state, ModState::Outdated | ModState::OtherSamp);
        let updates = rows.iter().filter(has_update).count();
        let categories = mods.category_rows(language);
        // The one that was chosen may have left the repository.
        let category = categories.iter().find(|category| category.id == mods.category.as_str());
        let category = category.map(|category| category.id.clone()).unwrap_or_default();
        if category == OWN {
            rows.retain(|row| row.own);
        } else if let Some(chosen) =
            mods.categories.iter().find(|found| found.id == category.as_str())
        {
            rows.retain(|row| chosen.mods.contains(row.id.as_str()));
        }
        mods.sort_by_upload(&mut rows);
        let previous: Vec<_> = window.get_mod_categories().iter().collect();
        if previous != categories {
            window.set_mod_categories(Rc::new(VecModel::from(categories)).into());
        }
        // Changing them one by one keeps what each card was asking.
        let is_same_list = rows.len() == self.mods.row_count()
            && rows.iter().zip(self.mods.iter()).all(|(new, old)| new.id == old.id);
        if is_same_list {
            for (index, row) in rows.into_iter().enumerate() {
                if self.mods.row_data(index).as_ref() != Some(&row) {
                    self.mods.set_row_data(index, row);
                }
            }
        } else {
            self.mods.set_vec(rows);
        }
        let profile = data.active_profile().map(|index| data.profiles[index].name.as_str());
        self.change_mods_status(|status| {
            status.profile = profile.unwrap_or_default().into();
            status.has_game = mods.game.exists;
            status.samp = mods.game.samp.unwrap_or_default().into();
            status.updates = updates as i32;
            status.total = total as i32;
            status.category = category;
            status.is_loading = mods.is_loading;
        });
    }

    fn load_covers(&self) {
        let (mods, request, (width, height), dir, scale) = {
            let Some(window) = self.window.upgrade() else { return };
            let mut state = self.state.borrow_mut();
            let dir = ClientFiles::new(&state.store.dir).mods();
            let mods = &mut state.mods;
            mods.covers_request += 1;
            if mods.cover_size.0 == 0 || mods.cover_size.1 == 0 {
                return;
            }
            let scale = window.window().scale_factor();
            (mods.catalog.clone(), mods.covers_request, mods.cover_size, dir, scale)
        };
        std::thread::spawn(move || {
            for found in mods {
                let file = match found.cover(&dir) {
                    Ok(Some(file)) => file,
                    Ok(None) => continue,
                    Err(error) => {
                        warn!("There is no cover of {}: {error}", found.id);
                        continue;
                    }
                };
                let pixels = icons::cover(&file, width, height, COVER_RADIUS * scale);
                let Some(pixels) = pixels else {
                    warn!("The cover of {} cannot be read", found.id);
                    continue;
                };
                with_ui(move |ui| {
                    {
                        let mods = &mut ui.state.borrow_mut().mods;
                        if mods.covers_request != request {
                            return;
                        }
                        mods.covers.insert(found.id, Image::from_rgba8_premultiplied(pixels));
                    }
                    ui.refresh_mods();
                });
            }
        });
    }

    /// Tells the user why nothing can be changed now.
    fn mods_blocked(&self) -> bool {
        if self.is_installing() {
            self.show_toast(Notice::Warning, |texts| texts.error_installing);
            return true;
        }
        let state = self.state.borrow();
        // The profile has just changed, and its game is still being looked at.
        if state.mods.game.dir != Path::new(&state.store.data.game_dir) {
            return true;
        }
        drop(state);
        self.blocked_by_game()
    }

    /// Nothing is changed until the user has seen in which profile.
    fn ask_mod(&self, row: ModRow, action: ModAction) {
        let takes_out = action != ModAction::Install;
        if self.mods_blocked() || (takes_out && self.is_mod_needed(&row.id, action)) {
            return;
        }
        let Some(window) = self.window.upgrade() else { return };
        window.set_asked_mod(row);
        window.set_asked_action(action);
        window.set_dialog(Dialog::ModAction);
    }

    /// Tells which ones need it.
    fn is_mod_needed(&self, id: &str, action: ModAction) -> bool {
        let users = self.state.borrow().mods.users_of(id).join(", ");
        if users.is_empty() {
            return false;
        }
        self.show_toast(Notice::Warning, |texts| {
            let is_disabling = action == ModAction::Disable;
            let error =
                if is_disabling { texts.error_mod_needed_on } else { texts.error_mod_needed };
            slint::format!("{error} {users}")
        });
        true
    }

    /// Installs, repairs or updates it, along with what it needs and is missing.
    fn install_mod(&self, id: &str) {
        if self.mods_blocked() {
            return;
        }
        let (wanted, lacks_files, was_disabled) = {
            let mods = &self.state.borrow().mods;
            if let Some(pack) = mods.pack_with(id) {
                return self.show_toast(Notice::Warning, |texts| {
                    slint::format!("{} {}", texts.mod_in_pack, pack.name)
                });
            }
            let wanted = mods.plan(id);
            // The disabled ones already have their files.
            let lacks_files = |found: &Mod| {
                !mods.game.is_disabled(&found.id)
                    && found.info.variant_for(mods.game.samp).is_none()
            };
            let lacks_files = wanted.as_ref().is_ok_and(|(all, _)| all.iter().any(lacks_files));
            (wanted, lacks_files, mods.game.is_disabled(id))
        };
        if self.asks_mods_notice(id) {
            return;
        }
        match wanted {
            Ok(_) if lacks_files => {
                self.show_mods_error(false, |texts| texts.mod_unavailable);
            }
            Ok((wanted, kept)) if was_disabled => {
                self.put_mods(id, wanted, kept, |texts| texts.done_mod_enabled.clone());
            }
            Ok((wanted, kept)) => self.put_mods(id, wanted, kept, |texts| texts.done_mod.clone()),
            // It left the catalog, or there is no connection.
            Err(_) if was_disabled => self.enable_mod(id),
            Err(missing) => {
                warn!("{id} needs {missing}, which is not in the catalog");
                self.show_mods_error(false, |texts| {
                    slint::format!("{} {missing}", texts.error_mod_requires)
                });
            }
        }
    }

    /// Before the first mod. What was going to be done waits for the answer.
    fn asks_mods_notice(&self, id: &str) -> bool {
        if self.state.borrow().store.data.accepted_mods_notice {
            return false;
        }
        if let Some(window) = self.window.upgrade() {
            self.state.borrow_mut().mods.waiting = id.to_string();
            window.set_mods_notice_asks(true);
            window.set_dialog(Dialog::ModsNotice);
        }
        true
    }

    /// Only asked once: the notice can be read again from the tab.
    fn accept_mods_notice(&self) {
        let id = {
            let state = &mut *self.state.borrow_mut();
            state.store.data.accepted_mods_notice = true;
            state.store.save();
            std::mem::take(&mut state.mods.waiting)
        };
        if id == OWN {
            self.choose_own_mod();
        } else {
            self.install_mod(&id);
        }
    }

    /// The user looks for a file, and sees what it has before it is installed.
    fn choose_own_mod(&self) {
        if self.mods_blocked() || self.asks_mods_notice(OWN) {
            return;
        }
        // The file picker blocks.
        std::thread::spawn(move || {
            let picker = rfd::FileDialog::new().add_filter("ZIP, 7Z, RAR", &archives::EXTENSIONS);
            if let Some(file) = picker.pick_file() {
                with_ui(move |ui| ui.look_at_own_mod(file));
            }
        });
    }

    /// Everything in it may have to be extracted to know what it has.
    fn look_at_own_mod(&self, file: PathBuf) {
        if self.mods_blocked() {
            return;
        }
        let (dir, game_dir) = {
            let mut state = self.state.borrow_mut();
            state.mods.own = None;
            (ClientFiles::new(&state.store.dir).mods(), state.mods.game.dir.clone())
        };
        self.start_mods("");
        self.change_mods_status(|status| status.adding = true);
        std::thread::spawn(move || {
            let found = own_mods::look(&file, &dir).map(|found| {
                let mut files = found.summary();
                let hidden = files.len().saturating_sub(MAX_SHOWN_FILES);
                files.truncate(MAX_SHOWN_FILES);
                if hidden > 0 {
                    files.push(format!("+{hidden}"));
                }
                let shown = OwnMod {
                    files: files.join(", ").into(),
                    count: found.count() as i32,
                    replaced: found.replaced(&game_dir) as i32,
                    missing: found.missing(&game_dir).join(", ").into(),
                    unknown: found.is_unknown(),
                    updates: false,
                };
                (found, shown)
            });
            with_ui(move |ui| ui.own_mod_chosen(found, game_dir));
        });
    }

    fn own_mod_chosen(
        &self,
        found: std::result::Result<(own_mods::OwnMod, OwnMod), Refused>,
        game_dir: PathBuf,
    ) {
        let Some(window) = self.window.upgrade() else { return };
        self.change_mods_status(|status| (status.busy, status.adding) = (false, false));
        let (found, shown) = match found {
            Ok(found) => found,
            Err(refused) => {
                warn!("The chosen file cannot be installed: {refused:?}");
                return self.show_mods_error(false, |texts| match refused {
                    Refused::Protected(_) => texts.error_own_protected,
                    Refused::Unreadable(_) => texts.error_own_unreadable,
                });
            }
        };
        let name = found.name.clone();
        self.state.borrow_mut().mods.own = Some((found, game_dir));
        window.set_own_mod(shown);
        window.set_own_mod_name(name.as_str().into());
        window.set_dialog(Dialog::OwnMod);
        self.own_mod_renamed(&name);
    }

    /// Another version of a mod takes the place of the one with its name.
    fn own_mod_renamed(&self, name: &str) {
        let Some(window) = self.window.upgrade() else { return };
        let id = own_mods::id_of(&own_mods::clean_name(name));
        let mut shown = window.get_own_mod();
        shown.updates = self.state.borrow().mods.game.find(&id).is_some();
        window.set_own_mod(shown);
    }

    fn install_own_mod(&self) {
        let Some(window) = self.window.upgrade() else { return };
        let name = own_mods::clean_name(&window.get_own_mod_name());
        if name.is_empty() || self.mods_blocked() {
            return;
        }
        window.set_dialog(Dialog::None);
        let chosen = self.state.borrow_mut().mods.own.take();
        let Some((chosen, game_dir)) = chosen else { return };
        // What the user was told is about that game.
        if self.state.borrow().mods.game.dir != game_dir {
            return;
        }
        let shown_name = name.clone();
        self.change_mod(
            &own_mods::id_of(&name),
            move |game_dir| chosen.install(game_dir, &name),
            move |ui| {
                ui.state.borrow_mut().mods.category = OWN.to_string();
                ui.show_toast(Notice::Done, |texts| {
                    slint::format!("{} {shown_name}", texts.done_mod)
                });
            },
        );
        self.change_mods_status(|status| status.adding = true);
    }

    fn update_mods_if_wanted(&self) {
        let wanted: Vec<_> = {
            let mut state = self.state.borrow_mut();
            if !state.store.data.auto_update_mods {
                return;
            }
            let mods = &mut state.mods;
            let outdated = mods.catalog.iter().filter(|found| {
                let is_known = found.info.requires.iter().all(|id| mods.has(id));
                let is_wanted = mods.game.is_enabled(&found.id)
                    && (mods.is_outdated(found) || mods.is_for_other_samp(found))
                    && mods.pack_with(&found.id).is_none();
                is_wanted && is_known && !mods.tried.contains(&attempt(found, mods.game.samp))
            });
            outdated.cloned().collect()
        };
        // Without telling anything: the user did not ask for it now.
        if wanted.is_empty()
            || self.is_installing()
            || self.is_launching()
            || self.watch_open_game()
        {
            return;
        }
        {
            let mods = &mut self.state.borrow_mut().mods;
            let attempts = wanted.iter().map(|found| attempt(found, mods.game.samp));
            mods.tried.extend(attempts);
        }
        self.put_mods("", wanted, Vec::new(), |texts| texts.done_mods_updated.clone());
    }

    /// `id` is the one that shows the progress, and `kept` what the user is told
    /// that was not changed.
    fn put_mods(
        &self,
        id: &str,
        wanted: Vec<Mod>,
        kept: Vec<String>,
        done: fn(&Texts) -> SharedString,
    ) {
        let (dir, game_dir) = {
            let state = self.state.borrow();
            (ClientFiles::new(&state.store.dir).mods(), state.mods.game.dir.clone())
        };
        self.start_mods(id);
        std::thread::spawn(move || {
            let count = wanted.len() as f32;
            let result = wanted.iter().enumerate().try_for_each(|(index, found)| {
                let progress = |done: f32| {
                    let total = (index as f32 + done) / count;
                    with_ui(move |ui| ui.change_mods_status(|status| status.progress = total));
                };
                put(found, &dir, &game_dir, &progress)
            });
            let names: Vec<_> = wanted.iter().map(|found| found.info.name.as_str()).collect();
            let names = names.join(", ");
            with_ui(move |ui| {
                ui.mods_finished(result, |ui| {
                    ui.show_toast(Notice::Done, |texts| {
                        let done = done(&texts);
                        if kept.is_empty() {
                            return slint::format!("{done} {names}");
                        }
                        slint::format!("{done} {names}. {} {}", texts.mod_kept, kept.join(", "))
                    });
                })
            });
        });
    }

    fn uninstall_mod(&self, id: &str) {
        if self.mods_blocked() || self.is_mod_needed(id, ModAction::Uninstall) {
            return;
        }
        let id = id.to_string();
        self.change_mod(
            &id.clone(),
            move |game_dir| packages::uninstall(game_dir, &id),
            |ui| ui.show_toast(Notice::Removed, |texts| texts.done_mod_removed),
        );
    }

    fn disable_mod(&self, id: &str) {
        if self.mods_blocked() || self.is_mod_needed(id, ModAction::Disable) {
            return;
        }
        let id = id.to_string();
        self.change_mod(
            &id.clone(),
            move |game_dir| packages::disable(game_dir, &id),
            |ui| ui.show_toast(Notice::Done, |texts| texts.done_mod_disabled),
        );
    }

    fn enable_mod(&self, id: &str) {
        let (ids, name) = {
            let mods = &self.state.borrow().mods;
            let name = mods.game.find(id).map(|(installed, _)| installed.name.clone());
            (mods.disabled_with(id), name.unwrap_or_default())
        };
        self.change_mod(
            id,
            move |game_dir| ids.iter().try_for_each(|id| packages::enable(game_dir, id)),
            move |ui| {
                ui.show_toast(Notice::Done, |texts| {
                    slint::format!("{} {name}", texts.done_mod_enabled)
                });
            },
        );
    }

    /// Something that does not need to download anything.
    fn change_mod(
        &self,
        id: &str,
        change: impl FnOnce(&Path) -> Result<()> + Send + 'static,
        done: impl FnOnce(&Ui) + Send + 'static,
    ) {
        let game_dir = self.state.borrow().mods.game.dir.clone();
        self.start_mods(id);
        std::thread::spawn(move || {
            let result = change(&game_dir);
            with_ui(move |ui| ui.mods_finished(result, done));
        });
    }

    fn start_mods(&self, id: &str) {
        self.change_mods_status(|status| {
            status.busy = true;
            status.current = id.into();
            status.progress = -1.0;
            status.error = SharedString::new();
            status.needs_admin = false;
        });
    }

    fn mods_finished(&self, result: Result<()>, done: impl FnOnce(&Ui)) {
        self.change_mods_status(|status| {
            status.busy = false;
            status.adding = false;
            status.current = SharedString::new();
            status.progress = -1.0;
        });
        self.check_mods();
        let Err(error) = result else { return done(self) };
        warn!("The mods could not be changed: {error}");
        let needs_admin = matches!(error, LauncherError::AccessDenied(_));
        self.show_mods_error(needs_admin, |texts| match error {
            LauncherError::AccessDenied(_) => texts.error_install_admin,
            LauncherError::InUse(_) => texts.error_mod_in_use,
            LauncherError::Network(_) => texts.error_mod_download,
            LauncherError::NotFound(_) => texts.error_no_game,
            _ => texts.error_mod,
        });
    }

    fn show_mods_error(&self, needs_admin: bool, error: impl FnOnce(crate::Texts) -> SharedString) {
        let Some(window) = self.window.upgrade() else { return };
        let error = error(window.global::<App>().get_texts());
        self.change_mods_status(|status| {
            status.error = error;
            status.needs_admin = needs_admin;
        });
    }
}

/// Tells apart the automatic updates: the package, and what is used of it.
fn attempt(found: &Mod, samp: Option<&str>) -> String {
    let variant = found.info.variant_for(samp).unwrap_or_default();
    format!("{} {variant}", found.package.sha256().unwrap_or_default())
}

fn put(found: &Mod, dir: &Path, game_dir: &Path, progress: &dyn Fn(f32)) -> Result<()> {
    // As it was: enabling a mod does not update it.
    if packages::is_disabled(game_dir, &found.id) {
        return packages::enable(game_dir, &found.id);
    }
    // It is looked at now, because it may have changed since the last time.
    let Some(variant) = found.info.variant_for(samp_of(game_dir)) else {
        return Err(LauncherError::InvalidInput(format!("{} has no files for it", found.id)));
    };
    let file = found.download(dir, progress)?;
    progress(1.0);
    let package = Package {
        id: &found.id,
        name: &found.info.name,
        version: &found.version,
        sha256: found.package.sha256().unwrap_or_default(),
        requires: &found.info.requires,
        keep: &found.info.keep,
        variant,
        variants: found.info.variants.values().map(String::as_str).collect(),
        settings: &found.info.settings,
        place: None,
        file: &file,
    };
    let result = packages::install(game_dir, &package);
    let _ = std::fs::remove_file(file);
    result
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn sizes_are_readable() {
        assert_eq!(format_size(1, Language::Spanish), "1 KB");
        assert_eq!(format_size(300 * 1024, Language::Spanish), "300 KB");
        assert_eq!(format_size(1_625_293, Language::Spanish), "1,6 MB");
        assert_eq!(format_size(1_625_293, Language::English), "1.6 MB");
    }

    fn mods(installed: &[(&str, &[&str], &str)]) -> Mods {
        let a_mod = |id: &str, info: &str| Mod::for_tests(id, info);
        let installed = installed.iter().map(|(id, files, requires)| {
            let files: Vec<_> = files.iter().map(|f| serde_json::json!({ "path": f })).collect();
            let requires: Vec<_> = requires.split_whitespace().collect();
            let content = serde_json::json!({
                "id": id, "name": id, "files": files, "requires": requires
            });
            (serde_json::from_value(content).unwrap(), true)
        });
        Mods {
            catalog: vec![
                a_mod("cleo", r#"{"name": "a", "detect": ["CLEO.asi"]}"#),
                a_mod("fix", r#"{"name": "a", "detect": ["modloader/fix.asi"]}"#),
                a_mod("loader", r#"{"name": "a", "detect": ["loader.dll"]}"#),
                a_mod("other", r#"{"name": "a"}"#),
                a_mod("pack", r#"{"name": "a", "pack": true, "detect": ["pack.asi"]}"#),
            ],
            game: Game { installed: installed.collect(), ..Default::default() },
            ..Default::default()
        }
    }

    const PACK: (&str, &[&str], &str) = ("pack", &["pack.asi", "cleo.asi", "loader.dll"], "");

    #[test]
    fn knows_what_a_pack_has() {
        let has_pack = |mods: &Mods, id: &str| mods.pack_with(id).is_some();
        let found = mods(&[PACK]);
        assert!(has_pack(&found, "cleo") && has_pack(&found, "loader"));
        assert!(!["fix", "other", "pack", "unknown"].iter().any(|id| has_pack(&found, id)));
        // It has the file of another one, but it is not a pack.
        let found = mods(&[("cleo", &["CLEO.asi", "loader.dll"], "")]);
        assert!(!has_pack(&found, "loader") && !has_pack(&found, "cleo"));
        assert!(!has_pack(&mods(&[]), "cleo"));

        let states: Vec<_> = mods(&[PACK]).rows(Language::English);
        let states: Vec<_> = states.iter().map(|row| (row.state, row.pack.as_str())).collect();
        let absent = (ModState::Absent, "");
        let included = (ModState::Included, "pack");
        assert_eq!(states[..4], [included, absent, included, absent]);
        assert_eq!(states[4].1, "");
    }

    #[test]
    fn keeps_what_the_user_already_had() {
        let look = |installed: &[(&str, &[&str], &str)], detected: &[&str]| {
            let mut found = mods(installed);
            let needs = |id: &str, requires: &str| {
                let info = format!(r#"{{"name": "{id}", "requires": [{requires}]}}"#);
                Mod::for_tests(id, &info)
            };
            found.catalog.push(needs("funcs", r#""cleo""#));
            found.catalog.push(needs("moon", r#""loader", "funcs""#));
            found.game.detected = detected.iter().map(|id| id.to_string()).collect();
            let (wanted, kept) = found.plan("moon").unwrap();
            (wanted.into_iter().map(|found| found.id).collect::<Vec<_>>().join(" "), kept.len())
        };
        assert_eq!(look(&[], &[]), ("loader cleo funcs moon".to_string(), 0));
        assert_eq!(look(&[], &["cleo"]), ("loader funcs moon".to_string(), 1));
        assert_eq!(look(&[], &["cleo", "loader"]), ("funcs moon".to_string(), 2));
        // What it needs is up to who put it there.
        assert_eq!(look(&[], &["funcs"]), ("loader moon".to_string(), 1));
        // The one that is asked for is installed even if it was there.
        assert_eq!(look(&[], &["moon", "funcs", "loader"]), ("moon".to_string(), 2));
        // The launcher put these, so there is nothing to tell.
        assert_eq!(look(&[PACK], &["cleo", "loader"]), ("funcs moon".to_string(), 0));
        let cleo: (&str, &[&str], &str) = ("cleo", &["CLEO.asi"], "");
        assert_eq!(look(&[cleo], &["cleo"]), ("loader funcs moon".to_string(), 0));
    }

    #[test]
    fn the_last_uploaded_goes_first() {
        let mut found = mods(&[("gone", &["gone.asi"], ""), PACK]);
        for (index, date) in ["2026-12-30", "2026-12-29", "2026-12-30", "2026-12-31", "2026-12-28"]
            .into_iter()
            .enumerate()
        {
            found.catalog[index].uploaded = date.to_string();
        }
        let mut rows = found.rows(Language::English);
        found.sort_by_upload(&mut rows);
        let ids: Vec<_> = rows.iter().map(|row| row.id.as_str()).collect();
        assert_eq!(ids, ["other", "cleo", "loader", "fix", "pack", "gone"]);
    }

    #[test]
    fn only_shows_categories_with_mods() {
        let category = |id: &str, mods: &[&str]| {
            let content = serde_json::json!({ "id": id, "name": { "en": id }, "mods": mods });
            serde_json::from_value(content).unwrap()
        };
        let mut found = mods(&[]);
        found.categories =
            vec![category("b", &["fix", "cleo", "gone"]), category("empty", &["gone"])];
        let rows = found.category_rows(Language::Spanish);
        let rows: Vec<_> = rows.iter().map(|row| (row.name.as_str(), row.count)).collect();
        assert_eq!(rows, [("b", 2)]);
    }

    #[test]
    fn a_disabled_mod_does_not_count() {
        const USER: (&str, &[&str], &str) = ("user", &["user.asi"], "cleo");
        const CLEO: (&str, &[&str], &str) = ("cleo", &["CLEO.asi"], "");
        let with_off = |installed: &[(&str, &[&str], &str)], off: &[&str]| {
            let mut found = mods(installed);
            for (installed, _) in &mut found.game.installed {
                installed.disabled = off.contains(&installed.id.as_str());
            }
            found
        };
        // Nothing that works needs it.
        assert!(with_off(&[CLEO, USER], &["user"]).users_of("cleo").is_empty());
        assert!(with_off(&[PACK, CLEO], &["pack"]).pack_with("cleo").is_none());
        let found = with_off(&[CLEO, USER], &["cleo", "user"]);
        assert!(!found.has("cleo"));
        assert_eq!(found.disabled_with("user"), ["cleo", "user"]);
        assert_eq!(with_off(&[CLEO, USER], &["user"]).disabled_with("user"), ["user"]);
        let rows = found.rows(Language::English);
        let is_off =
            |id: &str| rows.iter().any(|row| row.id == id && row.state == ModState::Disabled);
        assert!(is_off("cleo") && is_off("user") && !is_off("fix"));
    }

    #[test]
    fn a_pack_stays_while_something_needs_what_it_has() {
        const USER: (&str, &[&str], &str) = ("user", &["user.asi"], "cleo");
        const CLEO: (&str, &[&str], &str) = ("cleo", &["CLEO.asi"], "");
        assert_eq!(mods(&[PACK, USER]).users_of("pack"), ["user"]);
        assert_eq!(mods(&[CLEO, USER]).users_of("cleo"), ["user"]);
        // The other one is still there.
        assert!(mods(&[PACK, CLEO, USER]).users_of("pack").is_empty());
        assert!(mods(&[PACK, CLEO, USER]).users_of("cleo").is_empty());
        assert!(mods(&[PACK, USER]).users_of("user").is_empty());
    }
}
