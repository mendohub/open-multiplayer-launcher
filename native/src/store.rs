//! Settings and saved servers, in a file next to the executable so the
//! launcher can be moved around as a whole.

use std::fs;
use std::path::{Path, PathBuf};

use log::{info, warn};
use serde::{Deserialize, Serialize};
use slint::SharedString;

use crate::{camera, files, game, texts};

const FILE_NAME: &str = "omp-launcher.json";
/// The newest first: its files win.
const PREVIOUS_NAMES: [&str; 2] = ["samp-evolved", "samp-launcher"];
const MAX_RECENT_NICKNAMES: usize = 5;

#[derive(Serialize, Deserialize, Default, Clone, Debug, PartialEq)]
#[serde(default, rename_all = "camelCase")]
pub struct SavedServer {
    #[serde(rename = "ip")]
    pub host: String,
    pub port: u16,
    pub hostname: String,
    pub game_mode: String,
    pub language: String,
    pub password: String,
    pub using_omp: bool,
}

/// One of the copies of the game that the user has.
#[derive(Serialize, Deserialize, Default, Clone, Debug, PartialEq)]
#[serde(default, rename_all = "camelCase")]
pub struct Profile {
    pub name: String,
    pub game_dir: String,
}

#[derive(Serialize, Deserialize, Default, Clone, Debug, PartialEq)]
#[serde(default, rename_all = "camelCase")]
pub struct ServerSettings {
    pub ip_port: String,
    pub nickname: Option<String>,
    /// The profile to play there with. Without one, the one in use.
    pub game_dir: Option<String>,
    pub played_seconds: u64,
}

/// A game that this launcher opened, to know it again after being closed.
#[derive(Serialize, Deserialize, Default, Clone, Debug, PartialEq)]
#[serde(default, rename_all = "camelCase")]
pub struct Session {
    pub ip_port: String,
    pub game_dir: String,
    /// In seconds from 1970.
    pub started: u64,
}

// The names match what the previous launcher saved, so it can be imported.
#[derive(Serialize, Deserialize, Default, Clone, Debug, PartialEq)]
#[serde(default, rename_all = "camelCase")]
pub struct Data {
    #[serde(rename = "nickName")]
    pub nickname: String,
    /// The game to play with: the one of the active profile.
    #[serde(rename = "gtasaPath")]
    pub game_dir: String,
    pub profiles: Vec<Profile>,
    #[serde(rename = "customGameExe")]
    pub custom_exe: String,
    /// Empty to use the one of Windows.
    pub language: String,
    /// The `code` of one of `Theme.all`, in the interface.
    pub theme: String,
    pub hide_side_lists: bool,
    /// The links open this launcher, so they have to follow it when it moves.
    pub open_links: bool,
    pub skip_loading_screen: bool,
    /// In the cameras that the camera key goes through.
    pub first_person: bool,
    pub skip_cinematic_camera: bool,
    /// In degrees. None leaves the one of the game.
    pub field_of_view: Option<i32>,
    /// Each screenshot also without the chat nor the HUD, and only the chat.
    pub extra_screenshots: bool,
    /// The pause menu is the one for SA-MP unless the user turns it off.
    pub original_pause_menu: bool,
    pub auto_update_launcher: bool,
    /// Of the active profile.
    pub auto_update_mods: bool,
    /// The notice that is shown before installing the first mod.
    pub accepted_mods_notice: bool,
    pub recent_nicknames: Vec<String>,
    pub favorites: Vec<SavedServer>,
    pub recently_joined: Vec<SavedServer>,
    pub per_server_settings: Vec<ServerSettings>,
    pub session: Option<Session>,
    pub save_chats: bool,
}

pub struct Store {
    pub dir: PathBuf,
    pub data: Data,
    /// A file that could not be read is not overwritten.
    read_only: bool,
}

