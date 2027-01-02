//! The window that asks for the nickname before entering a server.

use std::net::Ipv4Addr;
use std::path::{Path, PathBuf};
use std::rc::Rc;
use std::time::{SystemTime, UNIX_EPOCH};

use log::{info, warn};
use slint::{ComponentHandle, SharedString};
use windows_sys::Win32::UI::Shell::ShellExecuteW;
use windows_sys::Win32::UI::WindowsAndMessaging::SW_SHOWNORMAL;

use crate::constants::SAMP_DLL;
use crate::errors::LauncherError;
use crate::running::Closed;
use crate::texts::Language;
use crate::{
    args, game, net, running, samp, settings, signal, store, texts, with_ui, App, Join, JoinAction,
    MainWindow, Notice, Server, Texts, Ui,
};

pub struct Joining {
    server: usize,
    /// The game is being started: nothing else can be launched.
    launching: bool,
}

enum Failure {
    Address,
    Launch(LauncherError),
}

pub fn connect(window: &MainWindow, ui: &Rc<Ui>) {
    let handler = ui.clone();
    window.on_nickname_edited(move |name| {
        handler.state.borrow_mut().store.data.nickname = name.trim().to_string();
        handler.save_later();
    });
    let handler = ui.clone();
    window.on_open_join(move || handler.open_join());
    let handler = ui.clone();
    window.on_join_nickname_edited(move |name| {
        let name = name.trim();
        // The one of every server is not saved again for this one.
        let is_own = !name.is_empty() && name != handler.state.borrow().store.data.nickname;
        handler.edit_server_settings(|settings| {
            settings.nickname = is_own.then(|| name.to_string());
        });
    });
    let handler = ui.clone();
    window.on_choose_join_profile(move |choice| {
        let game_dir = {
            let profiles = &handler.state.borrow().store.data.profiles;
            let chosen = usize::try_from(choice - 1).ok().and_then(|index| profiles.get(index));
            chosen.map(|profile| profile.game_dir.clone())
        };
        handler.edit_server_settings(|settings| settings.game_dir = game_dir);
        handler.refresh_join_profile();
    });
    let handler = ui.clone();
    window.on_join_connect(move || handler.launch());
    window.on_join_browse(|| {
        // Without the game, it is still the same error and the same button.
        settings::pick_folder(|ui, dir| _ = ui.set_game_dir(dir));
    });
    let handler = ui.clone();
    window.on_join_run_as_admin(move || {
        handler.state.borrow_mut().save();
        if run_as_admin() {
            let _ = slint::quit_event_loop();
        }
    });
}

/// Which one is going to be used in that server, only when there is more than
/// one to choose from.
fn describe_profile(join: &mut Join, key: &str, data: &store::Data, texts: &Texts) {
    let name = |index: usize| SharedString::from(&data.profiles[index].name);
    let own = data.own_profile(key);
    let active = data.active_profile();
    join.profile = SharedString::new();
    if let Some(used) = own.or(active).filter(|_| data.profiles.len() > 1) {
        join.profile = name(used);
        let in_use = match active {
            Some(active) => slint::format!("{} ({})", texts.profile_in_use, name(active)),
            None => texts.profile_in_use.clone(),
        };
        let all = std::iter::once(in_use).chain((0..data.profiles.len()).map(name));
        join.profiles = all.collect::<Vec<_>>().as_slice().into();
        join.chosen_profile = own.map_or(0, |index| index as i32 + 1);
    }
}

/// What changes while the window is open.
fn describe_server(join: &mut Join, server: &Server) {
    join.hostname = server.hostname.as_str().into();
    join.players = slint::format!("{}/{}", server.players, server.max_players);
    join.mode = server.mode.as_str().into();
    join.ping = server.ping.map(|ping| slint::format!("{ping}")).unwrap_or_default();
    join.signal = signal(server);
    join.locked = server.password;
}

/// What the game folder lacks to be able to play.
fn missing(game_dir: &Path, texts: &Texts) -> Option<SharedString> {
    if !game::has_game(game_dir) {
        Some(texts.error_no_game.clone())
    } else if !game::has_samp(game_dir) {
        Some(texts.error_no_samp.clone())
    } else {
        None
    }
}

