//! The launcher: one process, one window and no installer.
#![windows_subsystem = "windows"]

mod archives;
mod args;
mod camera;
mod catalog;
mod client_texts;
mod clone;
mod components;
mod connection;
mod constants;
mod corners;
mod crash;
mod diagnosis;
mod errors;
mod favorites;
mod files;
mod filter;
mod gallery;
mod game;
mod github;
mod icons;
mod inject;
mod join;
mod links;
mod logger;
mod mods;
mod net;
mod omp_client;
mod own_mods;
mod packages;
mod pause_menu;
mod profiles;
mod running;
mod samp;
mod samp_settings;
mod screen;
mod screenshots;
mod settings;
mod shortcut;
mod store;
mod system;
mod text;
mod texts;
mod tray;
mod updates;
mod user_files;

use std::cell::{Cell, RefCell};
use std::cmp::Ordering;
use std::collections::{HashMap, HashSet};
use std::net::{Ipv4Addr, SocketAddrV4};
use std::path::PathBuf;
use std::rc::Rc;
use std::sync::mpsc::{channel, Sender};
use std::time::Duration;

use args::Args;
use filter::Filter;
use join::Joining;
use net::{Command, Reply, Server};
use slint::winit_030::winit::dpi::PhysicalPosition;
use slint::winit_030::winit::event::{ElementState, TouchPhase, WindowEvent};
use slint::winit_030::{EventResult, WinitWindowAccessor};
use store::{SavedServer, Store};
use texts::Language;

use slint::{Model, ModelNotify, ModelRc, ModelTracker, SharedString, VecModel};

slint::include_modules!();

/// Extra rows pinged above and below the visible ones.
const OVERSCAN_ROWS: usize = 4;

/// Highest ping, in milliseconds, of a good, an acceptable and a poor connection.
const GOOD_PING: u32 = 190;
const ACCEPTABLE_PING: u32 = 300;
const POOR_PING: u32 = 400;

const TAB_PARTNERS: i32 = 1;
const TAB_FAVORITES: i32 = 2;
const TAB_RECENT: i32 = 3;
const TAB_PROFILES: i32 = 4;
const TAB_MODS: i32 = 5;
/// Names for the log.
const TAB_NAMES: [&str; 6] = ["all", "partners", "favorites", "recent", "profiles", "mods"];

/// A server that answered these pings, but not who is playing, does not tell
/// it. The players are asked with the first ping, and again with the third.
const ANSWERS_BEFORE_HIDDEN: usize = 5;

/// Tab of the settings, in dialogs.slint.
const SETTINGS_DIAGNOSIS: i32 = 5;

/// Several changes in a row, like typing a nickname, are saved together.
const SAVE_DELAY: Duration = Duration::from_millis(500);
/// An address is looked up once it seems to be complete.
const SEARCH_DELAY: Duration = Duration::from_millis(350);
/// What the window does when it is minimized, before releasing its memory.
const MINIMIZE_TIME: Duration = Duration::from_secs(2);
/// How often the players of the whole list are counted again.
const COUNTS_TIME: Duration = Duration::from_secs(10 * 60);
const TOAST_TIME: Duration = Duration::from_millis(2500);
const TOAST_LETTER_TIME: Duration = Duration::from_millis(60);

/// The lists hold indexes into `servers`, where nothing is ever removed.
struct State {
    servers: Vec<Server>,
    by_key: HashMap<String, usize>,
    /// Saved names may lead to a server that is also in the list.
    by_addr: HashMap<SocketAddrV4, Vec<usize>>,
    /// The public list, in its order.
    listed: Vec<usize>,
    favorites: Vec<usize>,
    /// The last one is the most recent.
    recent: Vec<usize>,
    passwords: HashMap<usize, String>,
    /// What the list shows.
    rows: Vec<usize>,
    selected: Option<usize>,
    joining: Option<Joining>,
    /// The game is open. See `watch_open_game`.
    playing: bool,
    /// How the last game ended, since the launcher was opened.
    last_close: Option<diagnosis::LastClose>,
    store: Store,
    query: String,
    /// Where the address in the query leads to.
    query_addr: Option<(Ipv4Addr, Option<u16>)>,
    filter: Filter,
    tab: i32,
    sort: Option<(Column, bool)>,
    visible: (usize, usize),
    history: connection::History,
    chart_size: (f32, f32),
    /// By game folder.
    game_details: HashMap<String, profiles::Details>,
    /// `None` while a new one is being created.
    editing_profile: Option<usize>,
    installing_in: Option<PathBuf>,
    /// The game to make a copy of.
    cloning: Option<PathBuf>,
    gallery: gallery::Gallery,
    mods: mods::Mods,
    /// The file of a version of the launcher that is newer than this one.
    new_version: Option<github::Asset>,
}

impl State {
    /// Adds a server, or updates it with what the public list says.
    /// The ones on screen, and some more around them.
    fn visible_servers(&self) -> &[usize] {
        let (first, count) = self.visible;
        let start = first.saturating_sub(OVERSCAN_ROWS).min(self.rows.len());
        let end = (first + count + OVERSCAN_ROWS).min(self.rows.len());
        &self.rows[start..end]
    }

    fn add(&mut self, server: Server) -> usize {
        let key = server.key();
        if let Some(&index) = self.by_key.get(&key) {
            let Server { ping, offline, .. } = self.servers[index];
            self.servers[index] = Server { ping, offline, ..server };
            return index;
        }
        let index = self.servers.len();
        if let Some(addr) = server.addr {
            self.by_addr.entry(addr).or_default().push(index);
        }
        self.by_key.insert(key, index);
        self.servers.push(server);
        index
    }

    fn add_saved(&mut self, saved: SavedServer) -> usize {
        let index = match self.by_key.get(&format!("{}:{}", saved.host, saved.port)) {
            Some(&index) => index,
            None => self.add(Server {
                addr: saved.host.parse().ok().map(|ip| SocketAddrV4::new(ip, saved.port)),
                host: saved.host,
                port: saved.port,
                hostname: saved.hostname,
                mode: saved.game_mode,
                language: saved.language,
                password: !saved.password.is_empty(),
                players: 0,
                max_players: 0,
                omp: saved.using_omp,
                partner: false,
                ping: None,
                offline: false,
                discord: String::new(),
            }),
        };
        if !saved.password.is_empty() {
            self.passwords.insert(index, saved.password);
        }
        index
    }

