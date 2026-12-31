//! The settings of SA-MP that can only be changed in the game, with commands,
//! or by editing its file, which is the same one for every copy of the game.

use std::path::PathBuf;
use std::rc::Rc;

use log::{info, warn};

use crate::errors::*;
use crate::user_files::{self, Config};
use crate::{MainWindow, Notice, SampSettings, Ui};

// The limits of samp.dll itself, and what it uses without a file.
const FPS: Number = Number { name: "fpslimit", min: 20, max: 90, default: 50 };
const LINES: Number = Number { name: "pagesize", min: 10, max: 20, default: 10 };
const FONT_SIZE: Number = Number { name: "fontsize", min: -3, max: 5, default: 0 };

struct Number {
    name: &'static str,
    min: i32,
    max: i32,
    default: i32,
}

impl Number {
    fn read(&self, config: &Config) -> i32 {
        let value = config.get(self.name).and_then(|value| value.parse().ok());
        value.unwrap_or(self.default).clamp(self.min, self.max)
    }

    fn write(&self, config: &mut Config, value: i32) {
        // One that is not changed stays as it is, even if it is not valid.
        if value != self.read(config) {
            config.set(self.name, Some(&value.clamp(self.min, self.max).to_string()));
        }
    }
}

type Switch = (&'static str, bool, fn(&mut SampSettings) -> &mut bool);

/// The value that turns each one on, and where it is shown.
const SWITCHES: [Switch; 7] = [
    ("timestamp", true, |settings| &mut settings.timestamps),
    ("fontweight", false, |settings| &mut settings.bold),
    ("disableheadmove", false, |settings| &mut settings.head_moves),
    ("audiomsgoff", false, |settings| &mut settings.audio_messages),
    ("nohudscalefix", false, |settings| &mut settings.hud_scale),
    ("nonametagstatus", false, |settings| &mut settings.away_status),
    ("multicore", true, |settings| &mut settings.multicore),
];

/// Without a value they are off, but this one.
const ON_BY_DEFAULT: &str = "multicore";

fn is_on(config: &Config, name: &str, on: bool) -> bool {
    let value = match config.get(name) {
        Some(value) => value.parse::<i32>().is_ok_and(|value| value != 0),
        None => name == ON_BY_DEFAULT,
    };
    value == on
}

fn read(config: &Config) -> SampSettings {
    let mut settings = SampSettings {
        fps: FPS.read(config),
        lines: LINES.read(config),
        font_size: FONT_SIZE.read(config),
        ..Default::default()
    };
    for (name, on, field) in SWITCHES {
        *field(&mut settings) = is_on(config, name, on);
    }
    settings
}

fn write(config: &mut Config, mut settings: SampSettings) {
    FPS.write(config, settings.fps);
    LINES.write(config, settings.lines);
    FONT_SIZE.write(config, settings.font_size);
    for (name, on, field) in SWITCHES {
        let wanted = *field(&mut settings);
        if wanted != is_on(config, name, on) {
            config.set(name, Some(if wanted == on { "1" } else { "0" }));
        }
    }
}

/// Only what is different, for the log.
fn changes(before: &SampSettings, after: &SampSettings) -> String {
    let (before, after) = (format!("{before:?}"), format!("{after:?}"));
    let pairs = before.split(['{', ',', '}']).zip(after.split(['{', ',', '}']));
    let changed: Vec<_> =
        pairs.filter(|(old, new)| old != new).map(|(_, new)| new.trim()).collect();
    changed.join(", ")
}

fn file() -> Result<PathBuf> {
    let dir = user_files::samp_dir().ok_or(LauncherError::NotFound("Documents".to_string()))?;
    Ok(dir.join("sa-mp.cfg"))
}

pub fn load() -> SampSettings {
    let config = file().and_then(|file| Config::read(&file, ""));
    config.map(|config| read(&config)).unwrap_or_else(|error| {
        warn!("Could not read the settings of SA-MP: {error}");
        read(&Config::empty())
    })
}

fn save(settings: SampSettings) -> Result<()> {
    let file = file()?;
    let mut config = Config::read(&file, "")?;
    write(&mut config, settings);
    config.write(&file)
}

pub fn connect(window: &MainWindow, ui: &Rc<Ui>) {
    let handler = ui.clone();
    window.on_samp_settings_changed(move || {
        let Some(window) = handler.window.upgrade() else { return };
        // SA-MP writes the same file.
        if !handler.blocked_by_game() {
            let settings = window.get_samp_settings();
            let before = load();
            match save(settings.clone()) {
                Ok(()) => info!("Changed in SA-MP: {}", changes(&before, &settings)),
                Err(error) => {
                    warn!("Could not save the settings of SA-MP: {error}");
                    handler.show_toast(Notice::Warning, |texts| texts.error_user_files);
                }
            }
        }
        window.set_samp_settings(load());
    });
}

#[cfg(test)]
mod tests {
    use super::*;

    fn lines(config: &Config) -> Vec<&str> {
        config.lines().iter().map(String::as_str).collect()
    }

    #[test]
    fn changes_only_what_was_changed() {
        let mut config = Config::parse("fpslimit=500\nmulticore=1\ndisableheadmove=1\nother=x");
        let mut settings = read(&config);
        assert_eq!((settings.fps, settings.lines, settings.font_size), (90, 10, 0));
        assert!(settings.multicore && !settings.head_moves && !settings.timestamps);
        assert!(settings.bold && settings.hud_scale && settings.away_status);

        write(&mut config, settings.clone());
        assert_eq!(lines(&config), ["fpslimit=500", "multicore=1", "disableheadmove=1", "other=x"]);
        settings.head_moves = true;
        settings.fps = 60;
        settings.timestamps = true;
        settings.bold = false;
        let after = changes(&read(&config), &settings);
        assert_eq!(after, "bold: false, fps: 60, head_moves: true, timestamps: true");
        write(&mut config, settings.clone());
        let expected = ["fpslimit=60", "multicore=1", "disableheadmove=0", "other=x"];
        assert_eq!(lines(&config)[..4], expected);
        assert_eq!(lines(&config)[4..], ["timestamp=1", "fontweight=1"]);
        assert_eq!(read(&config), settings);
    }

    #[test]
    fn knows_what_samp_uses_without_a_file() {
        let settings = read(&Config::empty());
        assert!(settings.multicore && settings.head_moves && !settings.timestamps);
        assert_eq!((settings.fps, settings.lines, settings.font_size), (50, 10, 0));
    }
}