/// Also what does not stop the user from trying to play.
fn problem(game_dir: &Path, custom_exe: &str, texts: &Texts) -> Option<SharedString> {
    let wrong_exe = || game::has_wrong_exe(game_dir, custom_exe).then(|| texts.wrong_exe.clone());
    missing(game_dir, texts).or_else(wrong_exe)
}

impl Ui {
    fn update_join(&self, change: impl FnOnce(&mut Join)) {
        let Some(window) = self.window.upgrade() else { return };
        let mut join = window.get_join();
        change(&mut join);
        window.set_join(join);
    }

    fn edit_server_settings(&self, change: impl FnOnce(&mut store::ServerSettings)) {
        {
            let mut state = self.state.borrow_mut();
            let Some(joining) = &state.joining else { return };
            let key = state.servers[joining.server].key();
            change(state.store.data.server_settings_mut(&key));
        }
        self.save_later();
    }

    pub fn is_launching(&self) -> bool {
        self.state.borrow().joining.as_ref().is_some_and(|joining| joining.launching)
    }

    /// Tells whether a game is open, also when something else started it, like
    /// this launcher before the user closed it and opened it again.
    pub fn watch_open_game(&self) -> bool {
        if self.state.borrow().playing {
            return true;
        }
        let game = running::find(&self.state.borrow().store.data.custom_exe);
        let Some(game) = game else { return false };
        {
            let mut state = self.state.borrow_mut();
            state.playing = true;
            // It may be the one that this launcher opened before being closed.
            let started = seconds(game.started());
            let is_same = |session: &store::Session| session.started.abs_diff(started) <= 1;
            state.store.data.session = state.store.data.session.take().filter(is_same);
            info!("A game is open: {:?}", state.store.data.session);
        }
        std::thread::spawn(move || {
            let closed = game.wait();
            with_ui(|ui| ui.game_closed(closed));
        });
        true
    }

    /// Tells the user when something has to wait until the game is closed.
    pub fn blocked_by_game(&self) -> bool {
        let is_open = self.is_launching() || self.watch_open_game();
        if is_open {
            self.show_toast(Notice::Warning, |texts| texts.game_open);
        }
        is_open
    }

    pub fn open_join(&self) {
        let Some(window) = self.window.upgrade() else { return };
        // GTA San Andreas cannot be open twice.
        if !self.is_launching() && self.blocked_by_game() {
            return;
        }
        let mut state = self.state.borrow_mut();
        if state.joining.as_ref().is_some_and(|joining| joining.launching) {
            // It shows how that one is going.
            window.set_join_open(true);
            return;
        }
        let Some(index) = state.selected else { return };
        let server = &state.servers[index];
        let settings = state.store.data.server_settings(&server.key());
        let data = &state.store.data;
        let game_dir = PathBuf::from(data.game_dir_for(&server.key()));
        let mut join = Join {
            address: server.key().into(),
            omp: server.omp,
            progress: -1.0,
            ..Default::default()
        };
        join.played = data.played(&server.key());
        describe_server(&mut join, server);
        let texts = window.global::<App>().get_texts();
        describe_profile(&mut join, &server.key(), data, &texts);
        if let Some(error) = problem(&game_dir, &data.custom_exe, &texts) {
            join.error = error;
            join.action = JoinAction::Browse;
        }
        let nickname = settings.and_then(|settings| settings.nickname.as_deref());
        window.set_join_nickname(nickname.unwrap_or(data.nickname.trim()).into());
        window.set_join_password(
            state.passwords.get(&index).map(|password| password.into()).unwrap_or_default(),
        );
        window.set_join(join);
        window.set_join_open(true);
        state.joining = Some(Joining { server: index, launching: false });
    }

    /// The server answered while the window was open.
    pub fn refresh_join(&self) {
        let state = self.state.borrow();
        let Some(joining) = &state.joining else { return };
        let server = &state.servers[joining.server];
        self.update_join(|join| describe_server(join, server));
    }

    /// The profile to play with is another one.
    fn refresh_join_profile(&self) {
        let Some(window) = self.window.upgrade() else { return };
        let texts = window.global::<App>().get_texts();
        let state = self.state.borrow();
        let Some(joining) = &state.joining else { return };
        let key = state.servers[joining.server].key();
        let data = &state.store.data;
        let problem = problem(Path::new(data.game_dir_for(&key)), &data.custom_exe, &texts);
        self.update_join(|join| {
            describe_profile(join, &key, data, &texts);
            join.action = if problem.is_some() { JoinAction::Browse } else { JoinAction::None };
            join.error = problem.unwrap_or_default();
        });
    }