    /// Tells whether it was not there yet.
    fn add_favorite(&mut self, saved: SavedServer) -> bool {
        let index = self.add_saved(saved);
        let is_new = !self.favorites.contains(&index);
        if is_new {
            self.favorites.push(index);
        }
        is_new
    }

    fn load_saved(&mut self) {
        let (favorites, recent) =
            (self.store.data.favorites.clone(), self.store.data.recently_joined.clone());
        self.favorites = unique(favorites.into_iter().map(|saved| self.add_saved(saved)).collect());
        self.recent = unique(recent.into_iter().map(|saved| self.add_saved(saved)).collect());
    }

    fn save(&mut self) {
        let saved = |index: &usize| {
            let server = &self.servers[*index];
            SavedServer {
                host: server.host.clone(),
                port: server.port,
                hostname: server.hostname.clone(),
                game_mode: server.mode.clone(),
                language: server.language.clone(),
                password: self.passwords.get(index).cloned().unwrap_or_default(),
                using_omp: server.omp,
            }
        };
        self.store.data.favorites = self.favorites.iter().map(saved).collect();
        self.store.data.recently_joined = self.recent.iter().map(saved).collect();
        self.store.save();
    }

    /// The addresses that the user saved or played in.
    fn known_servers(&self) -> HashSet<String> {
        let saved = self.favorites.iter().chain(&self.recent);
        let settings = self.store.data.per_server_settings.iter();
        saved
            .map(|&index| self.servers[index].key())
            .chain(settings.map(|settings| settings.ip_port.clone()))
            .collect()
    }

    fn selected_addr(&self) -> Option<SocketAddrV4> {
        self.selected.and_then(|index| self.servers[index].addr)
    }
}

fn unique(indexes: Vec<usize>) -> Vec<usize> {
    let mut seen = HashSet::new();
    indexes.into_iter().filter(|index| seen.insert(*index)).collect()
}

/// Bars that a row shows: see `ServerRow` in common.slint.
fn signal(server: &Server) -> i32 {
    match server.ping {
        _ if server.offline => 0,
        None => -1,
        Some(..=GOOD_PING) => 4,
        Some(..=ACCEPTABLE_PING) => 3,
        Some(..=POOR_PING) => 2,
        Some(_) => 1,
    }
}

/// Rows are built on demand, only for the ones on screen.
struct ServerModel {
    state: Rc<RefCell<State>>,
    notify: ModelNotify,
}

impl Model for ServerModel {
    type Data = ServerRow;

    fn row_count(&self) -> usize {
        self.state.borrow().rows.len()
    }

    fn row_data(&self, row: usize) -> Option<ServerRow> {
        let state = self.state.borrow();
        let server = &state.servers[*state.rows.get(row)?];
        Some(ServerRow {
            hostname: server.hostname.as_str().into(),
            ping: server.ping.map_or("-".into(), |ping| slint::format!("{ping}")),
            mode: server.mode.as_str().into(),
            players: slint::format!("{}", server.players),
            max_players: slint::format!("{}", server.max_players),
            language: server.language.as_str().into(),
            omp: server.omp,
            locked: server.password,
            signal: signal(server),
        })
    }

    fn model_tracker(&self) -> &dyn ModelTracker {
        &self.notify
    }
}

struct Ui {
    window: slint::Weak<MainWindow>,
    state: Rc<RefCell<State>>,
    servers: Rc<ServerModel>,
    players: Rc<VecModel<Entry>>,
    rules: Rc<VecModel<Entry>>,
    filter_languages: Rc<VecModel<Choice>>,
    profiles: Rc<VecModel<ProfileRow>>,
    mods: Rc<VecModel<ModRow>>,
    commands: Sender<Command>,
    save_timer: slint::Timer,
    search_timer: slint::Timer,
    toast_timer: slint::Timer,
    covers_timer: slint::Timer,
    chats_timer: slint::Timer,
    counts_timer: slint::Timer,
    /// The name of the executable changed, and the user was not told yet.
    custom_exe_edited: Cell<bool>,
    /// The launcher was opened by a shortcut, and its window was not needed yet.
    hidden: Cell<bool>,
}

thread_local! {
    /// Reached from the network threads through the event loop.
    static UI: RefCell<Option<Rc<Ui>>> = const { RefCell::new(None) };
}

fn with_ui(action: impl FnOnce(&Ui) + Send + 'static) {
    let _ = slint::invoke_from_event_loop(move || {
        let ui = UI.with_borrow(|ui| ui.clone());
        if let Some(ui) = ui {
            action(&ui);
        }
    });
}

impl Ui {
    /// Applies the tab, search and order to the list.
    fn refresh_rows(&self) {
        {
            let mut state = self.state.borrow_mut();
            let State {
                servers,
                listed,
                favorites,
                recent,
                rows,
                query,
                query_addr,
                filter,
                tab,
                sort,
                ..
            } = &mut *state;
            *rows = match *tab {
                TAB_PARTNERS => {
                    listed.iter().copied().filter(|&index| servers[index].partner).collect()
                }
                TAB_FAVORITES => favorites.clone(),
                TAB_RECENT => recent.iter().rev().copied().collect(),
                TAB_PROFILES | TAB_MODS => Vec::new(),
                _ => listed.clone(),
            };
            rows.retain(|&index| {
                let server = &servers[index];
                filter.allows(server)
                    && (query.is_empty()
                        || server.hostname.to_lowercase().contains(query.as_str())
                        || server.mode.to_lowercase().contains(query.as_str())
                        || (query.contains('.') && server.key().contains(query.as_str()))
                        || query_addr.is_some_and(|(ip, port)| server.is_at(ip, port)))
            });
            if let Some((column, reverse)) = *sort {
                rows.sort_by(|&a, &b| {
                    let order = compare(&servers[a], &servers[b], column);
                    if reverse {
                        order.reverse()
                    } else {
                        order
                    }
                });
            }
        }
        self.servers.notify.reset();
        self.refresh_totals();
        self.refresh_selection();
        self.send_visible();
    }

