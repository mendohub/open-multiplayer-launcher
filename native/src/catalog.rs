//! The mods to choose from: each one is a release of the repository of mods.
//! The tag has its identifier and its version, like `cleo-4.4.4`, and its
//! files are `mod.json`, the package (.zip) and the cover (.png or .jpg). When
//! `mod.json` has a `source`, the package and the version are the ones of the
//! last release of its author.
//! `categories.json`, in the repository itself, has the categories.

use std::collections::{BTreeMap, HashMap, HashSet};
use std::fs;
use std::path::{Path, PathBuf};
use std::time::Duration;

use log::warn;
use serde::Deserialize;

use crate::errors::*;
use crate::github::{self, Asset, Release};
use crate::texts::Language;
use crate::{net, packages, updates};

const INFO_NAME: &str = "mod.json";
const LIST_NAME: &str = "catalog.json";
const CATEGORIES_NAME: &str = "categories.json";
const MAX_INFO_SIZE: u64 = 64 * 1024;
const MAX_COVER_SIZE: u64 = 8 * 1024 * 1024;
const MAX_ID_LEN: usize = 40;
const MAX_CATEGORIES: usize = 30;
/// Small files that are downloaded at the same time.
const DOWNLOADS: usize = 6;
/// A download that is older than this was not finished.
const LEFT_AFTER: Duration = Duration::from_secs(24 * 60 * 60);

#[derive(Default)]
pub struct Catalog {
    pub mods: Vec<Mod>,
    /// In the order of the file.
    pub categories: Vec<Category>,
}

/// A group of mods, which can be in several of them.
#[derive(Deserialize, Default, Clone, Debug, PartialEq)]
#[serde(default)]
pub struct Category {
    pub id: String,
    name: HashMap<String, String>,
    pub mods: HashSet<String>,
}

#[derive(Clone)]
pub struct Mod {
    pub id: String,
    pub version: String,
    pub info: Info,
    pub package: Asset,
    /// Where the package is.
    repository: &'static str,
    /// When its first release was published. It can be compared as text.
    pub uploaded: String,
    cover: Option<Asset>,
}

/// Content of `mod.json`.
#[derive(Deserialize, Default, Clone, Debug, PartialEq)]
#[serde(default)]
pub struct Info {
    pub name: String,
    pub author: String,
    pub website: String,
    description: HashMap<String, String>,
    /// Versions of SA-MP where it works. Empty when it does in all of them.
    pub samp: Vec<String>,
    /// Other mods that it needs.
    pub requires: Vec<String>,
    /// It has other mods of the catalog inside.
    pub pack: bool,
    /// Files, or folders ending in `/`, that the user changes.
    pub keep: Vec<String>,
    /// Files that show that the game has it, even if something else put it.
    pub detect: Vec<String>,
    /// For the mods that are different in each version of SA-MP: the folder of
    /// the package that has the files for it.
    pub variants: BTreeMap<String, String>,
    /// The repository of its author, when it is downloaded from there.
    source: String,
    /// Text of the settings to start with, by file.
    pub settings: BTreeMap<String, String>,
}

/// `sampfuncs-5.4.1-final` is the version `5.4.1-final` of `sampfuncs`.
fn split_tag(tag: &str) -> Option<(&str, &str)> {
    let numbers = tag.match_indices('-').map(|(index, _)| index);
    let mut numbers =
        numbers.filter(|index| tag[index + 1..].starts_with(|c: char| c.is_ascii_digit()));
    let (id, version) = tag.split_at(numbers.next()?);
    is_id(id).then_some((id, &version[1..]))
}

fn is_id(id: &str) -> bool {
    !id.is_empty()
        && id.len() <= MAX_ID_LEN
        && id.bytes().all(|b| matches!(b, b'a'..=b'z' | b'0'..=b'9' | b'-'))
}

/// Without line breaks or anything that is not text.
fn clean(text: &str, max_len: usize) -> String {
    let text: String = text.chars().filter(|c| !c.is_control()).take(max_len).collect();
    text.trim().to_string()
}

fn read_json<T: serde::de::DeserializeOwned>(content: &[u8]) -> Result<T> {
    // Some editors start the files with this mark.
    let content = content.strip_prefix(b"\xef\xbb\xbf").unwrap_or(content);
    serde_json::from_slice(content).map_err(|error| LauncherError::InvalidInput(error.to_string()))
}