impl Store {
    pub fn load() -> Self {
        let dir = data_dir();
        let file = dir.join(FILE_NAME);
        let (data, read_only) = match fs::read(&file) {
            Ok(content) => match serde_json::from_slice(&content) {
                Ok(data) => (data, false),
                Err(error) => {
                    warn!("{} is damaged: {error}", file.display());
                    let backup = file.with_extension("damaged.json");
                    (Data::default(), fs::rename(&file, backup).is_err())
                }
            },
            Err(error) if error.kind() == std::io::ErrorKind::NotFound => (first_run(), false),
            Err(error) => {
                warn!("Could not read {}: {error}", file.display());
                (Data::default(), true)
            }
        };
        Self { dir, data, read_only }
    }

    pub fn save(&self) {
        if self.read_only {
            return;
        }
        let file = self.dir.join(FILE_NAME);
        // Written aside first, so a power cut never leaves half a file.
        let partial = file.with_extension("json.new");
        let result = serde_json::to_vec_pretty(&self.data)
            .map_err(std::io::Error::from)
            .and_then(|content| fs::write(&partial, content))
            .and_then(|()| fs::rename(&partial, &file));
        if let Err(error) = result {
            warn!("Could not save the settings: {error}");
        }
    }
}

impl Store {
    /// As if the launcher had never been used. The files of the user are not
    /// here: games, mods, screenshots and chats.
    pub fn reset(&mut self) {
        let _ = fs::remove_file(self.dir.join(FILE_NAME).with_extension("damaged.json"));
        for name in PREVIOUS_NAMES {
            let _ = fs::remove_file(self.dir.join(format!("{name}.json")));
        }
        // Found again as the first time, but without the name of the player.
        let game_dir = game::samp_settings().0.unwrap_or_default();
        let game_dir = game_dir.to_string_lossy().into_owned();
        self.data = Data { game_dir, ..Default::default() };
        // The user wants to lose even the one that could not be read.
        self.read_only = false;
        self.save();
    }
}

impl Data {
    pub fn camera(&self) -> camera::Options {
        let limits = |fov: i32| fov.clamp(camera::LOWEST_FOV, camera::HIGHEST_FOV);
        camera::Options {
            first_person: self.first_person,
            skip_cinematic: self.skip_cinematic_camera,
            fov: self.field_of_view.map(limits),
        }
    }

    pub fn add_recent_nickname(&mut self, name: &str) {
        self.recent_nicknames.retain(|other| !other.eq_ignore_ascii_case(name));
        self.recent_nicknames.insert(0, name.to_string());
        self.recent_nicknames.truncate(MAX_RECENT_NICKNAMES);
    }

    pub fn server_settings(&self, key: &str) -> Option<&ServerSettings> {
        self.per_server_settings.iter().find(|settings| settings.ip_port == key)
    }

    pub fn server_settings_mut(&mut self, key: &str) -> &mut ServerSettings {
        let position = self.per_server_settings.iter().position(|s| s.ip_port == key);
        let index = position.unwrap_or_else(|| {
            self.per_server_settings
                .push(ServerSettings { ip_port: key.to_string(), ..Default::default() });
            self.per_server_settings.len() - 1
        });
        &mut self.per_server_settings[index]
    }

    /// How long the user played there. Empty until the first minute.
    pub fn played(&self, key: &str) -> SharedString {
        let seconds = self.server_settings(key).map_or(0, |settings| settings.played_seconds);
        if seconds < 60 {
            return SharedString::new();
        }
        texts::duration(seconds).into()
    }

    /// The profile chosen for that server, if it still exists.
    pub fn own_profile(&self, key: &str) -> Option<usize> {
        let game_dir = self.server_settings(key)?.game_dir.as_ref()?;
        self.profiles.iter().position(|profile| profile.game_dir == *game_dir)
    }

    /// The game to play with in that server.
    pub fn game_dir_for(&self, key: &str) -> &str {
        self.own_profile(key).map_or(&self.game_dir, |index| &self.profiles[index].game_dir)
    }

