//! Mods that are not from the catalog: a file that the user has. Nobody made it
//! for the launcher, so first it is looked at to know where its files go. It is
//! installed like the rest, with the same limits and the same way back.

use std::collections::{BTreeMap, HashSet};
use std::path::Path;

use crate::archives::{self, Archive};
use crate::constants::*;
use crate::errors::*;
use crate::files;
use crate::packages::{self, Package};

/// The ones of the catalog cannot have this in their identifier.
const PREFIX: &str = "own_";
const MAX_ID_LEN: usize = 48;
const MAX_NAME_LEN: usize = 40;

/// There is no version in those files. The previous launchers show this.
const VERSION: &str = "-";

/// Folders of the game, or of what loads the mods.
const GAME_FOLDERS: [&str; 15] = [
    "anim",
    "audio",
    "cleo",
    "data",
    "modloader",
    "models",
    "moonloader",
    "movies",
    "plugins",
    "reshade-shaders",
    "samp",
    "sampfuncs",
    "scripts",
    "skins",
    "text",
];

/// What has to be in the game for those folders to be used.
const LOADERS: [(&str, &str, &str); 4] = [
    ("cleo", "CLEO.asi", "CLEO"),
    ("modloader", "modloader.asi", "Mod Loader"),
    ("moonloader", "MoonLoader.asi", "MoonLoader"),
    ("sampfuncs", "SAMPFUNCS.asi", "SAMPFUNCS"),
];

/// Models and the like, that only Mod Loader takes from a folder.
const RESOURCES: [&str; 6] = ["col", "cut", "dff", "ifp", "ipl", "txd"];

/// What the computer of the author left there.
const JUNK: [&str; 4] = ["__macosx", ".ds_store", "desktop.ini", "thumbs.db"];

#[derive(Debug, PartialEq)]
pub enum Refused {
    /// It is damaged, it has a password, or it has names that are not allowed.
    Unreadable(String),
    /// It would replace the game or SA-MP.
    Protected(String),
}

/// A compressed file, and what it would put in the game.
#[derive(Debug)]
pub struct OwnMod {
    archive: Archive,
    /// Taken from the one of the file.
    pub name: String,
    layout: Layout,
    /// From the game folder.
    files: Vec<String>,
}

/// How the files of a mod go to the game folder.
#[derive(Debug, Clone, Default, PartialEq)]
struct Layout {
    /// The folder of the mod that has everything, ending in `/`. Left out.
    root: String,
    /// Loose files that go to the folder of a loader, by their name without the
    /// extension: a script may have its settings next to it.
    scripts: BTreeMap<String, &'static str>,
    /// Where everything goes instead, ending in `/`.
    folder: String,
}

pub fn is_own(id: &str) -> bool {
    id.starts_with(PREFIX)
}

/// The same name is the same mod, so another version of it takes its place.
pub fn id_of(name: &str) -> String {
    let mut id = PREFIX.to_string();
    for c in name.to_lowercase().chars() {
        let c = if c.is_alphanumeric() { c } else { '-' };
        if id.len() + c.len_utf8() > MAX_ID_LEN {
            break;
        }
        if c != '-' || !id.ends_with(['-', '_']) {
            id.push(c);
        }
    }
    id.trim_end_matches('-').to_string()
}

/// To be shown, and to give it to a folder. Empty when nothing is left.
pub fn clean_name(name: &str) -> String {
    let is_allowed = |c: char| !c.is_control() && !"<>:\"/\\|?*".contains(c);
    let name: String = name.chars().map(|c| if is_allowed(c) { c } else { ' ' }).collect();
    let name = name.split_whitespace().collect::<Vec<_>>().join(" ");
    let name: String = name.chars().take(MAX_NAME_LEN).collect();
    name.trim_end_matches(['.', ' ']).to_string()
}

/// The extension in lower case, or nothing.
fn extension(path: &str) -> String {
    let name = path.rsplit('/').next().unwrap_or(path);
    name.rsplit_once('.').map(|(_, extension)| extension.to_lowercase()).unwrap_or_default()
}

