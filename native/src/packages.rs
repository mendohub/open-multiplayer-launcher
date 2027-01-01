//! Puts the files of a mod in a game folder and takes them out, leaving there
//! what the user had before. What was installed is written in the folder
//! itself, so it goes with the game wherever it is moved.

use std::collections::{BTreeMap, HashSet};
use std::fs::{self, File};
use std::io::{Read, Write};
use std::path::{Path, PathBuf};

use log::{info, warn};
use serde::{Deserialize, Serialize};
use sha2::{Digest, Sha256};

use crate::constants::*;
use crate::errors::*;
use crate::{game, samp};

const MANIFEST: &str = "omp-launcher-mods.json";
/// The files that a mod took the place of.
const BACKUP_DIR: &str = "omp-launcher-backup";
/// The files of the mods that are disabled, in a folder for each one.
const DISABLED_DIR: &str = "omp-launcher-disabled";
/// Only exists while something is being installed.
const WORK_DIR: &str = "omp-launcher-mods.tmp";

/// Not from a package: without them there is no game, or no way back.
const PROTECTED: [&str; 6] =
    [GTA_SA_EXECUTABLE, SAMP_DLL, MANIFEST, BACKUP_DIR, DISABLED_DIR, WORK_DIR];

pub const MAX_FILES: usize = 20_000;
pub const MAX_SIZE: u64 = 4 * 1024 * 1024 * 1024;

#[derive(Serialize, Deserialize, Default, Clone, Debug, PartialEq)]
#[serde(default, rename_all = "camelCase")]
pub struct Installed {
    pub id: String,
    pub name: String,
    pub version: String,
    /// Of its package.
    pub sha256: String,
    pub requires: Vec<String>,
    /// The folder of the package that was used, if it has one for each SA-MP.
    pub variant: String,
    /// Its files are not in the game, but aside.
    pub disabled: bool,
    files: Vec<InstalledFile>,
}

#[derive(Serialize, Deserialize, Default, Clone, Debug, PartialEq)]
#[serde(default, rename_all = "camelCase")]
struct InstalledFile {
    /// From the game folder, with `/`.
    path: String,
    size: u64,
    sha256: String,
    /// Settings, that belong to the user from the moment they are there.
    keep: bool,
}

#[derive(Serialize, Deserialize, Default, Clone, Debug, PartialEq)]
#[serde(default, rename_all = "camelCase")]
struct Manifest {
    mods: Vec<Installed>,
}

/// What to install, from a file that was already checked.
pub struct Package<'a> {
    pub id: &'a str,
    pub name: &'a str,
    pub version: &'a str,
    pub sha256: &'a str,
    pub requires: &'a [String],
    /// Files, or folders ending in `/`.
    pub keep: &'a [String],
    /// Folder whose content goes to the game folder. Empty if there are none.
    pub variant: &'a str,
    /// All of those folders: the rest of them are left out.
    pub variants: Vec<&'a str>,
    /// Text of the files to start with, instead of the ones of the package.
    pub settings: &'a BTreeMap<String, String>,
    /// Where each file goes, when it is not where the package has it. `None`
    /// leaves it out.
    pub place: Option<&'a dyn Fn(&str) -> Option<String>>,
    pub file: &'a Path,
}

/// A path inside of the game folder, written with `/`. Neither the packages
/// nor the list of what is installed can reach anything else.
pub fn safe_path(path: &str) -> Option<String> {
    let path = path.replace('\\', "/");
    let is_safe = path.len() <= 200 && path.split('/').all(is_safe_name);
    let first = path.split('/').next()?;
    let is_protected = PROTECTED.iter().any(|name| name.eq_ignore_ascii_case(first));
    (is_safe && !is_protected).then_some(path)
}

/// For a single file or folder, whatever the text comes from.
pub fn is_safe_name(name: &str) -> bool {
    // Windows gives these names to devices, whatever their extension is.
    let base = name.split('.').next().unwrap_or_default().trim_end().to_ascii_lowercase();
    let is_device = matches!(base.as_str(), "con" | "prn" | "aux" | "nul" | "conin$" | "conout$")
        || (base.len() > 3
            && (base.starts_with("com") || base.starts_with("lpt"))
            && base.chars().count() == 4
            && base.chars().last().is_some_and(|c| c.is_numeric() || "¹²³".contains(c)));
    // It also leaves out `.` and `..`.
    !name.is_empty()
        && !name.ends_with(['.', ' '])
        && !name.contains(|c: char| c.is_control() || "<>:\"|?*".contains(c))
        && !is_device
}

/// Windows does not tell apart the case of the names.
fn is_same(a: &str, b: &str) -> bool {
    a.to_lowercase() == b.to_lowercase()
}

impl Manifest {
    fn load(game_dir: &Path) -> Result<Self> {
        let file = game_dir.join(MANIFEST);
        let content = match fs::read(&file) {
            Ok(content) => content,
            Err(error) if error.kind() == std::io::ErrorKind::NotFound => {
                return Ok(Self::default())
            }
            Err(error) => return Err(error.into()),
        };
        let mut manifest: Self = serde_json::from_slice(&content).map_err(|error| {
            LauncherError::InvalidInput(format!("{} is damaged: {error}", file.display()))
        })?;
        for installed in &mut manifest.mods {
            installed.files.retain(|file| safe_path(&file.path).as_ref() == Some(&file.path));
        }
        Ok(manifest)
    }

