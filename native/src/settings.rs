//! The settings window.

use std::path::PathBuf;
use std::rc::Rc;

use log::{info, warn};
use slint::{ComponentHandle, Model, SharedString};

use crate::texts::Language;
use crate::{
    camera, favorites, game, links, logger, samp_settings, store, user_files, with_ui, App, Dialog,
    MainWindow, Notice, Texts, Theme, Ui,
};

const EXPORT_NAME: &str = "samp-servers.json";

pub fn connect(window: &MainWindow, ui: &Rc<Ui>) {
    let handler = ui.clone();
    window.on_open_settings(move || handler.open_settings());
    let handler = ui.clone();
    window.on_language_selected(move |index| {
        let Some(language) = Language::ALL.get(index as usize) else { return };
        handler.state.borrow_mut().store.data.language = language.code().to_string();
        handler.apply_language();
        handler.show_error(|_| SharedString::new());
        handler.show_toast(Notice::Done, |texts| texts.done_language);
        handler.save_later();
    });
    let handler = ui.clone();
    window.on_theme_selected(move |index| {
        let Some(window) = handler.window.upgrade() else { return };
        let themes = window.global::<Theme>().get_all();
        let Some(colors) = themes.row_data(index as usize) else { return };
        handler.state.borrow_mut().store.data.theme = colors.code.to_string();
        handler.apply_theme();
        handler.show_toast(Notice::Done, |texts| texts.done_theme);
        handler.save_later();
    });
    let handler = ui.clone();
    window.on_custom_exe_edited(move |name| {
        // An open game is found by this name.
        if handler.blocked_by_game() {
            if let Some(window) = handler.window.upgrade() {
                let name = handler.state.borrow().store.data.custom_exe.as_str().into();
                window.set_custom_exe(name);
            }
            return;
        }
        handler.state.borrow_mut().store.data.custom_exe = name.trim().to_string();
        handler.custom_exe_edited.set(true);
        handler.save_later();
    });
    let handler = ui.clone();
    window.on_custom_exe_finished(move || {
        if handler.custom_exe_edited.take() {
            handler.show_toast(Notice::Done, |texts| texts.done_custom_exe);
        }
    });
    let handler = ui.clone();
    window.on_model_cache_finished(move || {
        if let Some(window) = handler.window.upgrade() {
            handler.set_model_cache(&window.get_model_cache());
        }
    });
    window.on_browse_model_cache(|| {
        pick_folder(|ui, dir| ui.set_model_cache(&dir.to_string_lossy()));
    });
    let handler = ui.clone();
    window.on_export_favorites(move || handler.export());
    window.on_import_favorites(|| {
        std::thread::spawn(|| {
            let dialog = rfd::FileDialog::new().add_filter("JSON", &["json"]);
            let Some(file) = dialog.pick_file() else { return };
            let servers = std::fs::read(file).ok().and_then(|file| favorites::from_file(&file));
            with_ui(move |ui| match servers {
                Some(servers) => ui.import(servers),
                None => ui.show_error(|texts| texts.error_import),
            });
        });
    });
    let handler = ui.clone();
    window.on_toggle_links(move || {
        let enabled = links::are_enabled();
        let result = if enabled { links::disable() } else { links::enable() };
        match &result {
            Ok(()) => {
                handler.state.borrow_mut().store.data.open_links = !enabled;
                handler.save_later();
                if enabled {
                    handler.show_toast(Notice::Done, |texts| texts.done_links_off);
                } else {
                    handler.show_toast(Notice::Done, |texts| texts.done_links_on);
                }
            }
            Err(error) => warn!("Could not change the links: {error}"),
        }
        handler.show_error(|texts| match result {
            Ok(()) => SharedString::new(),
            Err(_) => texts.error_links,
        });
        if let Some(window) = handler.window.upgrade() {
            window.set_links_enabled(links::are_enabled());
        }
    });
    let handler = ui.clone();
    window.on_toggle_skip_loading(move || {
        let skip = {
            let data = &mut handler.state.borrow_mut().store.data;
            data.skip_loading_screen = !data.skip_loading_screen;
            data.skip_loading_screen
        };
        if let Some(window) = handler.window.upgrade() {
            window.set_skip_loading(skip);
        }
        handler.save_later();
        if skip {
            handler.show_toast(Notice::Done, |texts| texts.done_skip_loading_on);
        } else {
            handler.show_toast(Notice::Done, |texts| texts.done_skip_loading_off);
        }
    });
    let handler = ui.clone();
    window.on_toggle_first_person(move || {
        let is_on = {
            let data = &mut handler.state.borrow_mut().store.data;
            data.first_person = !data.first_person;
            data.first_person
        };
        if let Some(window) = handler.window.upgrade() {
            window.set_first_person(is_on);
        }
        handler.save_later();
        if is_on {
            handler.show_toast(Notice::Done, |texts| texts.done_first_person_on);
        } else {
            handler.show_toast(Notice::Done, |texts| texts.done_first_person_off);
        }
    });
    let handler = ui.clone();
    window.on_toggle_skip_cinematic(move || {
        let is_on = {
            let data = &mut handler.state.borrow_mut().store.data;
            data.skip_cinematic_camera = !data.skip_cinematic_camera;
            data.skip_cinematic_camera
        };
        if let Some(window) = handler.window.upgrade() {
            window.set_skip_cinematic(is_on);
        }
        handler.save_later();
        if is_on {
            handler.show_toast(Notice::Done, |texts| texts.done_skip_cinematic_on);
        } else {
            handler.show_toast(Notice::Done, |texts| texts.done_skip_cinematic_off);
        }
    });
    let handler = ui.clone();
    window.on_toggle_extra_shots(move || {
        let is_on = {
            let data = &mut handler.state.borrow_mut().store.data;
            data.extra_screenshots = !data.extra_screenshots;
            data.extra_screenshots
        };
        if let Some(window) = handler.window.upgrade() {
            window.set_extra_shots(is_on);
        }
        handler.save_later();
        if is_on {
            handler.show_toast(Notice::Done, |texts| texts.done_extra_shots_on);
        } else {
            handler.show_toast(Notice::Done, |texts| texts.done_extra_shots_off);
        }
    });
    let handler = ui.clone();
    window.on_toggle_pause_menu(move || {
        let is_on = {
            let data = &mut handler.state.borrow_mut().store.data;
            data.original_pause_menu = !data.original_pause_menu;
            !data.original_pause_menu
        };
        if let Some(window) = handler.window.upgrade() {
            window.set_pause_menu(is_on);
        }
        handler.save_later();
        if is_on {
            handler.show_toast(Notice::Done, |texts| texts.done_pause_menu_on);
        } else {
            handler.show_toast(Notice::Done, |texts| texts.done_pause_menu_off);
        }
    });
    let handler = ui.clone();
    window.on_toggle_field_of_view(move || {
        let fov = {
            let data = &mut handler.state.borrow_mut().store.data;
            data.field_of_view = match data.field_of_view {
                Some(_) => None,
                None => Some(camera::DEFAULT_FOV),
            };
            data.field_of_view
        };
        if let Some(window) = handler.window.upgrade() {
            window.set_field_of_view(fov.unwrap_or_default());
        }
        handler.save_later();
        if fov.is_some() {
            handler.show_toast(Notice::Done, |texts| texts.done_field_of_view_on);
        } else {
            handler.show_toast(Notice::Done, |texts| texts.done_field_of_view_off);
        }
    });
    let handler = ui.clone();
    window.on_field_of_view_changed(move |fov| {
        handler.state.borrow_mut().store.data.field_of_view = Some(fov);
        if let Some(window) = handler.window.upgrade() {
            window.set_field_of_view(fov);
        }
        handler.save_later();
    });
    let handler = ui.clone();
    window.on_toggle_discord(move || {
        // The game writes the same file.
        if handler.blocked_by_game() {
            return;
        }
        let shown = !user_files::shows_discord();
        if let Err(error) = user_files::show_discord(shown) {
            warn!("Could not change the Discord setting: {error}");
            return handler.show_toast(Notice::Warning, |texts| texts.error_user_files);
        }
        if let Some(window) = handler.window.upgrade() {
            window.set_discord(shown);
        }
        if shown {
            handler.show_toast(Notice::Done, |texts| texts.done_discord_on);
        } else {
            handler.show_toast(Notice::Done, |texts| texts.done_discord_off);
        }
    });
    let handler = ui.clone();
    window.on_reset_data(move || handler.reset_data());
    let handler = ui.clone();
    window.on_toggle_auto_update(move || {
        let is_automatic = {
            let data = &mut handler.state.borrow_mut().store.data;
            data.auto_update_launcher = !data.auto_update_launcher;
            data.auto_update_launcher
        };
        if let Some(window) = handler.window.upgrade() {
            window.set_auto_update(is_automatic);
        }
        handler.save_later();
        if is_automatic {
            handler.show_toast(Notice::Done, |texts| texts.done_auto_update_on);
            handler.install_update(false);
        } else {
            handler.show_toast(Notice::Done, |texts| texts.done_auto_update_off);
        }
    });
    let handler = ui.clone();
    window.on_toggle_auto_mods(move || {
        let is_automatic = {
            let data = &mut handler.state.borrow_mut().store.data;
            data.auto_update_mods = !data.auto_update_mods;
            data.auto_update_mods
        };
        if let Some(window) = handler.window.upgrade() {
            window.set_auto_mods(is_automatic);
        }
        handler.save_later();
        if is_automatic {
            handler.show_toast(Notice::Done, |texts| texts.done_auto_mods_on);
            handler.look_for_mod_updates();
        } else {
            handler.show_toast(Notice::Done, |texts| texts.done_auto_mods_off);
        }
    });
}