    /// A profile has another folder now, or it was removed.
    pub fn move_own_profiles(&mut self, from: &str, to: Option<&str>) {
        for settings in &mut self.per_server_settings {
            if settings.game_dir.as_deref() == Some(from) {
                settings.game_dir = to.map(str::to_owned);
            }
        }
    }
}

/// Next to the executable, or the folder of the previous launcher when that
/// one cannot be written (e.g. Program Files).
pub fn data_dir() -> PathBuf {
    let exe_dir = std::env::current_exe()
        .ok()
        .and_then(|exe| exe.parent().map(Path::to_owned))
        .filter(|dir| is_writable(dir));
    exe_dir.or_else(files::previous_launcher_dir).unwrap_or_default()
}

/// The files had other names in earlier versions of this fork. Without this,
/// the settings and servers of the user would seem lost.
pub fn adopt_previous_names(dir: &Path) {
    for name in PREVIOUS_NAMES {
        for suffix in [".json", ".log", "-files"] {
            let previous = dir.join(format!("{name}{suffix}"));
            let current = dir.join(format!("omp-launcher{suffix}"));
            if previous.exists() && !current.exists() && fs::rename(&previous, &current).is_err() {
                // Something is using it.
                let _ = fs::copy(&previous, &current);
            }
        }
    }
}

pub fn is_writable(dir: &Path) -> bool {
    let probe = dir.join(".omp-launcher-write-test");
    let writable = fs::write(&probe, b"").is_ok();
    let _ = fs::remove_file(probe);
    writable
}

fn first_run() -> Data {
    let mut data = files::previous_launcher_dir()
        .and_then(|dir| import_webview(&dir.join("EBWebView/Default/Local Storage/leveldb")))
        .unwrap_or_default();
    let (game_dir, nickname) = game::samp_settings();
    if data.game_dir.is_empty() {
        data.game_dir = game_dir.map(|dir| dir.to_string_lossy().into_owned()).unwrap_or_default();
    }
    if data.nickname.is_empty() {
        data.nickname = nickname;
    }
    data
}

/// Reads what the previous launcher kept in the storage of its webview. It
/// works on a copy: the original may be in use, and it is never modified.
fn import_webview(storage: &Path) -> Option<Data> {
    if !storage.is_dir() {
        return None;
    }
    let copy = std::env::temp_dir().join(format!("omp-launcher-import-{}", std::process::id()));
    let result = (|| -> Result<Data, Box<dyn std::error::Error>> {
        fs::create_dir_all(&copy)?;
        for entry in fs::read_dir(storage)? {
            let entry = entry?;
            if entry.file_name() != "LOCK" && entry.file_type()?.is_file() {
                fs::copy(entry.path(), copy.join(entry.file_name()))?;
            }
        }
        let options = rusty_leveldb::Options { create_if_missing: false, ..Default::default() };
        let mut db = rusty_leveldb::DB::open(&copy, options)?;
        let mut merged = serde_json::Map::new();
        for name in
            ["settings-storage", "favorites-and-recentlyjoined-storage", "generic-state-storage"]
        {
            let value = ["https://tauri.localhost", "http://tauri.localhost"]
                .iter()
                .find_map(|origin| db.get(format!("_{origin}\0\u{1}{name}").as_bytes()));
            let Some(value) = value else { continue };
            let mut value: serde_json::Value = serde_json::from_str(&decode_storage(&value))?;
            if let Some(serde_json::Value::Object(state)) = value.get_mut("state").map(|s| s.take())
            {
                merged.extend(state);
            }
        }
        Ok(serde_json::from_value(serde_json::Value::Object(merged))?)
    })();
    let _ = fs::remove_dir_all(&copy);
    match result {
        Ok(data) => {
            info!("Imported {} favorites", data.favorites.len());
            Some(data)
        }
        Err(error) => {
            warn!("Could not import the previous settings: {error}");
            None
        }
    }
}