/// In that language, or in one that it has.
fn translated(texts: &HashMap<String, String>, language: Language) -> &str {
    let find = |code: &str| texts.get(code).filter(|text| !text.is_empty());
    let codes = [language.code(), "en", "es", "pt"];
    codes.into_iter().find_map(find).map(String::as_str).unwrap_or_default()
}

impl Category {
    /// The ones that cannot be used are left out.
    fn parse(content: &[u8]) -> Result<Vec<Self>> {
        #[derive(Deserialize)]
        struct Content {
            categories: Vec<Category>,
        }
        let mut categories = read_json::<Content>(content)?.categories;
        let mut seen = HashSet::new();
        categories.retain_mut(|category| {
            for name in category.name.values_mut() {
                *name = clean(name, 30);
            }
            let is_valid = is_id(&category.id)
                && !category.name(Language::English).is_empty()
                && seen.insert(category.id.clone());
            if !is_valid {
                warn!("The category {:?} was left out", category.id);
            }
            is_valid
        });
        categories.truncate(MAX_CATEGORIES);
        Ok(categories)
    }

    pub fn name(&self, language: Language) -> &str {
        translated(&self.name, language)
    }

    /// Like the mods, the last ones are kept for when there is no connection.
    fn load(dir: &Path) -> Vec<Self> {
        let saved = dir.join(CATEGORIES_NAME);
        let loaded = github::file(github::MODS, CATEGORIES_NAME).and_then(|content| {
            let Some(content) = content else {
                let _ = fs::remove_file(&saved);
                return Ok(Vec::new());
            };
            let categories = Self::parse(&content)?;
            if let Err(error) = fs::create_dir_all(dir).and_then(|()| fs::write(&saved, &content)) {
                warn!("Could not save the categories: {error}");
            }
            Ok(categories)
        });
        loaded.unwrap_or_else(|error| {
            warn!("Using the last categories: {error}");
            let content = fs::read(&saved).ok();
            content.and_then(|content| Self::parse(&content).ok()).unwrap_or_default()
        })
    }
}

impl Info {
    fn parse(content: &[u8]) -> Result<Self> {
        let invalid = LauncherError::InvalidInput;
        let mut info: Self = read_json(content)?;
        info.name = clean(&info.name, 60);
        info.author = clean(&info.author, 60);
        info.website = net::website(&info.website).unwrap_or_default();
        for text in info.description.values_mut() {
            *text = updates::readable(text);
        }
        for version in &mut info.samp {
            *version = clean(version, 20);
        }
        for path in info.detect.iter().chain(info.settings.keys()) {
            if packages::safe_path(path).is_none() {
                return Err(invalid(format!("{path:?} is not allowed")));
            }
        }
        for folder in info.variants.values_mut() {
            let path = folder.strip_suffix('/').unwrap_or(folder);
            let Some(path) = packages::safe_path(path) else {
                return Err(invalid(format!("{folder:?} is not allowed")));
            };
            *folder = path;
        }
        if info.samp.is_empty() {
            info.samp = info.variants.keys().map(|version| clean(version, 20)).collect();
        }
        if info.name.is_empty() {
            return Err(invalid("it has no name".to_string()));
        }
        Ok(info)
    }

    pub fn description(&self, language: Language) -> &str {
        translated(&self.description, language)
    }

    pub fn works_with(&self, samp: &str) -> bool {
        self.samp.is_empty() || self.samp.iter().any(|version| version.eq_ignore_ascii_case(samp))
    }

    /// The folder of the package for that version of SA-MP, which is empty if
    /// it is the same for all of them. `None` when there is nothing for it.
    pub fn variant_for(&self, samp: Option<&str>) -> Option<&str> {
        if self.variants.is_empty() {
            return Some("");
        }
        let mut variants = self.variants.iter();
        let found = variants
            .find(|(version, _)| samp.is_some_and(|samp| version.eq_ignore_ascii_case(samp)))?;
        Some(found.1)
    }
}