    /// One that cannot be understood is kept with another name.
    fn load_or_new(game_dir: &Path) -> Result<Self> {
        match Self::load(game_dir) {
            Err(LauncherError::InvalidInput(error)) => {
                warn!("{error}");
                let file = game_dir.join(MANIFEST);
                fs::rename(&file, samp::copy_name(&file))?;
                Ok(Self::default())
            }
            result => result,
        }
    }

    fn save(&self, game_dir: &Path) -> Result<()> {
        let file = game_dir.join(MANIFEST);
        if self.mods.is_empty() {
            return match fs::remove_file(file) {
                Err(error) if error.kind() != std::io::ErrorKind::NotFound => Err(error.into()),
                _ => Ok(()),
            };
        }
        let partial = samp::with_suffix(&file, ".new");
        let content = serde_json::to_vec_pretty(self).map_err(std::io::Error::from)?;
        fs::write(&partial, content)?;
        fs::rename(&partial, &file)?;
        Ok(())
    }

    /// The files that are in the game.
    fn enabled(&self) -> impl Iterator<Item = &InstalledFile> {
        self.mods.iter().filter(|installed| !installed.disabled).flat_map(|i| &i.files)
    }

    fn is_disabled(&self, id: &str) -> bool {
        self.mods.iter().any(|installed| installed.id == id && installed.disabled)
    }

    fn take(&mut self, id: &str) -> Option<Installed> {
        let index = self.mods.iter().position(|installed| installed.id == id)?;
        Some(self.mods.remove(index))
    }

    /// A mod that is leaving had put its own version of a file that others also
    /// have. It stays, so for them it is not one that is missing.
    fn inherit(&mut self, game_dir: &Path, file: &InstalledFile) {
        let is_there = fs::metadata(game_dir.join(&file.path)).is_ok_and(|f| f.len() == file.size);
        let enabled = self.mods.iter_mut().filter(|installed| !installed.disabled);
        let files = enabled.flat_map(|installed| &mut installed.files);
        let mut same: Vec<_> = files.filter(|other| is_same(&other.path, &file.path)).collect();
        if is_there && same.iter().all(|other| other.size != file.size) {
            for other in &mut same {
                (other.size, other.sha256) = (file.size, file.sha256.clone());
            }
        }
    }

    fn owns(&self, path: &str) -> bool {
        self.enabled().any(|file| is_same(&file.path, path))
    }
}

impl Installed {
    pub fn has(&self, path: &str) -> bool {
        self.files.iter().any(|file| is_same(&file.path, path))
    }
}

/// The mods of a game folder, and whether each one still has all its files.
pub fn installed(game_dir: &Path) -> Vec<(Installed, bool)> {
    let manifest = Manifest::load(game_dir).unwrap_or_else(|error| {
        warn!("Could not read the installed mods: {error}");
        Manifest::default()
    });
    let is_complete = |installed: &Installed| {
        installed.files.iter().all(|file| {
            let Ok(found) = fs::metadata(game_dir.join(&file.path)) else { return false };
            // Another mod may have put its own version of a file.
            let mut owners = manifest.enabled();
            found.is_file()
                && (file.keep
                    || owners.any(|o| is_same(&o.path, &file.path) && o.size == found.len()))
        })
    };
    // What a disabled one has is looked at when it is enabled.
    let complete: Vec<_> = manifest.mods.iter().map(|i| i.disabled || is_complete(i)).collect();
    manifest.mods.into_iter().zip(complete).collect()
}

/// The files of the mods that are in the game, in lower case.
pub fn owned(game_dir: &Path) -> HashSet<String> {
    let manifest = Manifest::load(game_dir).unwrap_or_default();
    manifest.enabled().map(|file| file.path.to_lowercase()).collect()
}

/// Moves files, and can put them all back if one of them fails.
#[derive(Default)]
struct Moves(Vec<(PathBuf, PathBuf)>);

impl Moves {
    fn rename(&mut self, from: PathBuf, to: PathBuf) -> Result<()> {
        if let Some(parent) = to.parent() {
            fs::create_dir_all(parent)?;
        }
        // The folder can be written, so it is this file what is being used.
        fs::rename(&from, &to)
            .map_err(|error| LauncherError::InUse(format!("{}: {error}", from.display())))?;
        self.0.push((from, to));
        Ok(())
    }

    fn undo(self) {
        for (from, to) in self.0.into_iter().rev() {
            if let Err(error) = fs::rename(&to, &from) {
                warn!("Could not put back {}: {error}", from.display());
            }
        }
    }
}

/// Everything happens in the game folder, where moving a file is immediate.
struct Work<'a> {
    game_dir: &'a Path,
    dir: PathBuf,
    moves: Moves,
}

impl<'a> Work<'a> {
    fn start(game_dir: &'a Path) -> Result<Self> {
        if !game::has_game(game_dir) {
            return Err(LauncherError::NotFound(GTA_SA_EXECUTABLE.to_string()));
        }
        let dir = game_dir.join(WORK_DIR);
        // From a launcher that was closed before it finished.
        if dir.exists() {
            fs::remove_dir_all(&dir)?;
        }
        fs::create_dir(&dir)?;
        Ok(Self { game_dir, dir, moves: Moves::default() })
    }

    fn new_dir(&self) -> PathBuf {
        self.dir.join("new")
    }

    fn target(&self, path: &str) -> PathBuf {
        self.game_dir.join(path)
    }

    fn backup(&self, path: &str) -> PathBuf {
        self.game_dir.join(BACKUP_DIR).join(path)
    }