    /// From a shortcut: enters without asking anything, unless something is
    /// missing.
    pub fn play_now(&self, address: &str) {
        if self.is_launching() || self.blocked_by_game() {
            return self.bring_to_front();
        }
        info!("Entering {address} from a shortcut");
        self.play_address(address);
        let server = {
            let state = self.state.borrow();
            let server = state.joining.as_ref().map(|joining| joining.server);
            server
                .map(|index| (index, state.servers[index].host.clone(), state.servers[index].port))
        };
        let Some((server, host, port)) = server else { return self.bring_to_front() };
        // Whether it has a password is only known by asking it.
        std::thread::spawn(move || {
            let info = net::resolve(&host, port).and_then(net::ask_info);
            with_ui(move |ui| ui.play_answered(server, info));
        });
    }

    /// Without an answer, the game tries it on its own.
    fn play_answered(&self, server: usize, info: Option<net::Info>) {
        let Some(window) = self.window.upgrade() else { return };
        let lacks_password = {
            let mut state = self.state.borrow_mut();
            let is_same = |joining: &Joining| joining.server == server && !joining.launching;
            // The user closed the window, or is already entering.
            if !window.get_join_open() || !state.joining.as_ref().is_some_and(is_same) {
                return;
            }
            if let Some(info) = &info {
                state.servers[server].update(info);
            }
            state.servers[server].password && !state.passwords.contains_key(&server)
        };
        self.refresh_join();
        if !lacks_password {
            self.launch();
        }
        if !self.is_launching() {
            self.show_if_away();
        }
    }

    fn launch(&self) {
        let Some(window) = self.window.upgrade() else { return };
        let texts = window.global::<App>().get_texts();
        let join = window.get_join();
        let fail = |text: SharedString, action: JoinAction| {
            info!("Told the user when joining: {text}");
            self.update_join(|join| {
                join.error = text;
                join.action = action;
            });
        };

        // It may have been opened after this window.
        if !self.is_launching() && self.blocked_by_game() {
            return;
        }
        // They replace files that the game loads.
        if self.is_installing() {
            return fail(texts.error_installing, JoinAction::None);
        }
        let (host, launch) = {
            let mut state = self.state.borrow_mut();
            let Some(joining) = &state.joining else { return };
            if joining.launching {
                return;
            }
            let index = joining.server;
            let own_nickname = window.get_join_nickname();
            let nickname = match own_nickname.trim() {
                "" => state.store.data.nickname.trim().to_string(),
                name => name.to_string(),
            };
            if nickname.is_empty() {
                return fail(texts.error_nickname, JoinAction::None);
            }
            if !game::is_valid_nickname(&nickname) {
                return fail(texts.error_nickname_invalid, JoinAction::None);
            }
            let key = state.servers[index].key();
            let game_dir = PathBuf::from(state.store.data.game_dir_for(&key));
            if let Some(error) = missing(&game_dir, &texts) {
                return fail(error, JoinAction::Browse);
            }
            let password =
                if join.locked { window.get_join_password().to_string() } else { String::new() };
            if !password.is_empty() {
                state.passwords.insert(index, password.clone());
            }
            state.joining = Some(Joining { server: index, launching: true });
            let server = &state.servers[index];
            let launch = game::Launch {
                nickname,
                password,
                ip: server.addr.map_or(Ipv4Addr::UNSPECIFIED, |addr| *addr.ip()),
                port: server.port,
                game_dir,
                custom_exe: state.store.data.custom_exe.clone(),
                data_dir: state.store.dir.clone(),
                omp_client: true,
                skip_loading: state.store.data.skip_loading_screen,
                extra_shots: state.store.data.extra_screenshots,
                pause_menu: !state.store.data.original_pause_menu,
                camera: state.store.data.camera(),
                language: Language::from_code(&state.store.data.language),
            };
            info!(
                "Joining {} with the game in {}, SA-MP {:?}, skipping the loading screen: {}",
                server.key(),
                launch.game_dir.display(),
                samp::installed(&launch.game_dir),
                launch.skip_loading
            );
            (server.addr.is_none().then(|| server.host.clone()), launch)
        };
        self.update_join(|join| {
            join.launching = true;
            join.progress = -1.0;
            join.error = SharedString::new();
            join.action = JoinAction::None;
        });
        std::thread::spawn(move || {
            let mut launch = launch;
            let nickname = launch.nickname.clone();
            let address = match host {
                Some(host) => net::resolve(&host, launch.port).map(|addr| *addr.ip()),
                None => Some(launch.ip),
            };
            let result = match address {
                Some(ip) => {
                    launch.ip = ip;
                    let progress =
                        |done| with_ui(move |ui| ui.update_join(|join| join.progress = done));
                    game::launch(&launch, &progress).map_err(Failure::Launch)
                }
                None => Err(Failure::Address),
            };
            let (game, result) = match result {
                Ok(game) => {
                    let game = running::Running::from(game);
                    let started = seconds(game.started());
                    (Some(game), Ok((launch.game_dir, started)))
                }
                Err(failure) => (None, Err(failure)),
            };
            with_ui(move |ui| ui.launched(&nickname, result));
            if let Some(game) = game {
                let closed = game.wait();
                with_ui(|ui| ui.game_closed(closed));
            }
        });
    }