    fn search(&self, text: &str) {
        let query = text.trim().to_lowercase();
        let address = favorites::searched_address(&query);
        {
            let mut state = self.state.borrow_mut();
            state.query = query.clone();
            state.query_addr = None;
        }
        reset_list(self);
        self.search_timer.stop();
        let Some((host, port)) = address else { return };
        // The lists only have numeric addresses.
        self.search_timer.start(slint::TimerMode::SingleShot, SEARCH_DELAY, move || {
            let (query, host) = (query.clone(), host.clone());
            std::thread::spawn(move || {
                let Some(addr) = net::resolve(&host, port.unwrap_or_default()) else { return };
                with_ui(move |ui| {
                    if ui.state.borrow().query == query {
                        ui.state.borrow_mut().query_addr = Some((*addr.ip(), port));
                        reset_list(ui);
                    }
                });
            });
        });
    }

    fn send_visible(&self) {
        let state = self.state.borrow();
        let visible =
            state.visible_servers().iter().filter_map(|&i| state.servers[i].addr).collect();
        let _ = self.commands.send(Command::Visible(visible));
    }

    fn select_row(&self, row: usize) {
        let server = self.state.borrow().rows.get(row).copied();
        self.select(server);
    }

    fn select(&self, selected: Option<usize>) {
        {
            let mut state = self.state.borrow_mut();
            if state.selected == selected {
                return;
            }
            state.selected = selected;
            state.history.clear();
            let _ = self.commands.send(Command::Select(state.selected_addr()));
        }
        self.players.set_vec(Vec::new());
        self.rules.set_vec(Vec::new());
        self.refresh_selection();
        self.refresh_chart();
    }

    fn refresh_selection(&self) {
        let Some(window) = self.window.upgrade() else { return };
        let state = self.state.borrow();
        window.set_has_selection(state.selected.is_some());
        let Some(index) = state.selected else {
            window.set_selected_index(-1);
            window.set_selected(Selected::default());
            return;
        };
        let server = &state.servers[index];
        let row = state.rows.iter().position(|&i| i == index);
        window.set_selected_index(row.map_or(-1, |row| row as i32));
        let website = self.rules.iter().find(|rule| rule.name == "weburl").map(|rule| rule.value);
        let website: SharedString = website.unwrap_or_default();
        window.set_selected(Selected {
            hostname: server.hostname.as_str().into(),
            address: server.key().into(),
            players: slint::format!("{}/{}", server.players, server.max_players),
            language: server.language.as_str().into(),
            mode: server.mode.as_str().into(),
            website_url: net::website(&website).unwrap_or_default().into(),
            discord_url: net::website(&server.discord).unwrap_or_default().into(),
            website,
            omp: server.omp,
            favorite: state.favorites.contains(&index),
            played: state.store.data.played(&server.key()),
        });
    }

    fn refresh_chart(&self) {
        let Some(window) = self.window.upgrade() else { return };
        let state = self.state.borrow();
        let Some(server) = state.selected.map(|index| &state.servers[index]) else { return };
        let stats = state.history.stats();
        let milliseconds =
            |value: Option<u32>| value.map_or("-".into(), |value| slint::format!("{value} ms"));
        let shape = state.history.shape(state.chart_size.0, state.chart_size.1);
        let half = state.history.half_scale();
        let client = state.history.client_shape(state.chart_size.0, state.chart_size.1);
        window.set_players_hidden(
            server.players > 0 && state.history.answered() >= ANSWERS_BEFORE_HIDDEN,
        );
        window.set_connection(Connection {
            signal: signal(server),
            ping: server.ping.map_or("-".into(), |ping| slint::format!("{ping}")),
            average: milliseconds(stats.as_ref().map(|stats| stats.average)),
            jitter: milliseconds(stats.as_ref().map(|stats| stats.jitter)),
            line: shape.line.into(),
            area: shape.area.into(),
            has_last: shape.last.is_some(),
            last_x: shape.last.unwrap_or_default().0,
            last_y: shape.last.unwrap_or_default().1,
            top: slint::format!("{}", half * 2),
            middle: slint::format!("{half}"),
            straight: client.line.into(),
            dots: client.dots.into(),
            step: client.step as i32,
        });
    }

    fn apply(&self, replies: Vec<(SocketAddrV4, Reply)>) {
        let mut changed = HashSet::new();
        let mut selection_changed = false;
        let mut info_changed = false;
        let mut chart_changed = false;
        for (addr, reply) in replies {
            let mut state = self.state.borrow_mut();
            let Some(indexes) = state.by_addr.get(&addr).cloned() else { continue };
            let is_selected = state.selected.is_some_and(|index| indexes.contains(&index));
            match reply {
                Reply::Ping(ping) => {
                    if is_selected {
                        state.history.push(Some(ping));
                        chart_changed = true;
                    }
                    for index in indexes {
                        if state.servers[index].set_ping(Some(ping)) {
                            changed.insert(index);
                        }
                    }
                }
                Reply::Lost { offline } => {
                    if is_selected {
                        state.history.push(None);
                        chart_changed = true;
                    }
                    for index in indexes.into_iter().filter(|_| offline) {
                        if state.servers[index].set_ping(None) {
                            changed.insert(index);
                        }
                    }
                }
                Reply::Info(info) => {
                    for index in indexes {
                        if state.servers[index].update(&info) {
                            changed.insert(index);
                            info_changed = true;
                            selection_changed |= is_selected;
                        }
                    }
                }
                Reply::Players(players) if is_selected => {
                    let entries = players.into_iter().map(|(name, score)| Entry {
                        name: name.into(),
                        value: slint::format!("{score}"),
                    });
                    self.players.set_vec(entries.collect::<Vec<_>>());
                }
                Reply::Rules(rules) if is_selected => {
                    let entries = rules
                        .into_iter()
                        .map(|(name, value)| Entry { name: name.into(), value: value.into() });
                    self.rules.set_vec(entries.collect::<Vec<_>>());
                    selection_changed = true;
                }
                _ => {}
            }
        }

        let rows: Vec<usize> = {
            let state = self.state.borrow();
            let changed_rows = state.rows.iter().enumerate();
            changed_rows.filter(|(_, index)| changed.contains(index)).map(|(row, _)| row).collect()
        };
        for row in rows {
            self.servers.notify.row_changed(row);
        }
        if selection_changed {
            self.refresh_selection();
        }
        // The ping of the chart is also there.
        if selection_changed || chart_changed {
            self.refresh_join();
        }
        if info_changed {
            self.refresh_totals();
        }
        if chart_changed {
            self.refresh_chart();
        }
    }
}