    fn discard(&mut self, path: &str) -> Result<()> {
        let previous = self.dir.join("previous").join(path);
        self.moves.rename(self.target(path), previous)
    }

    /// `others` are the rest of the mods, without the one of the file.
    fn put(&mut self, file: &InstalledFile, was_ours: bool, others: &Manifest) -> Result<()> {
        let target = self.target(&file.path);
        if target.is_dir() {
            return Err(LauncherError::InvalidInput(format!("{} is a folder", target.display())));
        }
        if target.exists() {
            if file.keep {
                return Ok(());
            }
            let is_known = was_ours || others.owns(&file.path);
            // The same file is not something else to go back to.
            if is_known || crate::files::sha256_of(&target).is_ok_and(|s| s == file.sha256) {
                self.discard(&file.path)?;
            } else {
                self.keep_backup(&file.path)?;
            }
        }
        self.moves.rename(self.new_dir().join(&file.path), target)
    }

    fn keep_backup(&mut self, path: &str) -> Result<()> {
        let backup = self.backup(path);
        if backup.exists() {
            self.moves.rename(backup.clone(), samp::copy_name(&backup))?;
        }
        self.moves.rename(self.target(path), backup)
    }

    fn restore_backup(&mut self, path: &str) -> Result<()> {
        let (backup, target) = (self.backup(path), self.target(path));
        if backup.is_file() && !target.exists() {
            self.moves.rename(backup, target)?;
        }
        Ok(())
    }

    /// Takes a file out of the game, as it is now, to bring it back later.
    fn put_aside(
        &mut self,
        file: &mut InstalledFile,
        aside: &Path,
        others: &Manifest,
    ) -> Result<()> {
        let target = self.target(&file.path);
        if !target.is_file() {
            return Ok(());
        }
        let stored = aside.join(&file.path);
        if !others.owns(&file.path) {
            self.moves.rename(target, stored)?;
            return self.restore_backup(&file.path);
        }
        // The others still need it, and it may be the one of any of them.
        let copy = self.new_dir().join(&file.path);
        if let Some(parent) = copy.parent() {
            fs::create_dir_all(parent)?;
        }
        let size = fs::copy(&target, &copy)?;
        let mut same = others.enabled().filter(|other| is_same(&other.path, &file.path));
        if let Some(other) = same.find(|other| size != file.size && other.size == size) {
            (file.size, file.sha256) = (other.size, other.sha256.clone());
        }
        self.moves.rename(copy, stored)
    }

    fn bring_back(&mut self, file: &InstalledFile, aside: &Path, others: &Manifest) -> Result<()> {
        let (stored, target) = (aside.join(&file.path), self.target(&file.path));
        // Without the stored one, it is seen as damaged and can be repaired.
        if !stored.is_file() || others.owns(&file.path) {
            return Ok(());
        }
        if target.is_dir() {
            return Err(LauncherError::InvalidInput(format!("{} is a folder", target.display())));
        }
        if target.exists() {
            self.keep_backup(&file.path)?;
        }
        self.moves.rename(stored, target)
    }

    /// Takes out what no other mod has, and brings back what was there before.
    fn remove(&mut self, file: &InstalledFile, others: &Manifest) -> Result<()> {
        if others.owns(&file.path) {
            return Ok(());
        }
        let target = self.target(&file.path);
        if target.is_file() {
            let is_changed =
                || crate::files::sha256_of(&target).map_or(true, |sha256| sha256 != file.sha256);
            if file.keep && is_changed() {
                return Ok(());
            }
            self.discard(&file.path)?;
        }
        self.restore_backup(&file.path)
    }

    /// Either everything is done, or the folder is left as it was.
    fn finish(self, result: Result<()>, removed: &[InstalledFile]) -> Result<()> {
        let Work { game_dir, dir, moves } = self;
        let touched: Vec<_> = moves.0.iter().map(|(_, to)| to.clone()).collect();
        if result.is_err() {
            moves.undo();
        }
        if let Err(error) = fs::remove_dir_all(&dir) {
            warn!("Could not delete {}: {error}", dir.display());
        }
        let backups = game_dir.join(BACKUP_DIR);
        let removed = removed.iter().map(|file| game_dir.join(&file.path));
        let kept =
            removed.clone().map(|file| backups.join(file.strip_prefix(game_dir).unwrap_or(&file)));
        for file in touched.into_iter().chain(kept).chain(removed) {
            remove_empty_parents(&file, game_dir);
        }
        result
    }
}

/// Only succeeds in empty folders, so it never deletes anything else.
fn remove_empty_parents(file: &Path, game_dir: &Path) {
    let parents = file.ancestors().skip(1);
    for dir in parents.take_while(|dir| *dir != game_dir && dir.starts_with(game_dir)) {
        if dir.exists() && fs::remove_dir(dir).is_err() {
            break;
        }
    }
}

/// Where the files of a disabled mod are.
fn aside_dir(game_dir: &Path, id: &str) -> Result<PathBuf> {
    if !is_safe_name(id) || id.contains(['/', '\\']) {
        return Err(LauncherError::InvalidInput(format!("{id:?} is not a name")));
    }
    Ok(game_dir.join(DISABLED_DIR).join(id))
}

pub fn is_disabled(game_dir: &Path, id: &str) -> bool {
    Manifest::load(game_dir).is_ok_and(|manifest| manifest.is_disabled(id))
}

