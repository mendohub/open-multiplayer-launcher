//! The folder where the game, SA-MP and open.mp keep what belongs to the
//! user, and the files with their settings.

use std::fs;
use std::path::{Path, PathBuf};

use encoding_rs::WINDOWS_1252;

use crate::constants::*;
use crate::errors::*;

/// Section and name of the only setting of open.mp that is used.
const OMP_SECTION: &str = "game";
const OMP_DISCORD: &str = "OMP_DIS";

/// It is the same one for every copy of the game.
pub fn dir() -> Option<PathBuf> {
    #[cfg(debug_assertions)]
    if let Some(documents) = std::env::var_os("OMP_LAUNCHER_TEST_DOCUMENTS") {
        return Some(PathBuf::from(documents).join(USER_FILES_DIR));
    }
    Some(dirs_next::document_dir()?.join(USER_FILES_DIR))
}

pub fn samp_dir() -> Option<PathBuf> {
    Some(dir()?.join("SAMP"))
}

/// Whether open.mp tells Discord where the user is playing.
pub fn shows_discord() -> bool {
    let file = omp_config().and_then(|file| Config::read(&file, OMP_SECTION));
    // The plugin does the same with a value that is not a number.
    file.is_ok_and(|file| file.get(OMP_DISCORD).is_some_and(|value| value.parse() != Ok(0)))
}

pub fn show_discord(shown: bool) -> Result<()> {
    let file = omp_config()?;
    let mut config = Config::read(&file, OMP_SECTION)?;
    config.set(OMP_DISCORD, Some(if shown { "1" } else { "0" }));
    config.write(&file)
}

fn omp_config() -> Result<PathBuf> {
    let dir = dir().ok_or(LauncherError::NotFound("Documents".to_string()))?;
    Ok(dir.join("omp.cfg"))
}

/// A text file with a `name=value` in each line. What is not understood stays
/// as it is.
pub struct Config {
    lines: Vec<String>,
    /// The one with the settings. Empty when the file has no sections.
    section: &'static str,
}

impl Config {
    pub fn empty() -> Self {
        Self { lines: Vec::new(), section: "" }
    }

    /// One that does not exist is empty.
    pub fn read(file: &Path, section: &'static str) -> Result<Self> {
        let content = match fs::read(file) {
            Ok(content) => content,
            Err(error) if error.kind() == std::io::ErrorKind::NotFound => Vec::new(),
            Err(error) => return Err(error.into()),
        };
        // Every byte is a letter there, so none of them is lost.
        let (text, _) = WINDOWS_1252.decode_without_bom_handling(&content);
        Ok(Self { lines: text.lines().map(str::to_owned).collect(), section })
    }

    pub fn write(&self, file: &Path) -> Result<()> {
        let mut text = self.lines.join("\r\n");
        if !text.is_empty() {
            text.push_str("\r\n");
        }
        if let Some(parent) = file.parent() {
            fs::create_dir_all(parent)?;
        }
        // Written aside first, so a power cut never leaves half a file.
        let partial = crate::samp::with_suffix(file, ".new");
        fs::write(&partial, WINDOWS_1252.encode(&text).0)?;
        fs::rename(&partial, file)?;
        Ok(())
    }

    #[cfg(test)]
    pub fn parse(text: &str) -> Self {
        Self { lines: text.lines().map(str::to_owned).collect(), section: "" }
    }

    #[cfg(test)]
    pub fn lines(&self) -> &[String] {
        &self.lines
    }

    pub fn get(&self, name: &str) -> Option<&str> {
        let line = self.lines.get(self.find(name)?)?;
        line.split_once('=').map(|(_, value)| value.trim())
    }

    /// `None` leaves it out.
    pub fn set(&mut self, name: &str, value: Option<&str>) {
        match (self.find(name), value) {
            (Some(index), Some(value)) => self.lines[index] = format!("{name}={value}"),
            (Some(index), None) => drop(self.lines.remove(index)),
            (None, Some(value)) => {
                let index = self.end_of_section();
                self.lines.insert(index, format!("{name}={value}"));
            }
            (None, None) => {}
        }
    }

    /// The lines of the section, without the one of its name.
    fn section_lines(&self) -> Option<std::ops::Range<usize>> {
        if self.section.is_empty() {
            return Some(0..self.lines.len());
        }
        let name = format!("[{}]", self.section);
        let start = self.lines.iter().position(|l| l.trim().eq_ignore_ascii_case(&name))? + 1;
        let len = self.lines[start..].iter().position(|line| line.trim().starts_with('['));
        Some(start..len.map_or(self.lines.len(), |len| start + len))
    }

    fn find(&self, name: &str) -> Option<usize> {
        let is_it = |index: &usize| {
            let line = self.lines[*index].split_once('=');
            line.is_some_and(|(other, _)| other.trim().eq_ignore_ascii_case(name))
        };
        self.section_lines()?.find(is_it)
    }

    fn end_of_section(&mut self) -> usize {
        let lines = self.section_lines().unwrap_or_else(|| {
            self.lines.push(format!("[{}]", self.section));
            self.lines.len()..self.lines.len()
        });
        let is_blank = |index: &usize| self.lines[*index].trim().is_empty();
        lines.end - lines.rev().take_while(is_blank).count()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn config(text: &str, section: &'static str) -> Config {
        Config { lines: text.lines().map(str::to_owned).collect(), section }
    }

    #[test]
    fn changes_only_what_it_is_told() {
        let mut found = config("pagesize=10\nfpslimit = 90 \nunknown\n\n", "");
        assert_eq!((found.get("PAGESIZE"), found.get("fpslimit")), (Some("10"), Some("90")));
        assert_eq!((found.get("unknown"), found.get("page")), (None, None));
        found.set("fpslimit", Some("60"));
        found.set("timestamp", Some("1"));
        found.set("pagesize", None);
        found.set("other", None);
        assert_eq!(found.lines, ["fpslimit=60", "unknown", "timestamp=1", ""]);
    }

    #[test]
    fn finds_its_section() {
        let mut found = config("OMP_DIS=5\n[game]\nOMP_SUN=1\n\n[other]\nOMP_DIS=7", "game");
        assert_eq!((found.get("OMP_DIS"), found.get("omp_sun")), (None, Some("1")));
        found.set("OMP_DIS", Some("1"));
        assert_eq!(found.lines[1..5], ["[game]", "OMP_SUN=1", "OMP_DIS=1", ""]);
        let mut empty = config("", "game");
        empty.set("OMP_DIS", Some("0"));
        assert_eq!(empty.lines, ["[game]", "OMP_DIS=0"]);
    }

    #[test]
    fn keeps_every_byte() {
        let dir = std::env::temp_dir().join(format!("omp-launcher-cfg-{}", std::process::id()));
        let file = dir.join("deep").join("sa-mp.cfg");
        let mut config = Config::read(&file, "").unwrap();
        assert!(config.lines.is_empty());
        config.set("a", Some("1"));
        config.write(&file).unwrap();
        assert_eq!(fs::read(&file).unwrap(), b"a=1\r\n");
        let all: Vec<u8> = (0x20..=0xff).collect();
        fs::write(&file, [&b"fontface="[..], &all, b"\r\n"].concat()).unwrap();
        let before = fs::read(&file).unwrap();
        Config::read(&file, "").unwrap().write(&file).unwrap();
        assert_eq!(fs::read(&file).unwrap(), before);
        fs::remove_dir_all(dir).unwrap();
    }
}