impl Ui {
    fn save_later(&self) {
        let state = self.state.clone();
        self.save_timer.start(slint::TimerMode::SingleShot, SAVE_DELAY, move || {
            state.borrow_mut().save();
        });
    }

    fn show_toast(&self, kind: Notice, text: impl FnOnce(Texts) -> SharedString) {
        let Some(window) = self.window.upgrade() else { return };
        let text = text(window.global::<App>().get_texts());
        log::info!("Told the user: {text}");
        // The long ones need more time to be read.
        let time = TOAST_TIME.max(TOAST_LETTER_TIME * text.chars().count() as u32);
        window.set_toast_kind(kind);
        window.set_toast(text);
        self.toast_timer.start(slint::TimerMode::SingleShot, time, move || {
            window.set_toast(SharedString::new());
        });
    }

    fn apply_language(&self) {
        let Some(window) = self.window.upgrade() else { return };
        let language = Language::from_code(&self.state.borrow().store.data.language);
        let texts = texts::load(language);
        window.global::<App>().set_texts(texts);
        let index = Language::ALL.iter().position(|other| *other == language);
        window.set_language(index.unwrap_or_default() as i32);
        self.refresh_totals();
        self.refresh_filter();
        self.refresh_profiles();
        self.refresh_mods();
    }

    /// The first theme, unless the saved one is known.
    fn apply_theme(&self) {
        let Some(window) = self.window.upgrade() else { return };
        let theme = window.global::<Theme>();
        let chosen = match self.state.borrow().store.data.theme.as_str() {
            // They do not exist anymore: the closest one.
            "light" | "sand" => "openmp-light".to_string(),
            code => code.to_string(),
        };
        let index = theme.get_all().iter().position(|colors| colors.code == chosen.as_str());
        theme.set_current(index.unwrap_or_default() as i32);
        let is_square = theme.get_square();
        window.window().with_winit_window(|window| {
            if !corners::round_by_system(window, is_square) {
                corners::cut(window, is_square);
            }
        });
    }

    /// Counts the whole public list, whatever the filters show.
    fn refresh_totals(&self) {
        let Some(window) = self.window.upgrade() else { return };
        let state = self.state.borrow();
        if state.listed.is_empty() {
            window.set_totals(Totals::default());
            return;
        }
        let servers = || state.listed.iter().map(|&index| &state.servers[index]);
        let omp = servers().filter(|server| server.omp).count();
        let players = servers().map(|server| server.players as usize).sum();
        let language = Language::from_code(&state.store.data.language);
        // Their tabs do not have servers, so they have the ones of the whole list.
        let rows = match state.tab {
            TAB_PROFILES | TAB_MODS => &state.listed,
            _ => &state.rows,
        };
        let shown = || rows.iter().map(|&index| &state.servers[index]);
        let shown_players = shown().map(|server| server.players as usize).sum();
        let shown_slots = shown().map(|server| server.max_players as usize).sum();
        window.set_totals(Totals {
            samp: slint::format!("{}", language.number(state.listed.len() - omp)),
            omp: slint::format!("{}", language.number(omp)),
            players: slint::format!("{}", language.number(players)),
            shown: slint::format!("{}", language.number(rows.len())),
            shown_players: slint::format!("{}", language.number(shown_players)),
            shown_slots: slint::format!("{}", language.number(shown_slots)),
        });
    }

    /// The servers on screen say how many players they have, but the rest would
    /// keep forever the ones they had when the launcher was opened.
    fn refresh_counts(&self) {
        let Some(window) = self.window.upgrade() else { return };
        let is_away = self.hidden.get() || window.window().is_minimized();
        if is_away || self.state.borrow().listed.is_empty() {
            return;
        }
        std::thread::spawn(|| match net::fetch_servers() {
            Ok(servers) => with_ui(move |ui| ui.take_counts(&servers)),
            Err(error) => log::warn!("Could not refresh the players: {error}"),
        });
    }

    /// In their place: the list does not move while the user looks at it.
    fn take_counts(&self, servers: &[Server]) {
        {
            let mut state = self.state.borrow_mut();
            let on_screen: HashSet<usize> = state.visible_servers().iter().copied().collect();
            for server in servers {
                let Some(&index) = state.by_key.get(&server.key()) else { continue };
                if !on_screen.contains(&index) && state.selected != Some(index) {
                    state.servers[index].players = server.players;
                    state.servers[index].max_players = server.max_players;
                }
            }
        }
        self.refresh_totals();
        log::info!("Players refreshed");
    }

    fn refresh_nicknames(&self) {
        let Some(window) = self.window.upgrade() else { return };
        let state = self.state.borrow();
        let names = state.store.data.recent_nicknames.iter().map(SharedString::from);
        let names = VecModel::from(names.collect::<Vec<_>>());
        window.global::<App>().set_recent_nicknames(ModelRc::new(names));
    }

    fn refresh_filter(&self) {
        let Some(window) = self.window.upgrade() else { return };
        let state = self.state.borrow();
        let filter = &state.filter;
        window.set_only_omp(filter.only_omp);
        window.set_only_samp(filter.only_samp);
        window.set_only_with_players(filter.only_with_players);
        window.set_only_unlocked(filter.only_unlocked);
        window.set_only_with_room(filter.only_with_room);
        window.set_filtering(filter.is_active());
        let names = Language::from_code(&state.store.data.language).language_names();
        let choices = names.into_iter().zip(filter.languages);
        self.filter_languages.set_vec(
            choices
                .map(|(name, selected)| Choice { name: name.into(), selected })
                .collect::<Vec<_>>(),
        );
    }

    fn change_filter(&self, change: impl FnOnce(&mut Filter)) {
        change(&mut self.state.borrow_mut().filter);
        self.refresh_filter();
        reset_list(self);
    }