fn stem(name: &str) -> String {
    name.rsplit_once('.').map_or(name, |(stem, _)| stem).to_lowercase()
}

fn is_game_folder(name: &str) -> bool {
    GAME_FOLDERS.contains(&name.to_lowercase().as_str())
}

fn is_junk(path: &str) -> bool {
    path.split('/').any(|name| JUNK.contains(&name.to_lowercase().as_str()))
}

/// Where a loose file is expected by what loads it.
fn script_folder(name: &str) -> Option<&'static str> {
    match extension(name).as_str() {
        "cs" | "cs3" | "cs4" | "cs5" => Some("cleo/"),
        "fxt" => Some("cleo/cleo_text/"),
        "lua" | "luac" => Some("moonloader/"),
        "sf" => Some("SAMPFUNCS/"),
        _ => None,
    }
}

impl Layout {
    fn of(paths: &[String], name: &str) -> Self {
        let root = common_root(paths);
        let inside = || paths.iter().filter_map(|path| path.strip_prefix(root.as_str()));
        let loose = inside().filter(|path| !path.contains('/'));
        let mut scripts = BTreeMap::new();
        for (file, folder) in loose.filter_map(|file| Some((file, script_folder(file)?))) {
            // The texts of a script are next to it, and do not decide.
            if folder != "cleo/cleo_text/" {
                scripts.insert(stem(file), folder);
            }
        }
        // Only models: they are not used from the folder of the game.
        let is_ready = |path: &str| {
            let first = path.split('/').next().unwrap_or_default();
            is_game_folder(first) || matches!(extension(path).as_str(), "asi" | "dll" | "exe")
        };
        let has_resources = inside().any(|path| RESOURCES.contains(&extension(path).as_str()));
        let folder = if has_resources && scripts.is_empty() && !inside().any(is_ready) {
            format!("modloader/{name}/")
        } else {
            String::new()
        };
        Self { root, scripts, folder }
    }

    /// From the game folder. `None` for what is not part of the mod.
    fn place(&self, path: &str) -> Option<String> {
        let path = path.strip_prefix(self.root.as_str()).filter(|_| !is_junk(path))?;
        let folder = if path.contains('/') || !self.folder.is_empty() {
            self.folder.as_str()
        } else {
            let own = script_folder(path);
            own.or_else(|| self.scripts.get(&stem(path)).copied()).unwrap_or_default()
        };
        Some(format!("{folder}{path}"))
    }
}

/// The folders that only have the next one inside, like the name of the mod.
fn common_root(paths: &[String]) -> String {
    let mut root = String::new();
    loop {
        let rest = paths.iter().filter_map(|path| path.strip_prefix(root.as_str()));
        let mut firsts = rest.map(|path| path.split_once('/').map(|(folder, _)| folder));
        let Some(Some(folder)) = firsts.next() else { return root };
        if is_game_folder(folder) || firsts.any(|other| other != Some(folder)) {
            return root;
        }
        root = format!("{root}{folder}/");
    }
}

/// Nothing is installed yet. `dir` is where it can leave something meanwhile.
pub fn look(file: &Path, dir: &Path) -> std::result::Result<OwnMod, Refused> {
    let unreadable = |error: LauncherError| Refused::Unreadable(error.to_string());
    let name = file.file_stem().map(|name| clean_name(&name.to_string_lossy()));
    let name = name.filter(|name| !name.is_empty()).unwrap_or("Mod".to_string());
    let mut paths = Vec::new();
    let archive = archives::open(file, dir).map_err(unreadable)?;
    for path in packages::names(archive.zip()).map_err(unreadable)? {
        let path = path.replace('\\', "/");
        if !is_junk(&path) {
            paths.push(path);
        }
    }
    let layout = Layout::of(&paths, &name);
    let mut files = Vec::new();
    let mut seen = HashSet::new();
    for path in paths {
        let placed = layout.place(&path).unwrap_or_default();
        let first = placed.split('/').next().unwrap_or_default();
        if [GTA_SA_EXECUTABLE, SAMP_DLL].iter().any(|name| name.eq_ignore_ascii_case(first)) {
            return Err(Refused::Protected(placed));
        }
        let is_valid = packages::safe_path(&path).is_some()
            && packages::safe_path(&placed).is_some()
            && seen.insert(placed.to_lowercase());
        if !is_valid {
            return Err(Refused::Unreadable(format!("{path:?} is not allowed")));
        }
        files.push(placed);
    }
    if files.is_empty() {
        return Err(Refused::Unreadable("it is empty".to_string()));
    }
    Ok(OwnMod { archive, name, layout, files })
}