/// The folder picker blocks, so it has its own thread.
pub fn pick_folder(action: impl FnOnce(&Ui, PathBuf) + Send + 'static) {
    std::thread::spawn(|| {
        if let Some(dir) = rfd::FileDialog::new().pick_folder() {
            with_ui(move |ui| action(ui, dir));
        }
    });
}

impl Ui {
    fn open_settings(&self) {
        let Some(window) = self.window.upgrade() else { return };
        self.show_settings(&window);
        window.set_dialog_error(SharedString::new());
        window.set_settings_tab(0);
        window.set_dialog(Dialog::Settings);
    }

    fn show_settings(&self, window: &MainWindow) {
        let state = self.state.borrow();
        let data = &state.store.data;
        window.set_custom_exe(data.custom_exe.as_str().into());
        window.set_model_cache(game::model_cache().unwrap_or_default().into());
        window.set_links_enabled(links::are_enabled());
        window.set_skip_loading(data.skip_loading_screen);
        let camera = data.camera();
        window.set_first_person(camera.first_person);
        window.set_skip_cinematic(camera.skip_cinematic);
        window.set_field_of_view(camera.fov.unwrap_or_default());
        window.set_extra_shots(data.extra_screenshots);
        window.set_pause_menu(!data.original_pause_menu);
        window.set_discord(user_files::shows_discord());
        window.set_samp_settings(samp_settings::load());
        window.set_auto_update(data.auto_update_launcher);
        window.set_auto_mods(data.auto_update_mods);
    }