    fn move_favorite(&self, step: i32) {
        {
            let mut state = self.state.borrow_mut();
            let State { rows, favorites, selected: Some(selected), tab: TAB_FAVORITES, .. } =
                &mut *state
            else {
                return;
            };
            let Some(row) = rows.iter().position(|index| index == selected) else { return };
            // The neighbor on screen: a search may hide the one in the list.
            let Some(neighbor) =
                row.checked_add_signed(step as isize).and_then(|row| rows.get(row))
            else {
                return;
            };
            let position = |index: &usize| favorites.iter().position(|favorite| favorite == index);
            let (Some(a), Some(b)) = (position(selected), position(neighbor)) else { return };
            // Before the neighbor when it goes up, and after it when it goes down.
            let moved = favorites.remove(a);
            favorites.insert(b, moved);
        }
        self.refresh_rows();
        self.save_later();
    }

    fn copy_info(&self) {
        let Some(window) = self.window.upgrade() else { return };
        let state = self.state.borrow();
        let Some(index) = state.selected else { return };
        let server = &state.servers[index];
        // Not translated, like the previous launcher: it is meant to be shared.
        let info = slint::format!(
            "HostName: {}\nAddress: {}\nPlayers: {} / {}\nPing: {}\nMode: {}\nLanguage: {}\nUsing open.mp: {}",
            server.hostname,
            server.key(),
            server.players,
            server.max_players,
            server.ping.map_or("-".to_string(), |ping| ping.to_string()),
            server.mode,
            server.language,
            if server.omp { "Yes" } else { "No" }
        );
        drop(state);
        window.invoke_copy_text(info);
        self.show_toast(Notice::Done, |texts| texts.done_info_copied);
    }

    /// Only the address goes in it: the nickname, the profile and the password
    /// are the ones that the launcher has when it is used.
    fn create_shortcut(&self) {
        let server = {
            let state = self.state.borrow();
            let Some(index) = state.selected else { return };
            let server = &state.servers[index];
            // The public list may have anything.
            favorites::parse_address(&server.key())
                .map(|(host, port)| (server.hostname.clone(), format!("{host}:{port}")))
        };
        let Some((name, address)) = server else {
            return self.show_toast(Notice::Warning, |texts| texts.error_shortcut);
        };
        std::thread::spawn(move || {
            let result = shortcut::create(&name, &address);
            with_ui(move |ui| match result {
                Ok(_) => ui.show_toast(Notice::Done, |texts| texts.done_shortcut),
                Err(error) => {
                    log::warn!("Could not create the shortcut: {error}");
                    ui.show_toast(Notice::Warning, |texts| texts.error_shortcut);
                }
            });
        });
    }

    fn add_address(&self, address: &str) {
        let Some(window) = self.window.upgrade() else { return };
        let Some((host, port)) = favorites::parse_address(address) else {
            return self.show_error(|texts| texts.error_invalid_address);
        };
        let is_new = self.state.borrow_mut().add_favorite(favorites::server_at(host, port));
        window.set_dialog(Dialog::None);
        self.saved_servers_changed();
        if is_new {
            self.show_toast(Notice::Done, |texts| texts.done_added);
        } else {
            self.show_toast(Notice::Warning, |texts| texts.done_already);
        }
    }

    fn play_address(&self, address: &str) {
        let Some(window) = self.window.upgrade() else { return };
        let Some((host, port)) = favorites::parse_address(address) else { return };
        let server = self.state.borrow_mut().add_saved(favorites::server_at(host, port));
        window.set_dialog(Dialog::None);
        self.select(Some(server));
        self.resolve_saved();
        self.open_join();
    }

    fn bring_to_front(&self) {
        let Some(window) = self.window.upgrade() else { return };
        if self.hidden.replace(false) {
            screen::center(&window);
            if let Err(error) = window.show() {
                log::warn!("The window could not be shown: {error}");
            }
            let _ = self.commands.send(Command::Pause(false));
            self.go_online();
        }
        window.window().with_winit_window(|window| {
            tray::remove(window);
            window.set_visible(true);
        });
        window.window().set_minimized(false);
        window.window().with_winit_window(|window| window.focus_window());
    }

    /// What only matters to a window that can be seen.
    fn go_online(&self) {
        self.look_for_mod_updates();
        updates::check();
        load_list();
        self.counts_timer.start(slint::TimerMode::Repeated, COUNTS_TIME, || {
            with_ui(|ui| ui.refresh_counts());
        });
    }

    /// The user did not see the window because of a shortcut, and has to.
    fn show_if_away(&self) {
        let is_minimized =
            self.window.upgrade().is_some_and(|window| window.window().is_minimized());
        if self.hidden.get() || is_minimized {
            self.bring_to_front();
        }
    }

    /// Like `hide_in_tray`, for a window that was never shown.
    fn wait_in_tray(&self) {
        let Some(window) = self.window.upgrade() else { return };
        window.window().with_winit_window(|window| {
            if !tray::add(window) {
                log::warn!("There is no place for the icon: the launcher cannot be seen");
            }
        });
        slint::Timer::single_shot(MINIMIZE_TIME, game::release_memory);
    }

    /// While the user plays, a minimized launcher is only an icon next to the clock.
    fn hide_in_tray(&self) {
        let Some(window) = self.window.upgrade() else { return };
        if !self.state.borrow().playing {
            return;
        }
        window.window().with_winit_window(|window| {
            if window.is_minimized() != Some(true) {
                return;
            }
            if tray::add(window) {
                window.set_visible(false);
                slint::Timer::single_shot(MINIMIZE_TIME, game::release_memory);
            } else {
                log::warn!("There is no place for the icon: the launcher stays in the taskbar");
            }
        });
    }

    /// From another launcher, which leaves it to this one.
    fn open_message(&self, message: &str) {
        match message.strip_prefix(args::PLAY) {
            Some(address) => self.play_now(address.trim()),
            None => self.open_link(message),
        }
    }

    /// From a link, or from opening the launcher again.
    fn open_link(&self, link: &str) {
        let Some(window) = self.window.upgrade() else { return };
        self.bring_to_front();
        if let Some((host, port)) = favorites::parse_address(link) {
            window.set_address(slint::format!("{host}:{port}"));
            window.set_dialog(Dialog::Link);
        }
    }