/// Leaves the game as if the mod was not there, and keeps its files aside.
pub fn disable(game_dir: &Path, id: &str) -> Result<()> {
    let aside = aside_dir(game_dir, id)?;
    let previous = Manifest::load(game_dir)?;
    let index = previous.mods.iter().position(|installed| installed.id == id);
    let Some(index) = index.filter(|_| !previous.is_disabled(id)) else { return Ok(()) };
    let mut work = Work::start(game_dir)?;
    let mut files = previous.mods[index].files.clone();
    let result = (|| {
        if aside.exists() {
            work.moves.rename(aside.clone(), samp::copy_name(&aside))?;
        }
        // First, so nothing is lost track of if the computer is turned off:
        // the files that are still in the game are the ones that it needs.
        let mut current = previous.clone();
        current.mods[index].disabled = true;
        current.save(game_dir)?;
        files.iter_mut().try_for_each(|file| work.put_aside(file, &aside, &current))?;
        files.iter().for_each(|file| current.inherit(game_dir, file));
        current.mods[index].files = files.clone();
        current.save(game_dir)
    })();
    if result.is_err() {
        if let Err(error) = previous.save(game_dir) {
            warn!("Could not restore the list of mods: {error}");
        }
    }
    work.finish(result, &files)?;
    info!("Disabled {id} in {}", game_dir.display());
    Ok(())
}

/// Puts back the files of a disabled mod, as they were.
pub fn enable(game_dir: &Path, id: &str) -> Result<()> {
    let aside = aside_dir(game_dir, id)?;
    let mut manifest = Manifest::load(game_dir)?;
    let index = manifest.mods.iter().position(|installed| installed.id == id);
    let Some(index) = index.filter(|_| manifest.is_disabled(id)) else { return Ok(()) };
    let mut work = Work::start(game_dir)?;
    let files = manifest.mods[index].files.clone();
    let result = (|| {
        files.iter().try_for_each(|file| work.bring_back(file, &aside, &manifest))?;
        // Only what other mods already have in the game.
        if aside.exists() {
            let left = work.dir.join("aside");
            work.moves.rename(aside.clone(), left)?;
        }
        manifest.mods[index].disabled = false;
        manifest.save(game_dir)
    })();
    work.finish(result, &files)?;
    // Only if there are no more.
    let _ = fs::remove_dir(game_dir.join(DISABLED_DIR));
    info!("Enabled {id} in {}", game_dir.display());
    Ok(())
}

/// Installs, repairs or updates a mod: whatever it had before is replaced.
pub fn install(game_dir: &Path, package: &Package) -> Result<()> {
    // A list that is damaged is replaced later.
    if is_disabled(game_dir, package.id) {
        enable(game_dir, package.id)?;
    }
    let mut work = Work::start(game_dir)?;
    let mut removed = Vec::new();
    let result = put_package(&mut work, package, &mut removed);
    work.finish(result, &removed)?;
    info!("Installed {} {} in {}", package.id, package.version, game_dir.display());
    Ok(())
}

fn put_package(work: &mut Work, package: &Package, removed: &mut Vec<InstalledFile>) -> Result<()> {
    let mut files = extract(package, &work.new_dir())?;
    let previous = Manifest::load_or_new(work.game_dir)?;
    // The settings that are already there stay, so what tells if the user
    // changed them is how they were when they were put.
    for file in files.iter_mut().filter(|file| file.keep && work.target(&file.path).exists()) {
        let mut known = previous.mods.iter().flat_map(|installed| &installed.files);
        if let Some(known) = known.find(|known| is_same(&known.path, &file.path)) {
            (file.size, file.sha256) = (known.size, known.sha256.clone());
        }
    }
    let mut others = previous.clone();
    let old = others.take(package.id).unwrap_or_default();
    let new = Installed {
        id: package.id.to_string(),
        name: package.name.to_string(),
        version: package.version.to_string(),
        sha256: package.sha256.to_string(),
        requires: package.requires.to_vec(),
        variant: package.variant.to_string(),
        disabled: false,
        files,
    };
    *removed = old.files.iter().filter(|file| !new.has(&file.path)).cloned().collect();

    // First, so nothing is lost track of if the computer is turned off. The
    // files that are not needed anymore are the ones that could be left.
    let mut current = others.clone();
    current.mods.push(new.clone());
    current.save(work.game_dir)?;
    let result = (|| {
        for file in &new.files {
            work.put(file, old.has(&file.path), &others)?;
        }
        removed.iter().try_for_each(|file| work.remove(file, &current))
    })();
    if result.is_err() {
        previous.save(work.game_dir)?;
    }
    result
}

pub fn uninstall(game_dir: &Path, id: &str) -> Result<()> {
    // Its settings, which are the ones of the user, stay in the game.
    enable(game_dir, id)?;
    let mut work = Work::start(game_dir)?;
    let mut removed = Vec::new();
    let result = (|| {
        let mut others = Manifest::load(game_dir)?;
        let Some(old) = others.take(id) else { return Ok(()) };
        removed = old.files;
        removed.iter().try_for_each(|file| work.remove(file, &others))?;
        removed.iter().for_each(|file| others.inherit(game_dir, file));
        others.save(game_dir)
    })();
    work.finish(result, &removed)?;
    info!("Uninstalled {id} from {}", game_dir.display());
    Ok(())
}