    fn launched(&self, nickname: &str, result: Result<(PathBuf, u64), Failure>) {
        let Some(window) = self.window.upgrade() else { return };
        self.update_join(|join| {
            join.launching = false;
            join.progress = -1.0;
        });
        let Some(server) = ({
            let mut state = self.state.borrow_mut();
            state.joining.as_mut().map(|joining| {
                joining.launching = false;
                joining.server
            })
        }) else {
            return;
        };
        match result {
            Ok((game_dir, started)) => {
                window.set_join_open(false);
                if self.hidden.get() {
                    self.wait_in_tray();
                } else {
                    window.window().set_minimized(true);
                }
                {
                    let mut state = self.state.borrow_mut();
                    state.playing = true;
                    state.recent.retain(|&index| index != server);
                    state.recent.push(server);
                    state.store.data.session = Some(store::Session {
                        ip_port: state.servers[server].key(),
                        game_dir: game_dir.to_string_lossy().into_owned(),
                        started,
                    });
                    state.store.data.add_recent_nickname(nickname);
                }
                self.refresh_nicknames();
                self.refresh_rows();
                self.save_later();
            }
            Err(failure) => {
                let (error, action) = describe(&failure, window.global::<App>().get_texts());
                self.update_join(|join| {
                    join.error = error;
                    join.action = action;
                });
                window.set_join_open(true);
                self.show_if_away();
            }
        }
    }

    /// Comes back as it was before playing.
    fn game_closed(&self, closed: Closed) {
        let game_dir = {
            let mut state = self.state.borrow_mut();
            state.playing = false;
            let data = &mut state.store.data;
            match data.session.take() {
                Some(session) => {
                    let settings = data.server_settings_mut(&session.ip_port);
                    settings.played_seconds += closed.lasted.as_secs();
                    PathBuf::from(session.game_dir)
                }
                None => PathBuf::from(&data.game_dir),
            }
        };
        self.save_later();
        let chat = self.keep_chat(closed.lasted);
        self.refresh_selection();
        // A launcher that was only opened to play leaves with the game.
        if !self.hidden.get() {
            self.bring_to_front();
        }
        self.explain_close(closed, game_dir, chat);
    }

    /// Returns false when the game is not there.
    pub fn set_game_dir(&self, dir: PathBuf) -> bool {
        let Some(window) = self.window.upgrade() else { return false };
        if !game::has_game(&dir) {
            return false;
        }
        {
            let mut state = self.state.borrow_mut();
            state.store.data.use_game_dir(&dir);
        }
        window.set_dialog_error(SharedString::new());
        self.profiles_changed();
        // The folder was chosen for this server.
        self.edit_server_settings(|settings| settings.game_dir = None);
        self.refresh_join_profile();
        true
    }
}

/// From 1970.
fn seconds(time: Option<SystemTime>) -> u64 {
    let time = time.and_then(|time| time.duration_since(UNIX_EPOCH).ok());
    time.unwrap_or_default().as_secs()
}