    /// Finds the addresses of the saved servers that have a name.
    fn resolve_saved(&self) {
        let state = self.state.borrow();
        let unresolved =
            state.servers.iter().enumerate().filter(|(_, server)| server.addr.is_none());
        let names: Vec<_> =
            unresolved.map(|(index, server)| (index, server.host.clone(), server.port)).collect();
        if names.is_empty() {
            return;
        }
        std::thread::spawn(move || {
            for (index, host, port) in names {
                let addr = net::resolve(&host, port);
                with_ui(move |ui| {
                    {
                        let mut state = ui.state.borrow_mut();
                        let Some(addr) = addr else {
                            state.servers[index].set_ping(None);
                            let row = state.rows.iter().position(|&other| other == index);
                            drop(state);
                            if let Some(row) = row {
                                ui.servers.notify.row_changed(row);
                            }
                            return;
                        };
                        if state.servers[index].addr.is_some() {
                            return;
                        }
                        state.servers[index].addr = Some(addr);
                        state.by_addr.entry(addr).or_default().push(index);
                        if state.selected == Some(index) {
                            let _ = ui.commands.send(Command::Select(Some(addr)));
                        }
                    }
                    ui.send_visible();
                });
            }
        });
    }
}

impl Server {
    /// Any port of that address when there is none.
    fn is_at(&self, ip: Ipv4Addr, port: Option<u16>) -> bool {
        self.addr
            .is_some_and(|addr| *addr.ip() == ip && port.is_none_or(|port| addr.port() == port))
    }

    /// `None` when it does not answer. Tells whether something changed.
    fn set_ping(&mut self, ping: Option<u32>) -> bool {
        let changed = replace(&mut self.offline, ping.is_none());
        replace(&mut self.ping, ping) || changed
    }

    /// Tells whether something changed.
    fn update(&mut self, info: &net::Info) -> bool {
        let mut updated = replace(&mut self.password, info.password);
        updated |= replace(&mut self.players, info.players);
        updated |= replace(&mut self.max_players, info.max_players);
        updated |= replace(&mut self.mode, info.mode.clone());
        updated |= replace(&mut self.language, info.language.clone());
        if !info.hostname.is_empty() {
            updated |= replace(&mut self.hostname, info.hostname.clone());
        }
        updated
    }
}

/// Stores the value and tells whether it was different.
fn replace<T: PartialEq>(current: &mut T, new: T) -> bool {
    let different = *current != new;
    *current = new;
    different
}

fn compare(a: &Server, b: &Server, column: Column) -> Ordering {
    match column {
        Column::Name => a.hostname.to_lowercase().cmp(&b.hostname.to_lowercase()),
        // Servers without an answer go last.
        Column::Ping => a.ping.unwrap_or(u32::MAX).cmp(&b.ping.unwrap_or(u32::MAX)),
        Column::Mode => a.mode.to_lowercase().cmp(&b.mode.to_lowercase()),
        Column::Players => a.players.cmp(&b.players),
        Column::Language => a.language.to_lowercase().cmp(&b.language.to_lowercase()),
    }
}

fn main() -> Result<(), slint::PlatformError> {
    let args = match Args::parse(std::env::args().skip(1)) {
        Ok(args) if !args.help => args,
        result => {
            let error = result.err().unwrap_or_default();
            show_message(&format!("{error}\n\n{}", args::USAGE));
            return Ok(());
        }
    };
    if args.uninstall {
        remove_traces();
        return Ok(());
    }
    if let Some((ids, dir)) = args.components() {
        std::process::exit(components::run_installers(ids, dir));
    }
    if let Some(direct) = args.direct() {
        prepare_files();
        let settings = Store::load().data;
        let result = direct.and_then(|direct| {
            join::launch_direct(direct, &settings).map_err(|error| error.into())
        });
        screenshots::finish();
        if let Err(error) = result {
            show_message(&error);
        }
        return Ok(());
    }
    let play = match args.play() {
        Some(Err(error)) => {
            show_message(&error);
            return Ok(());
        }
        play => play.and_then(Result::ok),
    };
    let is_hidden = play.is_some();
    let message = match play {
        Some(address) => format!("{} {address}", args::PLAY),
        None => args.link.unwrap_or_default(),
    };
    if !args.new_instance && links::send_to_open_launcher(&message) {
        return Ok(());
    }

    prepare_files();
    let store = Store::load();
    if store.data.open_links {
        links::follow_moved_launcher();
    }
    let window = MainWindow::new()?;
    window.global::<App>().set_version(env!("CARGO_PKG_VERSION").into());
    describe_start(&store.data);

    window.set_nickname(store.data.nickname.as_str().into());
    window.set_side_lists(!store.data.hide_side_lists);

    let mut state = State {
        servers: Vec::new(),
        by_key: HashMap::new(),
        by_addr: HashMap::new(),
        listed: Vec::new(),
        favorites: Vec::new(),
        recent: Vec::new(),
        passwords: HashMap::new(),
        rows: Vec::new(),
        selected: None,
        joining: None,
        playing: false,
        last_close: None,
        store,
        query: String::new(),
        query_addr: None,
        filter: Filter::default(),
        tab: 0,
        sort: None,
        visible: (0, 0),
        history: Default::default(),
        chart_size: (0.0, 0.0),
        game_details: HashMap::new(),
        editing_profile: None,
        installing_in: None,
        cloning: None,
        gallery: Default::default(),
        mods: Default::default(),
        new_version: None,
    };
    state.load_saved();
    let state = Rc::new(RefCell::new(state));
    let (commands, receiver) = channel();
    let ui = Rc::new(Ui {
        window: window.as_weak(),
        servers: Rc::new(ServerModel { state: state.clone(), notify: ModelNotify::default() }),
        state,
        players: Rc::new(VecModel::default()),
        rules: Rc::new(VecModel::default()),
        filter_languages: Rc::new(VecModel::default()),
        profiles: Rc::new(VecModel::default()),
        mods: Rc::new(VecModel::default()),
        commands,
        save_timer: slint::Timer::default(),
        search_timer: slint::Timer::default(),
        toast_timer: slint::Timer::default(),
        covers_timer: slint::Timer::default(),
        chats_timer: slint::Timer::default(),
        counts_timer: slint::Timer::default(),
        custom_exe_edited: Cell::new(false),
        hidden: Cell::new(is_hidden),
    });
    window.set_servers(ui.servers.clone().into());
    window.set_players(ui.players.clone().into());
    window.set_rules(ui.rules.clone().into());
    window.set_filter_languages(ui.filter_languages.clone().into());
    window.set_profiles(ui.profiles.clone().into());
    window.set_mods(ui.mods.clone().into());
    UI.set(Some(ui.clone()));
    connect_window(&window);
    connect_list(&window, &ui);
    connect_dialogs(&window, &ui);
    join::connect(&window, &ui);
    settings::connect(&window, &ui);
    profiles::connect(&window, &ui);
    components::connect(&window, &ui);
    mods::connect(&window, &ui);
    updates::connect(&window, &ui);
    diagnosis::connect(&window, &ui);
    samp_settings::connect(&window, &ui);
    clone::connect(&window, &ui);
    gallery::connect(&window, &ui);
    ui.adopt_game_dir();
    ui.apply_language();
    ui.apply_theme();
    ui.refresh_nicknames();
    ui.resolve_saved();
    ui.watch_open_game();
    ui.check_mods();

    updates::remove_old();
    if is_hidden {
        let _ = ui.commands.send(Command::Pause(true));
    } else {
        ui.go_online();
    }
    std::thread::spawn(move || {
        let _ = net::run(receiver, |replies| with_ui(move |ui| ui.apply(replies)));
    });

    screen::center(&window);
    // The window has to exist to be brought to the front.
    let _ = slint::invoke_from_event_loop(move || with_ui(move |ui| ui.open_message(&message)));
    std::thread::spawn(|| links::listen(|message| with_ui(move |ui| ui.open_message(&message))));
    let result = if is_hidden { slint::run_event_loop_until_quit() } else { window.run() };
    screenshots::finish();
    ui.state.borrow_mut().save();
    log::info!("Launcher closed");
    result
}