/// The path in the game folder. `None` when the file is for another SA-MP.
fn without_variant<'a>(path: &'a str, package: &Package) -> Option<&'a str> {
    let inside = |folder: &str| {
        let (start, rest) = path.split_at_checked(folder.len())?;
        rest.strip_prefix('/').filter(|_| !folder.is_empty() && is_same(start, folder))
    };
    match inside(package.variant) {
        Some(rest) => Some(rest),
        None if package.variants.iter().any(|folder| inside(folder).is_some()) => None,
        None => Some(path),
    }
}

/// The files of a package, with the names that it gives them.
pub fn names(file: &Path) -> Result<Vec<String>> {
    let invalid = |error: zip::result::ZipError| LauncherError::InvalidInput(error.to_string());
    let mut archive = zip::ZipArchive::new(File::open(file)?).map_err(invalid)?;
    if archive.len() > MAX_FILES {
        return Err(LauncherError::InvalidInput("too many files".to_string()));
    }
    let mut names = Vec::new();
    for index in 0..archive.len() {
        let entry = archive.by_index_raw(index).map_err(invalid)?;
        if entry.encrypted() {
            return Err(LauncherError::InvalidInput("it has a password".to_string()));
        }
        if !entry.is_dir() && !entry.name().ends_with('\\') {
            names.push(entry.name().to_string());
        }
    }
    Ok(names)
}

fn extract(package: &Package, dir: &Path) -> Result<Vec<InstalledFile>> {
    let invalid = |error: String| LauncherError::InvalidInput(format!("{}: {error}", package.id));
    let mut archive = zip::ZipArchive::new(File::open(package.file)?)
        .map_err(|error| invalid(error.to_string()))?;
    if archive.len() > MAX_FILES {
        return Err(invalid("too many files".to_string()));
    }
    let mut files: Vec<InstalledFile> = Vec::new();
    let mut names = HashSet::new();
    let mut size = 0;
    for index in 0..archive.len() {
        let mut entry = archive.by_index(index).map_err(|error| invalid(error.to_string()))?;
        if entry.is_dir() || entry.name().ends_with('\\') {
            continue;
        }
        let path = safe_path(entry.name()).filter(|_| !entry.is_symlink());
        let path = match path {
            // What is left of the path has to be safe too.
            Some(path) => match without_variant(&path, package) {
                Some(path) => {
                    match package.place.map_or(Some(path.to_string()), |place| place(path)) {
                        Some(path) => safe_path(&path),
                        None => continue,
                    }
                }
                None => continue,
            },
            None => None,
        };
        let Some(path) = path.filter(|path| names.insert(path.to_lowercase())) else {
            return Err(invalid(format!("{:?} is not allowed", entry.name())));
        };
        let target = dir.join(&path);
        if let Some(parent) = target.parent() {
            fs::create_dir_all(parent)?;
        }
        let (written, sha256) = copy(&mut entry, &target, MAX_SIZE - size)?;
        size += written;
        let is_kept = |kept: &String| match kept.strip_suffix('/') {
            Some(_) => path.to_lowercase().starts_with(&kept.to_lowercase()),
            None => is_same(kept, &path),
        };
        let keep = package.keep.iter().any(is_kept);
        files.push(InstalledFile { path, size: written, sha256, keep });
    }
    if files.is_empty() {
        return Err(invalid("it is empty".to_string()));
    }
    for (path, content) in package.settings {
        let path = safe_path(path).ok_or(invalid(format!("{path:?} is not allowed")))?;
        files.retain(|file| !is_same(&file.path, &path));
        let target = dir.join(&path);
        if let Some(parent) = target.parent() {
            fs::create_dir_all(parent)?;
        }
        let (size, sha256) = copy(&mut content.as_bytes(), &target, MAX_SIZE)?;
        files.push(InstalledFile { path, size, sha256, keep: true });
    }
    Ok(files)
}

/// Returns the size and the SHA-256 of what was written.
fn copy(source: &mut impl Read, target: &Path, max_size: u64) -> Result<(u64, String)> {
    let mut file = File::create(target)?;
    let mut context = Sha256::new();
    let mut buffer = vec![0u8; 64 * 1024];
    let mut size = 0;
    loop {
        let read = source.read(&mut buffer)?;
        if read == 0 {
            break;
        }
        size += read as u64;
        if size > max_size {
            return Err(LauncherError::InvalidInput("The mod is too big".to_string()));
        }
        context.update(&buffer[..read]);
        file.write_all(&buffer[..read])?;
    }
    Ok((size, format!("{:x}", context.finalize())))
}

#[cfg(test)]
mod tests {
    use super::*;

    struct Game(PathBuf);

    impl Game {
        fn new(name: &str) -> Self {
            let dir = std::env::temp_dir().join(format!("omp-mods-{name}-{}", std::process::id()));
            let _ = fs::remove_dir_all(&dir);
            fs::create_dir_all(dir.join("game")).unwrap();
            let game = Self(dir);
            game.write(GTA_SA_EXECUTABLE, "gta");
            game
        }

        fn dir(&self) -> PathBuf {
            self.0.join("game")
        }

        fn write(&self, path: &str, content: &str) {
            let file = self.dir().join(path);
            fs::create_dir_all(file.parent().unwrap()).unwrap();
            fs::write(file, content).unwrap();
        }