impl OwnMod {
    pub fn count(&self) -> usize {
        self.files.len()
    }

    /// What is going to appear in the game folder, with how many files are in
    /// each folder. The ones of Mod Loader are shown with the one of the mod.
    pub fn summary(&self) -> Vec<String> {
        let mut folders: BTreeMap<String, (String, usize)> = BTreeMap::new();
        let mut loose = Vec::new();
        for file in &self.files {
            let Some((folder, rest)) = file.split_once('/') else {
                loose.push(file.clone());
                continue;
            };
            let inner = rest.split_once('/').map(|(inner, _)| inner);
            let inner = inner.filter(|_| folder.eq_ignore_ascii_case("modloader"));
            let folder = inner.map_or(folder.to_string(), |inner| format!("{folder}/{inner}"));
            folders.entry(folder.to_lowercase()).or_insert((folder, 0)).1 += 1;
        }
        let folders = folders.into_values().map(|(folder, count)| format!("{folder}/ ({count})"));
        loose.sort_by_key(|file| file.to_lowercase());
        folders.chain(loose).collect()
    }

    /// Nothing of it is where a mod usually goes.
    pub fn is_unknown(&self) -> bool {
        !self.files.iter().any(|file| match file.split_once('/') {
            Some((folder, _)) => is_game_folder(folder),
            None => matches!(extension(file).as_str(), "asi" | "dll" | "exe" | "ini"),
        })
    }

    /// Files of the user that it takes the place of, until it is uninstalled.
    pub fn replaced(&self, game_dir: &Path) -> usize {
        let owned = packages::owned(game_dir);
        let is_replaced = |file: &&String| {
            !owned.contains(&file.to_lowercase()) && game_dir.join(file.as_str()).is_file()
        };
        self.files.iter().filter(is_replaced).count()
    }