/// What the uninstaller does not know about. The settings and the saved
/// servers stay, to find them again after installing the launcher later.
fn remove_traces() {
    let dir = store::data_dir();
    // Any of them may not exist.
    let _ = links::disable();
    let _ = files::ClientFiles::new(&dir).remove();
    logger::remove(&dir);
    updates::remove_old();
}

/// The files next to the executable: the ones to keep, and the log.
fn prepare_files() {
    let dir = store::data_dir();
    store::adopt_previous_names(&dir);
    logger::start(&dir);
    log::info!("---------- Launcher {} opened in {}", env!("CARGO_PKG_VERSION"), dir.display());
}

/// What may be needed to understand the rest of the log.
fn describe_start(data: &store::Data) {
    log::info!(
        "{} favorites, {} profiles, language {:?}, in use: {}, executable {:?}",
        data.favorites.len(),
        data.profiles.len(),
        Language::from_code(&data.language),
        data.game_dir,
        data.custom_exe
    );
    log::info!(
        "Skip the loading screen: {}, update by itself: the launcher {}, the mods {}",
        data.skip_loading_screen,
        data.auto_update_launcher,
        data.auto_update_mods
    );
    log::info!("{:?}", data.camera());
    std::thread::spawn(|| log::info!("{}", diagnosis::system()));
}

/// Downloads the public list and shows it.
fn load_list() {
    std::thread::spawn(|| {
        let servers = net::fetch_servers();
        with_ui(move |ui| {
            let Some(window) = ui.window.upgrade() else { return };
            let servers = match servers {
                Ok(servers) => servers,
                Err(error) => {
                    log::warn!("Could not load the server list: {error}");
                    window.set_load_state(2);
                    return;
                }
            };
            {
                let mut state = ui.state.borrow_mut();
                let total = servers.len();
                let known = state.known_servers();
                let servers =
                    net::without_repeated(servers, |server| known.contains(&server.key()));
                state.listed = unique(servers.into_iter().map(|s| state.add(s)).collect());
                let count = state.listed.len();
                log::info!("The list has {count} servers, and {} repeated ones", total - count);
            }
            window.set_load_state(1);
            ui.refresh_totals();
            ui.refresh_rows();
        });
    });
}

fn connect_window(window: &MainWindow) {
    let weak = window.as_weak();
    window.on_drag_window(move || {
        if let Some(window) = weak.upgrade() {
            window.window().with_winit_window(|window| window.drag_window());
        }
    });
    let weak = window.as_weak();
    window.on_toggle_maximize(move || {
        if let Some(window) = weak.upgrade() {
            let window = window.window();
            window.set_maximized(!window.is_maximized());
        }
    });
    let weak = window.as_weak();
    window.on_minimize(move || {
        if let Some(window) = weak.upgrade() {
            window.window().set_minimized(true);
        }
    });
    window.on_close_window(|| {
        let _ = slint::quit_event_loop();
    });
    // From the taskbar or the keyboard. Without a window to begin with, hiding
    // it would not be enough to leave.
    window.window().on_close_requested(|| {
        let _ = slint::quit_event_loop();
        slint::CloseRequestResponse::HideWindow
    });
}