        /// Every file, with its content.
        fn files(&self) -> Vec<(String, String)> {
            let (mut found, mut pending) = (Vec::new(), vec![self.dir()]);
            while let Some(dir) = pending.pop() {
                for entry in fs::read_dir(dir).unwrap() {
                    let path = entry.unwrap().path();
                    if path.is_dir() {
                        pending.push(path);
                        continue;
                    }
                    let name = path.strip_prefix(self.dir()).unwrap().to_string_lossy();
                    if name != MANIFEST {
                        let content = fs::read_to_string(&path).unwrap();
                        found.push((name.replace('\\', "/"), content));
                    }
                }
            }
            found.sort();
            found
        }

        fn has(&self, expected: &[(&str, &str)]) {
            let mut expected: Vec<_> = expected
                .iter()
                .chain(&[(GTA_SA_EXECUTABLE, "gta")])
                .map(|(name, content)| (name.to_string(), content.to_string()))
                .collect();
            expected.sort();
            assert_eq!(self.files(), expected);
        }

        fn install(&self, id: &str, version: &str, files: &[(&str, &str)]) -> Result<()> {
            self.install_variant(id, version, files, "")
        }

        fn install_variant(
            &self,
            id: &str,
            version: &str,
            files: &[(&str, &str)],
            variant: &str,
        ) -> Result<()> {
            let file = self.0.join("package.zip");
            let mut zip = zip::ZipWriter::new(File::create(&file).unwrap());
            for (name, content) in files {
                let options = zip::write::SimpleFileOptions::default();
                zip.start_file(*name, options).unwrap();
                zip.write_all(content.as_bytes()).unwrap();
            }
            zip.finish().unwrap();
            let keep = ["cleo/cleo.ini".to_string(), "cleo/config/".to_string()];
            let mut settings = BTreeMap::new();
            if id == "core" {
                settings.insert("core.ini".to_string(), "Reports=0".to_string());
            }
            let package = Package {
                id,
                name: id,
                version,
                sha256: version,
                requires: &[],
                keep: &keep,
                variant,
                variants: if variant.is_empty() { Vec::new() } else { vec!["SA-MP R1", "R5"] },
                settings: &settings,
                place: None,
                file: &file,
            };
            install(&self.dir(), &package)
        }

        fn complete(&self) -> Vec<bool> {
            installed(&self.dir()).into_iter().map(|(_, complete)| complete).collect()
        }
    }

    impl Drop for Game {
        fn drop(&mut self) {
            let _ = fs::remove_dir_all(&self.0);
        }
    }

    #[test]
    fn disables_a_mod_without_losing_anything() {
        let game = Game::new("disable");
        game.write("vorbisFile.dll", "original");
        let files = [("CLEO.asi", "cleo"), ("vorbisFile.dll", "loader"), ("cleo/cleo.ini", "a=1")];
        game.install("cleo", "1", &files).unwrap();
        game.install("other", "1", &[("bass.dll", "bass"), ("vorbisFile.dll", "newer one")])
            .unwrap();
        game.write("cleo/cleo.ini", "a=mine");
        game.write("cleo/log.txt", "log");

        disable(&game.dir(), "cleo").unwrap();
        let aside = |name: &str| format!("{DISABLED_DIR}/cleo/{name}");
        let (asi, dll, ini) = (aside("CLEO.asi"), aside("vorbisFile.dll"), aside("cleo/cleo.ini"));
        let backup = (&*format!("{BACKUP_DIR}/vorbisFile.dll"), "original");
        game.has(&[
            (&asi, "cleo"),
            (&dll, "newer one"),
            (&ini, "a=mine"),
            ("cleo/log.txt", "log"),
            ("bass.dll", "bass"),
            ("vorbisFile.dll", "newer one"),
            backup,
        ]);
        assert!(is_disabled(&game.dir(), "cleo") && !is_disabled(&game.dir(), "other"));
        assert_eq!(game.complete(), [true, true]);
        // Twice is the same.
        disable(&game.dir(), "cleo").unwrap();

        // Nobody in the game has the shared file now.
        uninstall(&game.dir(), "other").unwrap();
        game.has(&[
            (&asi, "cleo"),
            (&dll, "newer one"),
            (&ini, "a=mine"),
            ("cleo/log.txt", "log"),
            ("vorbisFile.dll", "original"),
        ]);
        enable(&game.dir(), "cleo").unwrap();
        game.has(&[
            ("CLEO.asi", "cleo"),
            ("vorbisFile.dll", "newer one"),
            ("cleo/cleo.ini", "a=mine"),
            ("cleo/log.txt", "log"),
            backup,
        ]);
        assert_eq!(game.complete(), [true]);
        assert!(!game.dir().join(DISABLED_DIR).exists());

        // A disabled one can be updated and uninstalled too.
        disable(&game.dir(), "cleo").unwrap();
        game.install("cleo", "2", &[("CLEO.asi", "cleo 2"), ("cleo/cleo.ini", "a=2")]).unwrap();
        game.has(&[
            ("CLEO.asi", "cleo 2"),
            ("vorbisFile.dll", "original"),
            ("cleo/cleo.ini", "a=mine"),
            ("cleo/log.txt", "log"),
        ]);
        disable(&game.dir(), "cleo").unwrap();
        uninstall(&game.dir(), "cleo").unwrap();
        game.has(&[
            ("vorbisFile.dll", "original"),
            ("cleo/cleo.ini", "a=mine"),
            ("cleo/log.txt", "log"),
        ]);
    }