/// The last mods that could be loaded are shown without a connection. `dir`
/// has what was downloaded before.
pub fn load(dir: &Path) -> Result<Catalog> {
    std::thread::scope(|scope| {
        let categories = scope.spawn(|| Category::load(dir));
        let mods = load_mods(dir)?;
        Ok(Catalog { mods, categories: categories.join().unwrap_or_default() })
    })
}

/// The last ones that could be loaded are used without a connection.
fn releases(repository: &str, list: &Path) -> Result<Vec<Release>> {
    match github::releases(repository) {
        Ok(releases) => {
            let saved = list
                .parent()
                .map_or(Ok(()), fs::create_dir_all)
                .and_then(|()| Ok(serde_json::to_vec(&releases)?))
                .and_then(|content| fs::write(list, content));
            if let Err(error) = saved {
                warn!("Could not save the releases of {repository}: {error}");
            }
            Ok(releases)
        }
        Err(error) => {
            let saved = fs::read(list).ok().and_then(|list| serde_json::from_slice(&list).ok());
            let Some(saved) = saved else { return Err(error) };
            warn!("Using the last releases of {repository}: {error}");
            Ok(saved)
        }
    }
}

fn load_mods(dir: &Path) -> Result<Vec<Mod>> {
    let releases = releases(github::MODS, &dir.join(LIST_NAME))?;
    let candidates = newest(&releases);
    let mut mods = Vec::new();
    for group in candidates.chunks(DOWNLOADS) {
        let loaded: Vec<_> = std::thread::scope(|scope| {
            let threads: Vec<_> =
                group.iter().map(|found| scope.spawn(move || found.load(dir))).collect();
            threads.into_iter().map(|thread| thread.join()).collect()
        });
        for (candidate, result) in group.iter().zip(loaded) {
            match result {
                Ok(Ok(found)) => mods.push(found),
                Ok(Err(error)) => warn!("{} was left out: {error}", candidate.release.tag_name),
                Err(_) => warn!("{} was left out", candidate.release.tag_name),
            }
        }
    }
    sort(&mut mods);
    remove_unused(dir, &mods, &candidates);
    Ok(mods)
}

/// The packs go first, and the rest by name. It is the order of the ones that
/// were uploaded at the same time.
fn sort(mods: &mut [Mod]) {
    mods.sort_by_key(|found| (!found.info.pack, found.info.name.to_lowercase()));
}

struct Candidate<'a> {
    id: &'a str,
    version: &'a str,
    release: &'a Release,
    uploaded: &'a str,
}

/// The last release of each mod.
fn newest(releases: &[Release]) -> Vec<Candidate<'_>> {
    let mut found: Vec<Candidate> = Vec::new();
    for release in releases {
        let Some((id, version)) = split_tag(&release.tag_name) else { continue };
        let uploaded = release.published_at.as_deref().unwrap_or_default();
        match found.iter_mut().find(|candidate| candidate.id == id) {
            // They go from the newest to the oldest.
            Some(candidate) => candidate.uploaded = uploaded,
            None => found.push(Candidate { id, version, release, uploaded }),
        }
    }
    found
}

impl Candidate<'_> {
    fn load(&self, dir: &Path) -> Result<Mod> {
        let missing = |name: &str| LauncherError::NotFound(name.to_string());
        let info = self.release.asset(|name| name == INFO_NAME).ok_or(missing(INFO_NAME))?;
        let content = fs::read(cached(dir, info, "json", MAX_INFO_SIZE)?)?;
        let info = Info::parse(&content)?;
        let (repository, version, package) = if info.source.is_empty() {
            (github::MODS, self.version.to_string(), package_of(self.release).cloned())
        } else {
            let repository = github::author(&info.source).ok_or_else(|| {
                LauncherError::InvalidInput(format!("{:?} is not a known author", info.source))
            })?;
            let releases = releases(repository, &dir.join(source_list(self.id)))?;
            let last = last_package(&releases).ok_or(missing(".zip"))?;
            (repository, version_of(&last.0.tag_name).to_string(), Some(last.1.clone()))
        };
        let package = package.ok_or(missing(".zip"))?;
        if package.sha256().is_none() {
            return Err(LauncherError::InvalidInput("it has no checksum".to_string()));
        }
        let is_image = |name: &str| [".png", ".jpg", ".jpeg"].iter().any(|e| name.ends_with(e));
        Ok(Mod {
            id: self.id.to_string(),
            version: clean(&version, 20),
            info,
            package,
            repository,
            uploaded: self.uploaded.to_string(),
            cover: self.release.asset(is_image).cloned(),
        })
    }
}