fn connect_list(window: &MainWindow, ui: &Rc<Ui>) {
    icons::load(window, window.window().scale_factor());
    let commands = ui.commands.clone();
    let weak = window.as_weak();
    // Whether Windows rounds the corners, once it is known.
    let mut rounded = None;
    let mut mouse = PhysicalPosition::default();
    window.window().on_winit_window_event(move |window, event| {
        if let WindowEvent::Resized(_) = event {
            let is_square =
                weak.upgrade().is_some_and(|window| window.global::<Theme>().get_square());
            window.with_winit_window(|window| {
                let is_rounded = *rounded.get_or_insert_with(|| {
                    corners::hide_old_frame(window);
                    corners::round_by_system(window, is_square)
                });
                if !is_rounded {
                    corners::cut(window, is_square);
                }
            });
        }
        // The size does not tell it: without a frame, a minimized window has one.
        if let WindowEvent::Resized(_) = event {
            let is_minimized =
                window.with_winit_window(|window| window.is_minimized()).flatten() == Some(true);
            let _ = commands.send(Command::Pause(is_minimized));
            if is_minimized {
                with_ui(|ui| ui.hide_in_tray());
            }
        }
        if let (WindowEvent::ScaleFactorChanged { scale_factor, .. }, Some(window)) =
            (event, weak.upgrade())
        {
            icons::load(&window, *scale_factor as f32);
        }
        // The fields lose the focus with a click outside.
        let press = match event {
            WindowEvent::CursorMoved { position, .. } => {
                mouse = *position;
                None
            }
            WindowEvent::MouseInput { state: ElementState::Pressed, .. } => Some(mouse),
            WindowEvent::Touch(touch) if touch.phase == TouchPhase::Started => Some(touch.location),
            _ => None,
        };
        if let (Some(position), Some(window)) = (press, weak.upgrade()) {
            let position = position.to_logical::<f32>(window.window().scale_factor() as f64);
            let app = window.global::<App>();
            app.set_press_x(position.x);
            app.set_press_y(position.y);
            app.set_presses(app.get_presses().wrapping_add(1));
        }
        EventResult::Propagate
    });

    let handler = ui.clone();
    window.on_visible_changed(move |first, count| {
        let visible = (first.max(0) as usize, count.max(0) as usize);
        let previous = std::mem::replace(&mut handler.state.borrow_mut().visible, visible);
        if previous != visible {
            handler.send_visible();
        }
    });
    let handler = ui.clone();
    window.on_select(move |row| handler.select_row(row as usize));
    let handler = ui.clone();
    window.on_search(move |text| handler.search(&text));
    let handler = ui.clone();
    window.on_tab_changed(move |tab| {
        let previous = std::mem::replace(&mut handler.state.borrow_mut().tab, tab);
        log::info!("Tab: {}", TAB_NAMES.get(tab as usize).unwrap_or(&"?"));
        if previous == TAB_MODS && tab != TAB_MODS {
            handler.leave_mods();
        }
        handler.select(None);
        reset_list(&handler);
        if tab == TAB_PROFILES {
            handler.check_profiles();
            components::check();
        }
        if tab == TAB_MODS {
            handler.open_mods();
        }
    });
    let handler = ui.clone();
    window.on_sort(move |column| {
        let sort = {
            let mut state = handler.state.borrow_mut();
            // Unsorted -> descending -> ascending -> unsorted.
            state.sort = match state.sort {
                Some((current, false)) if current == column => Some((column, true)),
                Some((current, true)) if current == column => None,
                _ => Some((column, false)),
            };
            state.sort
        };
        if let Some(window) = handler.window.upgrade() {
            window.set_sorted_column(column);
            window.set_sort_direction(sort.map_or(0, |(_, reverse)| 1 + reverse as i32));
        }
        reset_list(&handler);
    });
    let handler = ui.clone();
    window.on_toggle_favorite(move || {
        let position = {
            let mut state = handler.state.borrow_mut();
            let Some(index) = state.selected else { return };
            let position = state.favorites.iter().position(|&favorite| favorite == index);
            match position {
                Some(position) => drop(state.favorites.remove(position)),
                None => state.favorites.push(index),
            }
            position
        };
        handler.save_later();
        handler.refresh_rows();
        if position.is_some() {
            handler.show_toast(Notice::Removed, |texts| texts.done_removed);
        } else {
            handler.show_toast(Notice::Done, |texts| texts.done_added);
        }
    });
    let handler = ui.clone();
    window.on_move_favorite(move |step| handler.move_favorite(step));
    let handler = ui.clone();
    window.on_copy_info(move || handler.copy_info());
    let handler = ui.clone();
    window.on_create_shortcut(move || handler.create_shortcut());
    let handler = ui.clone();
    window.on_address_copied(move || {
        handler.show_toast(Notice::Done, |texts| texts.done_address_copied);
    });
    let handler = ui.clone();
    window.on_clear_recent(move || {
        handler.select(None);
        handler.state.borrow_mut().recent.clear();
        handler.saved_servers_changed();
        handler.show_toast(Notice::Removed, |texts| texts.done_recent_cleared);
    });
    let handler = ui.clone();
    window.on_side_lists_changed(move |shown| {
        handler.state.borrow_mut().store.data.hide_side_lists = !shown;
        handler.save_later();
    });
    let weak = window.as_weak();
    window.on_retry(move || {
        if let Some(window) = weak.upgrade() {
            window.set_load_state(0);
        }
        load_list();
    });
    let handler = ui.clone();
    window.on_chart_resized(move |width, height| {
        handler.state.borrow_mut().chart_size = (width, height);
        handler.refresh_chart();
    });
}

fn connect_dialogs(window: &MainWindow, ui: &Rc<Ui>) {
    let weak = window.as_weak();
    window.on_open_filter(move || {
        if let Some(window) = weak.upgrade() {
            window.set_dialog(Dialog::Filter);
        }
    });
    let handler = ui.clone();
    window.on_filter_toggled(move |option| {
        handler.change_filter(|filter| filter.toggle(option));
    });
    let handler = ui.clone();
    window.on_filter_language_toggled(move |index| {
        handler.change_filter(|filter| {
            if let Some(chosen) = filter.languages.get_mut(index as usize) {
                *chosen = !*chosen;
            }
        });
    });
    let handler = ui.clone();
    window.on_filter_language_written(move |text| {
        let names = {
            let state = handler.state.borrow();
            Language::from_code(&state.store.data.language).language_names()
        };
        handler.change_filter(|filter| filter.write_languages(&text, &names));
    });
    let handler = ui.clone();
    window.on_filter_cleared(move || {
        if let Some(window) = handler.window.upgrade() {
            window.set_language_query(SharedString::new());
        }
        let was_active = handler.state.borrow().filter.is_active();
        handler.change_filter(|filter| *filter = Filter::default());
        if was_active {
            handler.show_toast(Notice::Done, |texts| texts.done_filters_cleared);
        }
    });

    let weak = window.as_weak();
    window.on_open_add(move || {
        let Some(window) = weak.upgrade() else { return };
        // Only an address: the clipboard may hold anything.
        let copied = favorites::parse_address(&window.invoke_clipboard_text());
        let address = copied.map(|(host, port)| slint::format!("{host}:{port}"));
        window.set_address(address.unwrap_or_default());
        window.set_dialog_error(SharedString::new());
        window.set_dialog(Dialog::Add);
    });
    let handler = ui.clone();
    window.on_add_address(move |address| handler.add_address(&address));
    let handler = ui.clone();
    window.on_play_address(move |address| handler.play_address(&address));
}

/// For the command line, where there is no window yet.
fn show_message(text: &str) {
    rfd::MessageDialog::new()
        .set_title("Open Multiplayer Launcher")
        .set_description(text.trim())
        .show();
}

fn reset_list(ui: &Ui) {
    if let Some(window) = ui.window.upgrade() {
        window.invoke_scroll_to_top();
    }
    ui.refresh_rows();
}