    #[test]
    fn a_mod_that_is_being_used_is_not_disabled() {
        use std::os::windows::fs::OpenOptionsExt;
        let game = Game::new("in-use");
        game.install("a", "1", &[("a.asi", "a"), ("b.asi", "b")]).unwrap();
        // Like the game has it.
        let file = fs::OpenOptions::new().read(true).share_mode(1).open(game.dir().join("b.asi"));
        assert!(matches!(disable(&game.dir(), "a"), Err(LauncherError::InUse(_))));
        assert!(!is_disabled(&game.dir(), "a"));
        game.has(&[("a.asi", "a"), ("b.asi", "b")]);
        assert_eq!(game.complete(), [true]);
        drop(file);
        disable(&game.dir(), "a").unwrap();

        // Something else was put in its place in the meantime.
        game.write("a.asi", "mine");
        enable(&game.dir(), "a").unwrap();
        let backup = format!("{BACKUP_DIR}/a.asi");
        game.has(&[("a.asi", "a"), ("b.asi", "b"), (&backup, "mine")]);
        assert!(aside_dir(&game.dir(), "../a").is_err() && aside_dir(&game.dir(), "a/b").is_err());
    }

    #[test]
    fn leaves_the_game_as_it_was() {
        let game = Game::new("clean");
        game.write("vorbisFile.dll", "original");
        game.write("cleo/mine.cs", "mine");
        game.install(
            "cleo",
            "1",
            &[
                ("CLEO.asi", "cleo"),
                ("vorbisFile.dll", "loader"),
                ("cleo\\cleo_text\\a.fxt", "text"),
            ],
        )
        .unwrap();
        game.has(&[
            ("CLEO.asi", "cleo"),
            ("vorbisFile.dll", "loader"),
            ("cleo/cleo_text/a.fxt", "text"),
            ("cleo/mine.cs", "mine"),
            ("omp-launcher-backup/vorbisFile.dll", "original"),
        ]);
        assert_eq!(game.complete(), [true]);

        uninstall(&game.dir(), "cleo").unwrap();
        game.has(&[("vorbisFile.dll", "original"), ("cleo/mine.cs", "mine")]);
        assert!(!game.dir().join("cleo/cleo_text").exists());
        assert!(!game.dir().join(MANIFEST).exists() && !game.dir().join(BACKUP_DIR).exists());
        uninstall(&game.dir(), "cleo").unwrap();
    }

    #[test]
    fn repairs_and_updates() {
        let game = Game::new("update");
        game.write("a.asi", "before");
        let first = [("a.asi", "a1"), ("old/b.txt", "b1"), ("cleo/cleo.ini", "default")];
        game.install("m", "1", &first).unwrap();
        fs::remove_file(game.dir().join("a.asi")).unwrap();
        game.write("cleo/cleo.ini", "changed");
        assert_eq!(game.complete(), [false]);
        game.install("m", "1", &first).unwrap();
        assert_eq!(game.complete(), [true]);

        let second = [("a.asi", "a2"), ("c.txt", "c2"), ("cleo/cleo.ini", "default 2")];
        game.install("m", "2", &second).unwrap();
        game.has(&[
            ("a.asi", "a2"),
            ("c.txt", "c2"),
            ("cleo/cleo.ini", "changed"),
            ("omp-launcher-backup/a.asi", "before"),
        ]);
        assert!(!game.dir().join("old").exists());
        assert_eq!(installed(&game.dir())[0].0.version, "2");

        // The settings of the user stay.
        uninstall(&game.dir(), "m").unwrap();
        game.has(&[("a.asi", "before"), ("cleo/cleo.ini", "changed")]);

        // Unless they are the ones of a mod, even if it is from another version.
        fs::remove_file(game.dir().join("cleo/cleo.ini")).unwrap();
        game.install("m", "1", &first).unwrap();
        game.install("m", "2", &second).unwrap();
        game.install("other", "1", &[("cleo/cleo.ini", "default 3")]).unwrap();
        uninstall(&game.dir(), "m").unwrap();
        game.has(&[("a.asi", "before"), ("cleo/cleo.ini", "default")]);
        uninstall(&game.dir(), "other").unwrap();
        game.has(&[("a.asi", "before")]);
    }

    #[test]
    fn puts_the_settings_to_start_with() {
        let game = Game::new("settings");
        let before = game.files();
        game.install("core", "1", &[("core.asi", "1")]).unwrap();
        game.has(&[("core.asi", "1"), ("core.ini", "Reports=0")]);
        // The ones of the user stay, also when the package has its own.
        game.write("core.ini", "Reports=1");
        game.install("core", "2", &[("core.asi", "2"), ("Core.ini", "x")]).unwrap();
        game.has(&[("core.asi", "2"), ("core.ini", "Reports=1")]);
        assert_eq!(game.complete(), [true]);
        fs::remove_file(game.dir().join("core.ini")).unwrap();
        game.install("core", "2", &[("core.asi", "2"), ("Core.ini", "x")]).unwrap();
        game.has(&[("core.asi", "2"), ("core.ini", "Reports=0")]);
        uninstall(&game.dir(), "core").unwrap();
        assert_eq!(game.files(), before);
    }