/// The first byte tells the encoding: 0 is UTF-16 and 1 is Latin-1.
fn decode_storage(value: &[u8]) -> String {
    match value.split_first() {
        Some((0, text)) => {
            let units = text.chunks_exact(2).map(|pair| u16::from_le_bytes([pair[0], pair[1]]));
            char::decode_utf16(units).map(|c| c.unwrap_or(char::REPLACEMENT_CHARACTER)).collect()
        }
        Some((_, text)) => text.iter().map(|&byte| byte as char).collect(),
        None => String::new(),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn keeps_the_files_with_the_previous_name() {
        let dir = std::env::temp_dir().join(format!("omp-launcher-names-{}", std::process::id()));
        fs::create_dir_all(dir.join("samp-evolved-files/omp")).unwrap();
        fs::write(dir.join("samp-evolved.json"), b"mine").unwrap();
        fs::write(dir.join("samp-launcher.json"), b"older").unwrap();
        adopt_previous_names(&dir);
        assert_eq!(fs::read(dir.join("omp-launcher.json")).unwrap(), b"mine");
        assert!(dir.join("omp-launcher-files/omp").is_dir());
        assert!(!dir.join("samp-evolved.json").exists());

        // What is already there with the new name is never replaced.
        fs::write(dir.join("samp-launcher.json"), b"old").unwrap();
        adopt_previous_names(&dir);
        assert_eq!(fs::read(dir.join("omp-launcher.json")).unwrap(), b"mine");
        fs::remove_dir_all(dir).unwrap();
    }

    #[test]
    fn reads_what_the_previous_launcher_saved() {
        let state = r#"{"nickName":"Carl","gtasaPath":"C:\\GTA","sampVersion":"custom","dataMerged":true,
            "favorites":[{"ip":"1.2.3.4","port":7777,"hostname":"Ñandú","ping":9999,"players":[],
            "rules":{},"password":"","usingOmp":true}],
            "perServerSettings":[{"ipPort":"1.2.3.4:7777","nickname":"CJ","sampVersion":"037R5_samp.dll"}]}"#;
        let data: Data = serde_json::from_str(state).unwrap();
        assert_eq!((data.nickname.as_str(), data.game_dir.as_str()), ("Carl", "C:\\GTA"));
        assert_eq!(data.favorites[0].hostname, "Ñandú");
        assert!(data.favorites[0].using_omp);
        let settings = data.server_settings("1.2.3.4:7777").unwrap();
        assert_eq!(settings.nickname.as_deref(), Some("CJ"));

        let saved = serde_json::to_string(&data).unwrap();
        assert_eq!(serde_json::from_str::<Data>(&saved).unwrap(), data);
    }

    #[test]
    fn a_server_can_have_its_own_profile() {
        let profile = |name: &str| Profile { name: name.into(), game_dir: name.into() };
        let mut data = Data {
            game_dir: "a".into(),
            profiles: vec![profile("a"), profile("b")],
            ..Default::default()
        };
        assert_eq!((data.own_profile("s"), data.game_dir_for("s")), (None, "a"));
        data.server_settings_mut("s").game_dir = Some("b".into());
        assert_eq!((data.own_profile("s"), data.game_dir_for("s")), (Some(1), "b"));
        data.profiles[1].game_dir = "c".into();
        assert_eq!(data.game_dir_for("s"), "a");
        data.move_own_profiles("b", Some("c"));
        assert_eq!(data.game_dir_for("s"), "c");
        data.move_own_profiles("c", None);
        assert_eq!(data.server_settings("s").unwrap().game_dir, None);
    }

    #[test]
    fn decodes_both_storage_encodings() {
        assert_eq!(decode_storage(&[1, b'a', 0xf1]), "añ");
        assert_eq!(decode_storage(&[0, b'a', 0, 0x20, 0x04]), "aР");
        assert_eq!(decode_storage(&[]), "");
    }
}
