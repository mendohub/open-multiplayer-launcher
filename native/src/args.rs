//! Command line. With all the data of a server the game starts right away,
//! without showing the launcher.

use std::path::{Path, PathBuf};

use crate::{favorites, game, links};

pub const USAGE: &str = "omp-launcher [samp://HOST:PORT]

omp-launcher --play HOST:PORT

omp-launcher --host HOST --port PORT --name NAME --gamepath PATH \
[--password PASSWORD] [--no-omp]

-h --host, -p --port, -P --password, -n --name, -g --gamepath";

/// Opens another launcher even if there is one already.
pub const NEW_INSTANCE: &str = "--new-instance";

/// Enters that server with what the launcher has saved for it, and only shows
/// its window if something is missing. For the shortcuts.
pub const PLAY: &str = "--play";

/// Only removes what the launcher left, for the uninstaller.
pub const UNINSTALL: &str = "--uninstall";

/// Only runs those installers, which are in that folder. See `components`.
pub const INSTALL_COMPONENTS: &str = "--install-components";
pub const COMPONENTS_DIR: &str = "--components-dir";

#[derive(Default, Debug, PartialEq)]
pub struct Args {
    pub help: bool,
    pub new_instance: bool,
    pub uninstall: bool,
    pub link: Option<String>,
    play: Option<String>,
    host: Option<String>,
    port: Option<String>,
    password: Option<String>,
    name: Option<String>,
    game_dir: Option<String>,
    no_omp: bool,
    components: Option<String>,
    components_dir: Option<String>,
}

pub struct Direct {
    pub host: String,
    pub port: u16,
    pub password: String,
    pub nickname: String,
    pub game_dir: PathBuf,
    pub omp_client: bool,
}

impl Args {
    pub fn parse(args: impl IntoIterator<Item = String>) -> Result<Self, String> {
        let mut parsed = Self::default();
        let mut args = args.into_iter();
        while let Some(arg) = args.next() {
            let (name, inline) = match arg.split_once('=') {
                Some((name, value)) if name.starts_with("--") => (name, Some(value.to_string())),
                _ => (arg.as_str(), None),
            };
            let target = match name {
                "--help" => {
                    parsed.help = true;
                    continue;
                }
                "--no-omp" => {
                    parsed.no_omp = true;
                    continue;
                }
                NEW_INSTANCE => {
                    parsed.new_instance = true;
                    continue;
                }
                UNINSTALL => {
                    parsed.uninstall = true;
                    continue;
                }
                "--host" | "-h" => &mut parsed.host,
                "--port" | "-p" => &mut parsed.port,
                "--password" | "-P" => &mut parsed.password,
                "--name" | "-n" => &mut parsed.name,
                "--gamepath" | "-g" => &mut parsed.game_dir,
                PLAY => &mut parsed.play,
                INSTALL_COMPONENTS => &mut parsed.components,
                COMPONENTS_DIR => &mut parsed.components_dir,
                _ if links::is_link(&arg) => {
                    parsed.link = Some(arg);
                    continue;
                }
                // The value is not repeated: it could be a password.
                _ => return Err("Unknown argument".to_string()),
            };
            let value = inline.or_else(|| args.next());
            *target = Some(value.ok_or_else(|| format!("Missing value of {name}"))?);
        }
        Ok(parsed)
    }

    /// The server to enter right away.
    pub fn play(&self) -> Option<Result<String, String>> {
        let address = favorites::parse_address(self.play.as_ref()?);
        let address = address.map(|(host, port)| format!("{host}:{port}"));
        Some(address.ok_or_else(|| "Invalid address".to_string()))
    }

    /// The components to install, and the folder with their installers.
    pub fn components(&self) -> Option<(&str, &Path)> {
        Some((self.components.as_deref()?, Path::new(self.components_dir.as_deref()?)))
    }

    /// The game to start, when nothing is missing to do so.
    pub fn direct(&self) -> Option<Result<Direct, String>> {
        let (host, port) = (self.host.as_ref()?, self.port.as_ref()?);
        let (name, dir) = (self.name.as_ref()?.trim(), self.game_dir.as_ref()?);
        let Some((host, port)) = favorites::parse_address(&format!("{host}:{port}")) else {
            return Some(Err("Invalid address".to_string()));
        };
        if !game::is_valid_nickname(name) {
            return Some(Err("Invalid nickname".to_string()));
        }
        if !game::has_game(Path::new(dir)) {
            return Some(Err(format!("gta_sa.exe not found in {dir}")));
        }
        let password = self.password.as_deref().unwrap_or_default();
        Some(Ok(Direct {
            host,
            port,
            password: password.chars().filter(|c| !c.is_control()).collect(),
            nickname: name.to_string(),
            game_dir: PathBuf::from(dir),
            omp_client: !self.no_omp,
        }))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn parse(line: &str) -> Result<Args, String> {
        Args::parse(line.split_whitespace().map(str::to_string))
    }

    #[test]
    fn reads_the_arguments() {
        let args = parse("-h 1.2.3.4 --port=7777 -n Carl -P a=b --no-omp").unwrap();
        assert_eq!(args.host.as_deref(), Some("1.2.3.4"));
        assert_eq!(args.port.as_deref(), Some("7777"));
        assert_eq!(args.password.as_deref(), Some("a=b"));
        assert!(args.no_omp && args.direct().is_none());
        assert!(parse("--uninstall").unwrap().uninstall && !args.uninstall);
        assert_eq!(parse("samp://a.b").unwrap().link.as_deref(), Some("samp://a.b"));
        assert!(parse("--port").is_err() && parse("whatever").is_err());
        let args = parse(r"--install-components=vc14,vc2010 --components-dir=C:\a=b").unwrap();
        assert_eq!(args.components(), Some(("vc14,vc2010", Path::new(r"C:\a=b"))));
        assert_eq!(parse("--install-components=vc14").unwrap().components(), None);
        let play = |line: &str| parse(line).unwrap().play();
        assert_eq!(play("--play 1.2.3.4:7777"), Some(Ok("1.2.3.4:7777".to_string())));
        assert_eq!(play("--play=A.b"), Some(Ok("a.b:7777".to_string())));
        assert!(play("--play nothing").unwrap().is_err() && play("samp://a.b").is_none());
        let bad = parse("-h 1.2.3.4 -p 7777 -n Carl -g nowhere").unwrap();
        assert!(bad.direct().unwrap().is_err());
    }
}