fn package_of(release: &Release) -> Option<&Asset> {
    release.asset(|name| name.ends_with(".zip"))
}

/// An author may publish something else in a release, like a single file.
fn last_package(releases: &[Release]) -> Option<(&Release, &Asset)> {
    let mut packages = releases.iter().filter_map(|release| Some((release, package_of(release)?)));
    packages.find(|(_, package)| package.sha256().is_some())
}

/// `v1.5` is the version `1.5`.
fn version_of(tag: &str) -> &str {
    let number = tag.strip_prefix(['v', 'V']);
    number.filter(|number| number.starts_with(|c: char| c.is_ascii_digit())).unwrap_or(tag)
}

/// Where the releases of the author of a mod are kept.
fn source_list(id: &str) -> String {
    format!("source-{id}.json")
}

/// The names have the checksum, so they tell which file it is.
fn cache_name(asset: &Asset, extension: &str) -> Option<String> {
    Some(format!("{}.{extension}", asset.sha256()?))
}

/// Path of a small file, which is only downloaded the first time.
fn cached(dir: &Path, asset: &Asset, extension: &str, max_size: u64) -> Result<PathBuf> {
    let name = cache_name(asset, extension).filter(|_| asset.size <= max_size);
    let Some(name) = name else {
        return Err(LauncherError::InvalidInput(format!("{} cannot be used", asset.name)));
    };
    let file = dir.join(name);
    if !file.is_file() {
        asset.download(github::MODS, &file, &|_| ())?;
    }
    Ok(file)
}

impl Mod {
    #[cfg(test)]
    pub fn for_tests(id: &str, info: &str) -> Self {
        Self {
            id: id.to_string(),
            version: "1".to_string(),
            info: Info::parse(info.as_bytes()).unwrap(),
            package: Asset::default(),
            repository: github::MODS,
            uploaded: String::new(),
            cover: None,
        }
    }

    pub fn cover(&self, dir: &Path) -> Result<Option<PathBuf>> {
        let Some(asset) = &self.cover else { return Ok(None) };
        cached(dir, asset, self.cover_extension(asset), MAX_COVER_SIZE).map(Some)
    }

    fn cover_extension(&self, asset: &Asset) -> &'static str {
        if asset.name.to_lowercase().ends_with(".png") {
            "png"
        } else {
            "jpg"
        }
    }

    /// Downloads the package, which is not kept after installing it.
    pub fn download(&self, dir: &Path, progress: &dyn Fn(f32)) -> Result<PathBuf> {
        let Some(name) = cache_name(&self.package, "zip") else {
            return Err(LauncherError::InvalidInput("it has no checksum".to_string()));
        };
        let file = dir.join(name);
        self.package.download(self.repository, &file, progress)?;
        Ok(file)
    }
}

/// Deletes the files of versions that are not in the catalog anymore.
fn remove_unused(dir: &Path, mods: &[Mod], candidates: &[Candidate]) {
    let mut used: HashSet<String> = HashSet::from([LIST_NAME, CATEGORIES_NAME].map(str::to_string));
    let infos = candidates.iter().filter_map(|c| c.release.asset(|name| name == INFO_NAME));
    used.extend(infos.filter_map(|asset| cache_name(asset, "json")));
    used.extend(candidates.iter().map(|candidate| source_list(candidate.id)));
    for found in mods {
        let cover = found.cover.as_ref();
        used.extend(cover.and_then(|asset| cache_name(asset, found.cover_extension(asset))));
    }
    let Ok(entries) = fs::read_dir(dir) else { return };
    for entry in entries.flatten() {
        let name = entry.file_name().to_string_lossy().into_owned();
        // One of these may be in use, unless it was left there.
        let is_download = name.ends_with(".zip") || name.ends_with(".download");
        let age = entry.metadata().and_then(|file| file.modified()).map(|time| time.elapsed());
        let is_recent = !matches!(age, Ok(Ok(age)) if age > LEFT_AFTER);
        if !used.contains(&name) && !(is_download && is_recent) {
            let _ = fs::remove_file(entry.path());
        }
    }
}