    /// Forgets the user, and opens the launcher again.
    fn reset_data(&self) {
        if self.is_installing() {
            return self.show_toast(Notice::Warning, |texts| texts.error_installing);
        }
        if self.blocked_by_game() {
            return;
        }
        if links::are_enabled() {
            if let Err(error) = links::disable() {
                warn!("Could not change the links: {error}");
            }
        }
        if let Err(error) = game::reset_model_cache() {
            warn!("Could not reset the model cache folder: {error}");
        }
        {
            let mut state = self.state.borrow_mut();
            state.favorites.clear();
            state.recent.clear();
            state.passwords.clear();
            state.store.reset();
            logger::clear(&state.store.dir);
        }
        info!("The user deleted all the data of the launcher");
        if !self.restart() {
            // Nothing of what this one shows is true now.
            let _ = slint::quit_event_loop();
        }
    }

    /// An empty text removes the previous error.
    pub fn show_error(&self, error: impl FnOnce(Texts) -> SharedString) {
        if let Some(window) = self.window.upgrade() {
            let error = error(window.global::<App>().get_texts());
            if !error.is_empty() {
                info!("Told the user: {error}");
            }
            window.set_dialog_error(error);
        }
    }

    fn import(&self, servers: Vec<store::SavedServer>) {
        {
            let mut state = self.state.borrow_mut();
            for server in servers {
                state.add_favorite(server);
            }
        }
        self.saved_servers_changed();
        self.show_error(|_| SharedString::new());
        self.show_toast(Notice::Done, |texts| texts.done_imported);
    }

    fn export(&self) {
        let favorites = {
            let mut state = self.state.borrow_mut();
            state.save();
            state.store.data.favorites.clone()
        };
        if favorites.is_empty() {
            return self.show_error(|texts| texts.error_nothing_to_export);
        }
        std::thread::spawn(move || {
            let dialog = rfd::FileDialog::new().add_filter("JSON", &["json"]);
            let Some(file) = dialog.set_file_name(EXPORT_NAME).save_file() else { return };
            let result = favorites::to_file(&favorites)
                .map_err(std::io::Error::from)
                .and_then(|content| std::fs::write(file, content));
            with_ui(move |ui| match result {
                Ok(()) => {
                    ui.show_error(|_| SharedString::new());
                    ui.show_toast(Notice::Done, |texts| texts.done_exported);
                }
                Err(error) => {
                    warn!("Could not export the favorites: {error}");
                    ui.show_error(|texts| texts.error_export);
                }
            });
        });
    }

    fn set_model_cache(&self, folder: &str) {
        let Some(window) = self.window.upgrade() else { return };
        let current = game::model_cache().unwrap_or_default();
        if folder.trim() == current {
            return;
        }
        // SA-MP is using it.
        if self.blocked_by_game() {
            window.set_model_cache(current.into());
            return;
        }
        match game::set_model_cache(folder) {
            Ok(folder) => {
                window.set_model_cache(folder.into());
                self.show_error(|_| SharedString::new());
                self.show_toast(Notice::Done, |texts| texts.done_model_cache);
            }
            Err(error) => {
                warn!("Could not set the model cache folder: {error}");
                window.set_model_cache(current.into());
                self.show_error(|texts| texts.error_model_cache);
            }
        }
    }

    /// The lists changed: show, resolve and save them.
    pub fn saved_servers_changed(&self) {
        self.refresh_rows();
        self.resolve_saved();
        self.save_later();
    }
}