    #[test]
    fn mods_can_share_files() {
        let game = Game::new("shared");
        game.write("vorbisFile.dll", "original");
        game.install("cleo", "1", &[("vorbisFile.dll", "loader"), ("CLEO.asi", "c")]).unwrap();
        game.install("moon", "1", &[("VorbisFile.dll", "loader 2"), ("Moon.asi", "m")]).unwrap();
        assert_eq!(game.complete(), [true, true]);
        // The version of the one that leaves is still good for the other.
        uninstall(&game.dir(), "moon").unwrap();
        assert_eq!(game.complete(), [true]);
        assert_eq!(fs::read(game.dir().join("vorbisFile.dll")).unwrap(), b"loader 2");
        fs::write(game.dir().join("vorbisFile.dll"), "broken").unwrap();
        assert_eq!(game.complete(), [false]);
        game.install("cleo", "1", &[("vorbisFile.dll", "loader"), ("CLEO.asi", "c")]).unwrap();
        game.install("moon", "1", &[("VorbisFile.dll", "loader 2"), ("Moon.asi", "m")]).unwrap();
        uninstall(&game.dir(), "cleo").unwrap();
        assert_eq!(game.complete(), [true]);
        assert_eq!(fs::read(game.dir().join("vorbisFile.dll")).unwrap(), b"loader 2");
        uninstall(&game.dir(), "moon").unwrap();
        assert_eq!(fs::read(game.dir().join("vorbisFile.dll")).unwrap(), b"original");
        assert_eq!(game.files().len(), 2);
    }

    #[test]
    fn only_the_files_for_that_samp_are_installed() {
        let game = Game::new("variants");
        let files =
            [("SA-MP R1/S.asi", "r1"), ("SA-MP R1/r1.txt", "1"), ("r5/S.asi", "r5"), ("a", "a")];
        game.install_variant("s", "1", &files, "SA-MP R1").unwrap();
        game.has(&[("S.asi", "r1"), ("r1.txt", "1"), ("a", "a")]);
        assert_eq!(installed(&game.dir())[0].0.variant, "SA-MP R1");

        // The SA-MP of the game was changed.
        game.install_variant("s", "1", &files, "R5").unwrap();
        game.has(&[("S.asi", "r5"), ("a", "a")]);
        assert_eq!(installed(&game.dir())[0].0.variant, "R5");

        for name in ["gta_sa.exe", "samp.dll", "omp-launcher-mods.json"] {
            let path = format!("R5/{name}");
            assert!(game.install_variant("s", "2", &[(&path, "x")], "R5").is_err());
        }
        uninstall(&game.dir(), "s").unwrap();
        game.has(&[]);
    }

    #[test]
    fn nothing_changes_when_it_fails() {
        use std::os::windows::fs::OpenOptionsExt;
        let game = Game::new("fails");
        game.write("a.txt", "mine");
        game.write("used.asi", "in use");
        let used = game.dir().join("used.asi");
        let lock = fs::OpenOptions::new().read(true).share_mode(1).open(used).unwrap();
        let files = [("a.txt", "a"), ("new/b.txt", "b"), ("used.asi", "c")];
        assert!(matches!(game.install("m", "1", &files), Err(LauncherError::InUse(_))));
        game.has(&[("a.txt", "mine"), ("used.asi", "in use")]);
        assert!(!game.dir().join("new").exists() && !game.dir().join(MANIFEST).exists());
        drop(lock);
        game.install("m", "1", &files).unwrap();

        // The game folder has to have a game.
        fs::remove_file(game.dir().join(GTA_SA_EXECUTABLE)).unwrap();
        assert!(matches!(game.install("m", "1", &files), Err(LauncherError::NotFound(_))));
    }

    #[test]
    fn never_leaves_the_game_folder() {
        for path in [
            "../a",
            "a/../../b",
            "/a",
            "C:/a",
            "C:a",
            "a//b",
            "a/",
            "",
            ".",
            "a/.",
            "a.",
            "a ",
            "NUL",
            "x/con.txt",
            "com1",
            "LPT9.log",
            "a\0b",
            "a\\..\\b",
            "a:b",
            "a?",
            "gta_sa.exe",
            "SAMP.dll",
            "omp-launcher-mods.json",
            "omp-launcher-backup/a",
        ] {
            assert_eq!(safe_path(path), None, "{path:?}");
        }
        for path in ["a.asi", "moonloader/lib/a b.lua", "SAMP/x.txd", "com10", "console.txt", "ñ"]
        {
            assert_eq!(safe_path(path).as_deref(), Some(path));
        }
        assert_eq!(safe_path("a\\b").as_deref(), Some("a/b"));

        let game = Game::new("escape");
        for name in ["../out.txt", "gta_sa.exe", "C:\\out.txt"] {
            assert!(game.install("m", "1", &[("a.txt", "a"), (name, "x")]).is_err());
        }
        assert!(game.install("m", "1", &[("a.txt", "a"), ("A.TXT", "b")]).is_err());
        game.has(&[]);
        assert!(!game.0.join("out.txt").exists());

        // Neither with a list of installed files that somebody wrote.
        fs::write(game.0.join("out.txt"), "out").unwrap();
        let list = r#"{"mods":[{"id":"m","files":[{"path":"../out.txt"},{"path":"gta_sa.exe"}]}]}"#;
        fs::write(game.dir().join(MANIFEST), list).unwrap();
        uninstall(&game.dir(), "m").unwrap();
        assert!(game.0.join("out.txt").exists());
        game.has(&[]);
    }

    #[test]
    fn a_damaged_list_does_not_block_the_rest() {
        let game = Game::new("damaged");
        fs::write(game.dir().join(MANIFEST), "{").unwrap();
        assert!(installed(&game.dir()).is_empty());
        game.install("m", "1", &[("a.txt", "a")]).unwrap();
        assert_eq!(game.complete(), [true]);
        assert!(game.dir().join(format!("{MANIFEST}.old")).exists());
    }
}