/// What has to be installed for a mod to work, itself the last. The error has
/// the one that is not in the catalog.
pub fn with_requirements<'a>(
    mods: &'a [Mod],
    installed: &HashSet<&str>,
    id: &str,
) -> std::result::Result<Vec<&'a Mod>, String> {
    fn add<'a>(
        mods: &'a [Mod],
        installed: &HashSet<&str>,
        id: &str,
        visited: &mut HashSet<String>,
        found: &mut Vec<&'a Mod>,
    ) -> std::result::Result<(), String> {
        // Two mods may need each other.
        if !visited.insert(id.to_string()) {
            return Ok(());
        }
        let wanted = mods.iter().find(|other| other.id == id).ok_or(id.to_string())?;
        for required in &wanted.info.requires {
            if !installed.contains(required.as_str()) {
                add(mods, installed, required, visited, found)?;
            }
        }
        found.push(wanted);
        Ok(())
    }
    let mut found = Vec::new();
    add(mods, installed, id, &mut HashSet::new(), &mut found)?;
    Ok(found)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn a_mod(id: &str, requires: &[&str]) -> Mod {
        Mod {
            id: id.to_string(),
            version: "1".to_string(),
            info: Info {
                requires: requires.iter().map(|id| id.to_string()).collect(),
                ..Default::default()
            },
            package: Asset::default(),
            repository: github::MODS,
            uploaded: String::new(),
            cover: None,
        }
    }

    #[test]
    fn uses_the_last_package_of_an_author() {
        let release = |tag: &str, file: &str, digest: &str| Release {
            tag_name: tag.to_string(),
            assets: vec![github::tests::asset(file, digest, "")],
            ..Default::default()
        };
        let sha256 = format!("sha256:{}", "a".repeat(64));
        let releases = [
            release("v1.7", "Mod.zip", "md5:1"),
            release("v1.6", "Mod.asi", &sha256),
            release("v1.5", "Mod.ZIP", &sha256),
            release("v1.4", "Mod.zip", &sha256),
        ];
        assert_eq!(last_package(&releases).unwrap().0.tag_name, "v1.5");
        assert!(last_package(&releases[..2]).is_none());
        assert_eq!(["v1.5", "1.5", "V2", "vista"].map(version_of), ["1.5", "1.5", "2", "vista"]);
    }

    #[test]
    fn tags_have_the_mod_and_its_version() {
        assert_eq!(split_tag("cleo-4.4.4"), Some(("cleo", "4.4.4")));
        assert_eq!(split_tag("sampfuncs-5.4.1-final"), Some(("sampfuncs", "5.4.1-final")));
        assert_eq!(split_tag("fix-r3-1.0"), Some(("fix-r3", "1.0")));
        for tag in ["v1.0", "cleo", "-1.0", "CLEO-4", "../a-1", "a b-1", "cleo-", ""] {
            assert_eq!(split_tag(tag), None, "{tag}");
        }
    }

    #[test]
    fn only_the_last_release_of_each_mod_counts() {
        let release = |(tag, date): (&str, &str)| Release {
            tag_name: tag.to_string(),
            published_at: Some(date.to_string()),
            ..Default::default()
        };
        let releases =
            [("cleo-5.0", "4"), ("moonloader-0.26", "3"), ("cleo-4.4", "2"), ("v1", "1")];
        let releases = releases.map(release);
        let found = newest(&releases);
        let found: Vec<_> = found.iter().map(|c| (c.id, c.version, c.uploaded)).collect();
        assert_eq!(found, [("cleo", "5.0", "2"), ("moonloader", "0.26", "3")]);
    }

    #[test]
    fn packs_go_first() {
        let mut mods = vec![
            Mod::for_tests("c", r#"{"name": "cleo"}"#),
            Mod::for_tests("e", r#"{"name": "Essentials", "pack": true}"#),
            Mod::for_tests("b", r#"{"name": "Browser"}"#),
        ];
        sort(&mut mods);
        assert_eq!(mods.iter().map(|m| m.id.as_str()).collect::<Vec<_>>(), ["e", "b", "c"]);
    }

    #[test]
    fn reads_the_categories() {
        let categories = Category::parse(
            "\u{feff}{\"new\": 1, \"categories\": [
              {\"id\": \"graphics\", \"name\": {\"en\": \"Graphics\\n\", \"es\": \"Gráficos\"},
               \"mods\": [\"skygfx\", \"not-there\"]},
              {\"id\": \"graphics\", \"name\": {\"en\": \"Again\"}},
              {\"id\": \"../a\", \"name\": {\"en\": \"Bad\"}},
              {\"id\": \"nameless\", \"name\": {\"es\": \" \"}},
              {\"id\": \"new\", \"name\": {\"es\": \"Nueva\"}}]}"
                .as_bytes(),
        )
        .unwrap();
        let names: Vec<_> = categories.iter().map(|c| c.name(Language::Portuguese)).collect();
        assert_eq!(names, ["Graphics", "Nueva"]);
        assert_eq!(categories[0].name(Language::Spanish), "Gráficos");
        assert!(categories[0].mods.contains("skygfx") && categories[1].mods.is_empty());
        assert!(Category::parse(b"{}").is_err() && Category::parse(b"404").is_err());
    }

    #[test]
    fn reads_the_information_of_a_mod() {
        let info = Info::parse(
            "\u{feff}{\"name\": \" CLEO\\n4 \", \"website\": \"javascript:alert(1)\",
              \"description\": {\"en\": \"Scripts\", \"es\": \"Programas\"},
              \"samp\": [\"0.3.7-R1\"], \"detect\": [\"CLEO.asi\"], \"new\": 1}"
                .as_bytes(),
        )
        .unwrap();
        assert_eq!((info.name.as_str(), info.website.as_str()), ("CLEO4", ""));
        assert_eq!(info.description(Language::Spanish), "Programas");
        assert_eq!(info.description(Language::Portuguese), "Scripts");
        assert!(info.works_with("0.3.7-r1") && !info.works_with("0.3.DL"));
        assert!(Info::default().works_with("0.3.DL"));
        assert!(Info::parse(b"{}").is_err());
        assert!(Info::parse(br#"{"name": "a", "detect": ["../a"]}"#).is_err());
        assert!(Info::parse(br#"{"name": "a", "settings": {"samp.dll": ""}}"#).is_err());
    }

    #[test]
    fn a_mod_can_be_different_in_each_samp() {
        let info = Info::parse(
            br#"{"name": "a", "variants": {"0.3.7-R1": "SA-MP 0.3.7-R1/", "0.3.DL": "dl"}}"#,
        )
        .unwrap();
        assert_eq!(info.samp, ["0.3.7-R1", "0.3.DL"]);
        assert_eq!(info.variant_for(Some("0.3.7-R1")), Some("SA-MP 0.3.7-R1"));
        assert_eq!(info.variant_for(Some("0.3.dl")), Some("dl"));
        assert_eq!(info.variant_for(Some("0.3.7-R4")), None);
        assert_eq!(info.variant_for(None), None);
        assert_eq!(Info::default().variant_for(None), Some(""));
        for folder in ["", "/", "../a", "C:/a", "gta_sa.exe"] {
            let info = format!(r#"{{"name": "a", "variants": {{"0.3.DL": "{folder}"}}}}"#);
            assert!(Info::parse(info.as_bytes()).is_err(), "{folder}");
        }
    }

    #[test]
    fn installs_what_a_mod_needs_before_it() {
        let mods = [
            a_mod("sampfuncs", &["cleo"]),
            a_mod("cleo", &["loader"]),
            a_mod("loader", &["cleo"]),
            a_mod("broken", &["nope"]),
        ];
        let ids = |installed: &[&str], id: &str| {
            let installed = installed.iter().copied().collect();
            with_requirements(&mods, &installed, id)
                .map(|found| found.iter().map(|m| m.id.clone()).collect::<Vec<_>>())
        };
        assert_eq!(ids(&[], "sampfuncs").unwrap(), ["loader", "cleo", "sampfuncs"]);
        assert_eq!(ids(&["cleo"], "sampfuncs").unwrap(), ["sampfuncs"]);
        assert_eq!(ids(&[], "broken"), Err("nope".to_string()));
    }
}