    /// Other mods that it does not work without, and the game does not have.
    pub fn missing(&self, game_dir: &Path) -> Vec<&'static str> {
        let uses = |folder: &str| {
            let first = |file: &String| file.split('/').next().map(str::to_lowercase);
            self.files
                .iter()
                .any(|file| file.contains('/') && first(file).as_deref() == Some(folder))
        };
        let has = |loader: &str| {
            game_dir.join(loader).is_file()
                || self.files.iter().any(|file| file.eq_ignore_ascii_case(loader))
        };
        let missing = LOADERS.iter().filter(|(folder, file, _)| uses(folder) && !has(file));
        missing.map(|(_, _, name)| *name).collect()
    }

    pub fn install(&self, game_dir: &Path, name: &str) -> Result<()> {
        let id = id_of(name);
        let installed = packages::installed(game_dir);
        let previous = installed.iter().map(|(installed, _)| installed).find(|i| i.id == id);
        // Its settings belong to the user after installing it, but the first
        // time they are the ones of the mod, even where there were others.
        let is_kept = |file: &&String| {
            extension(file) == "ini"
                && (previous.is_some_and(|previous| previous.has(file))
                    || !game_dir.join(file.as_str()).exists())
        };
        let keep: Vec<String> = self.files.iter().filter(is_kept).cloned().collect();
        let package = Package {
            id: &id,
            name,
            version: VERSION,
            sha256: &files::sha256_of(self.archive.zip())?,
            requires: &[],
            keep: &keep,
            variant: "",
            variants: Vec::new(),
            settings: &BTreeMap::new(),
            place: Some(&|path| self.layout.place(path)),
            file: self.archive.zip(),
        };
        packages::install(game_dir, &package)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::fs::{self, File};
    use std::io::Write;
    use std::path::PathBuf;

    fn placed(paths: &[&str]) -> Vec<String> {
        let paths: Vec<_> = paths.iter().map(|path| path.to_string()).collect();
        let layout = Layout::of(&paths, "Car");
        paths.iter().filter_map(|path| layout.place(path)).collect()
    }

    #[test]
    fn knows_where_the_files_go() {
        // As they are in the game folder, also inside of other folders.
        assert_eq!(placed(&["cleo/a.cs", "b.asi"]), ["cleo/a.cs", "b.asi"]);
        assert_eq!(placed(&["Mod/v1/cleo/a.cs", "Mod/v1/b.asi"]), ["cleo/a.cs", "b.asi"]);
        assert_eq!(placed(&["CLEO/a.cs", "CLEO/b.cs"]), ["CLEO/a.cs", "CLEO/b.cs"]);
        assert_eq!(placed(&["Mod/b.asi", "readme.txt"]), ["Mod/b.asi", "readme.txt"]);
        // Loose ones, with their settings.
        assert_eq!(
            placed(&["Mod/a.cs", "Mod/A.ini", "Mod/leeme.txt", "Mod/a.fxt"]),
            ["cleo/a.cs", "cleo/A.ini", "leeme.txt", "cleo/cleo_text/a.fxt"]
        );
        assert_eq!(placed(&["a.lua", "b.sf"]), ["moonloader/a.lua", "SAMPFUNCS/b.sf"]);
        // Models, which need a folder of Mod Loader.
        assert_eq!(
            placed(&["Mod/infernus.dff", "Mod/hd/infernus.txd"]),
            ["modloader/Car/infernus.dff", "modloader/Car/hd/infernus.txd"]
        );
        assert_eq!(placed(&["models/a.txd", "b.dff"]), ["models/a.txd", "b.dff"]);
        assert_eq!(placed(&["a.asi", "a.txd"]), ["a.asi", "a.txd"]);
        assert_eq!(placed(&["a/__MACOSX/b.asi", "a/b.asi"]), ["b.asi"]);
    }

    #[test]
    fn names_are_safe() {
        assert_eq!(clean_name("  Mi: mod/ nuevo.. "), "Mi mod nuevo");
        assert_eq!(clean_name("?\n*"), "");
        assert_eq!(clean_name(&"ñ".repeat(90)).chars().count(), MAX_NAME_LEN);
        assert_eq!(id_of("Mi  Mod (v1.2)"), "own_mi-mod-v1-2");
        assert_eq!(id_of("mi mod v1 2"), id_of("Mi Mod, v1.2!"));
        assert!(id_of(&"日本".repeat(40)).len() <= MAX_ID_LEN);
        assert!(is_own(&id_of("a")) && !is_own("cleo"));
    }

    struct Folder(PathBuf);

    impl Folder {
        fn new(name: &str) -> Self {
            let dir = std::env::temp_dir().join(format!("omp-own-{name}-{}", std::process::id()));
            let _ = fs::remove_dir_all(&dir);
            fs::create_dir_all(dir.join("game")).unwrap();
            fs::write(dir.join("game").join(GTA_SA_EXECUTABLE), "gta").unwrap();
            Self(dir)
        }

        fn game(&self) -> PathBuf {
            self.0.join("game")
        }

        fn read(&self, path: &str) -> String {
            fs::read_to_string(self.game().join(path)).unwrap_or_default()
        }

        fn look(&self, file: &Path) -> std::result::Result<OwnMod, Refused> {
            look(file, &self.0.join("files"))
        }

        fn zip(&self, name: &str, files: &[(&str, &str)]) -> PathBuf {
            let file = self.0.join(name);
            let mut zip = zip::ZipWriter::new(File::create(&file).unwrap());
            for (name, content) in files {
                zip.start_file(*name, zip::write::SimpleFileOptions::default()).unwrap();
                zip.write_all(content.as_bytes()).unwrap();
            }
            zip.finish().unwrap();
            file
        }
    }

    impl Drop for Folder {
        fn drop(&mut self) {
            let _ = fs::remove_dir_all(&self.0);
        }
    }

    #[test]
    fn refuses_what_is_not_a_mod() {
        let folder = Folder::new("refuse");
        let refused =
            |files: &[(&str, &str)]| folder.look(&folder.zip("a.zip", files)).unwrap_err();
        let is_protected = |refused| matches!(refused, Refused::Protected(_));
        assert!(is_protected(refused(&[("GTA_SA.exe", "")])));
        assert!(is_protected(refused(&[("Mod/samp.dll", ""), ("Mod/a.asi", "")])));
        for path in ["../a.asi", "a/../../b.asi", "C:/a.asi", "/a.asi", "omp-launcher-mods.json"] {
            assert!(!is_protected(refused(&[(path, ""), ("b.asi", "")])), "{path}");
        }
        // Both would go to the same place.
        assert!(!is_protected(refused(&[("a.cs", ""), ("cleo/A.cs", "")])));
        assert!(!is_protected(refused(&[("__MACOSX/a", "")])));
        fs::write(folder.0.join("b.zip"), "not a zip").unwrap();
        assert!(folder.look(&folder.0.join("b.zip")).is_err());
        assert!(folder.look(&folder.0.join("none.zip")).is_err());
    }

    #[test]
    fn installs_and_gives_everything_back() {
        let folder = Folder::new("install");
        let game = folder.game();
        fs::write(game.join("d3d9.dll"), "original").unwrap();
        fs::write(game.join("other.ini"), "mine").unwrap();
        let files = [
            ("My Mod/d3d9.dll", "mod"),
            ("My Mod/other.ini", "of the mod"),
            ("My Mod/mod.ini", "a=1"),
            ("My Mod/cleo/a.cs", "script"),
        ];
        let found = folder.look(&folder.zip("My Mod.zip", &files)).unwrap();
        assert_eq!((found.name.as_str(), found.count()), ("My Mod", 4));
        assert_eq!(found.summary(), ["cleo/ (1)", "d3d9.dll", "mod.ini", "other.ini"]);
        assert_eq!((found.replaced(&game), found.missing(&game)), (2, vec!["CLEO"]));
        assert!(!found.is_unknown());

        found.install(&game, "My Mod").unwrap();
        let id = id_of("My Mod");
        assert_eq!(folder.read("d3d9.dll") + &folder.read("other.ini"), "modof the mod");
        assert_eq!(folder.read("cleo/a.cs"), "script");
        assert_eq!(found.replaced(&game), 0);
        packages::disable(&game, &id).unwrap();
        assert_eq!(folder.read("d3d9.dll") + &folder.read("other.ini"), "originalmine");
        packages::enable(&game, &id).unwrap();

        // Another version: what the user changed in its settings stays.
        fs::write(game.join("mod.ini"), "a=2").unwrap();
        let files = [("d3d9.dll", "newer"), ("mod.ini", "a=3")];
        folder
            .look(&folder.zip("other name.zip", &files))
            .unwrap()
            .install(&game, "my mod")
            .unwrap();
        assert_eq!(folder.read("d3d9.dll") + &folder.read("mod.ini"), "newera=2");
        assert!(!game.join("cleo").exists());
        assert_eq!(packages::installed(&game).len(), 1);

        packages::uninstall(&game, &id).unwrap();
        assert_eq!(folder.read("d3d9.dll") + &folder.read("other.ini"), "originalmine");
        assert!(!game.join("omp-launcher-backup").exists());
    }

    #[test]
    fn tells_what_cannot_be_recognized() {
        let folder = Folder::new("unknown");
        let found =
            folder.look(&folder.zip("a.zip", &[("CLEO 4/a.cs", ""), ("x/b.txt", "")])).unwrap();
        assert!(found.is_unknown());
        let found = folder.look(&folder.zip("Car.zip", &[("a.dff", ""), ("a.txd", "")])).unwrap();
        assert_eq!(found.summary(), ["modloader/Car/ (2)"]);
        assert_eq!(found.missing(&folder.game()), ["Mod Loader"]);
        assert!(!found.is_unknown());
    }
}