/// Starts the game with the command line, without a window. Returns what to
/// tell the user when it fails.
pub fn launch_direct(direct: args::Direct, settings: &store::Data) -> Result<(), SharedString> {
    let language = Language::from_code(&settings.language);
    let texts = texts::load(language);
    if let Some(game) = running::find("") {
        if !game.is_leftover() {
            return Err(texts.game_open);
        }
        game.wait();
    }
    let address = net::resolve(&direct.host, direct.port).ok_or(Failure::Address);
    let result = address.and_then(|address| {
        let launch = game::Launch {
            nickname: direct.nickname,
            password: direct.password,
            ip: *address.ip(),
            port: direct.port,
            game_dir: direct.game_dir,
            custom_exe: String::new(),
            data_dir: store::data_dir(),
            omp_client: direct.omp_client,
            skip_loading: settings.skip_loading_screen,
            extra_shots: settings.extra_screenshots,
            pause_menu: !settings.original_pause_menu,
            camera: settings.camera(),
            language,
        };
        game::launch(&launch, &|_| ()).map_err(Failure::Launch)
    });
    // The screenshots are saved from here while the game is open.
    let result = result.map(|mut game| {
        let _ = game.wait();
    });
    result.map_err(|failure| describe(&failure, texts).0)
}

fn describe(failure: &Failure, texts: Texts) -> (SharedString, JoinAction) {
    let error = match failure {
        Failure::Address => {
            warn!("The address of the server was not found");
            return (texts.error_address, JoinAction::None);
        }
        Failure::Launch(error) => error,
    };
    warn!("The game could not be started: {error}");
    match error {
        LauncherError::AccessDenied(_) => (texts.error_admin, JoinAction::Admin),
        LauncherError::Network(_) => (texts.error_download, JoinAction::None),
        LauncherError::NotFound(file) if file == SAMP_DLL => {
            (texts.error_no_samp, JoinAction::Browse)
        }
        LauncherError::NotFound(_) => (texts.error_no_game, JoinAction::Browse),
        LauncherError::Process(_) => (texts.error_closed, JoinAction::None),
        _ => (texts.error_start, JoinAction::None),
    }
}

/// Opens this same launcher asking for administrator permissions.
pub fn run_as_admin() -> bool {
    use std::os::windows::ffi::OsStrExt;
    let Ok(exe) = std::env::current_exe() else { return false };
    let exe: Vec<u16> = exe.as_os_str().encode_wide().chain(Some(0)).collect();
    // This one is still open for a moment.
    let arguments: Vec<u16> = args::NEW_INSTANCE.encode_utf16().chain(Some(0)).collect();
    // SAFETY: the texts end in zero and outlive the call.
    let result = unsafe {
        ShellExecuteW(
            std::ptr::null_mut(),
            windows_sys::core::w!("runas"),
            exe.as_ptr(),
            arguments.as_ptr(),
            std::ptr::null(),
            SW_SHOWNORMAL,
        )
    };
    // Documented: more than 32 means that it started.
    result as usize > 32
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn says_what_is_wrong_with_the_game() {
        let texts = texts::load(Language::English);
        let dir = std::env::temp_dir().join(format!("omp-launcher-join-{}", std::process::id()));
        std::fs::create_dir_all(&dir).unwrap();
        let mut game = vec![0; 0x1000];
        game[..2].copy_from_slice(b"MZ");
        game[0x3c] = 64;
        game[64..68].copy_from_slice(b"PE\0\0");
        game[64 + 6] = 1;
        std::fs::write(dir.join("other.exe"), &game).unwrap();
        game[64 + 24..64 + 32].copy_from_slice(b".securom");

        assert_eq!(problem(&dir, "", &texts), Some(texts.error_no_game.clone()));
        std::fs::write(dir.join("gta_sa.exe"), &game).unwrap();
        assert_eq!(problem(&dir, "", &texts), Some(texts.error_no_samp.clone()));
        std::fs::write(dir.join(SAMP_DLL), b"").unwrap();
        assert_eq!(problem(&dir, "", &texts), Some(texts.wrong_exe.clone()));
        // It is only a warning.
        assert_eq!(missing(&dir, &texts), None);
        // What counts is the executable that will be opened.
        assert_eq!(problem(&dir, "other.exe", &texts), None);
        std::fs::remove_dir_all(dir).unwrap();
    }
}
