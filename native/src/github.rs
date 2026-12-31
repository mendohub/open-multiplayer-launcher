//! The releases that are read from GitHub: the ones of the launcher and of the
//! mods of this fork, and the ones of the authors of some of those mods. Those
//! of open.mp are never read: they are of another launcher.

use std::path::Path;
use std::time::Duration;

use serde::{Deserialize, Serialize};

use crate::errors::*;
use crate::{files, net};

/// Both have to be public, or nobody else can see their releases.
pub const LAUNCHER: &str = "mendohub/open-multiplayer-launcher";
pub const MODS: &str = "mendohub/open-multiplayer-launcher-mods";

/// Mods that are downloaded from the repository of their author. A new one has
/// to be added here: what is written in the information of a mod is not enough.
const AUTHORS: [&str; 1] = ["xKumorio/ModernCore"];

/// Only when building a launcher to test, which reads them from there.
const TEST_SERVER: Option<&str> = option_env!("OMP_LAUNCHER_TEST_SERVER");

/// GitHub answers up to 60 times per hour to each address, so it is not asked
/// more than needed.
const TIMEOUT: Duration = Duration::from_secs(20);
const PER_PAGE: usize = 100;
const MAX_PAGES: usize = 5;
const MAX_FILE_SIZE: u64 = 256 * 1024;

#[derive(Serialize, Deserialize, Default, Clone)]
#[serde(default)]
pub struct Release {
    pub tag_name: String,
    pub body: Option<String>,
    pub draft: bool,
    pub prerelease: bool,
    pub published_at: Option<String>,
    pub assets: Vec<Asset>,
}

/// A file of a release.
#[derive(Serialize, Deserialize, Default, Clone, Debug, PartialEq)]
#[serde(default)]
pub struct Asset {
    pub name: String,
    pub size: u64,
    /// GitHub calculates it when the file is uploaded.
    digest: Option<String>,
    browser_download_url: String,
}

/// The repository of an author, if it is one of the known ones.
pub fn author(repository: &str) -> Option<&'static str> {
    AUTHORS.into_iter().find(|known| known.eq_ignore_ascii_case(repository))
}

/// `None` when there is none yet, or the repository is private.
pub fn latest(repository: &str) -> Result<Option<Release>> {
    // GitHub leaves out the drafts and the ones marked as a pre-release.
    get(&format!("{}/repos/{repository}/releases/latest", api()))
}

/// The newest first.
pub fn releases(repository: &str) -> Result<Vec<Release>> {
    let mut found: Vec<Release> = Vec::new();
    for page in 1..=MAX_PAGES {
        let url = format!("{}/repos/{repository}/releases?per_page={PER_PAGE}&page={page}", api());
        let releases: Vec<Release> = get(&url)?.unwrap_or_default();
        let is_last = releases.len() < PER_PAGE;
        found.extend(releases);
        if is_last {
            break;
        }
    }
    found.retain(|release| !release.draft && !release.prerelease);
    // The dates are written in a way that can be compared as text.
    found.sort_by(|a, b| b.published_at.cmp(&a.published_at));
    Ok(found)
}

/// Content of a small file of the repository. `None` when it is not there.
pub fn file(repository: &str, name: &str) -> Result<Option<Vec<u8>>> {
    let url = format!("{}/repos/{repository}/contents/{name}", api());
    let Some(mut response) = request(&url, "application/vnd.github.raw+json")? else {
        return Ok(None);
    };
    let body = response.body_mut().with_config().limit(MAX_FILE_SIZE);
    body.read_to_vec().map(Some).map_err(|error| LauncherError::Network(error.to_string()))
}

fn api() -> &'static str {
    TEST_SERVER.unwrap_or("https://api.github.com")
}

fn get<T: serde::de::DeserializeOwned>(url: &str) -> Result<Option<T>> {
    let Some(mut response) = request(url, "application/vnd.github+json")? else {
        return Ok(None);
    };
    let content = response.body_mut().read_json();
    content.map(Some).map_err(|error| LauncherError::Network(error.to_string()))
}

fn request(url: &str, accept: &str) -> Result<Option<ureq::http::Response<ureq::Body>>> {
    let response = net::agent(Some(TIMEOUT))
        .get(url)
        .header("Accept", accept)
        .header("X-GitHub-Api-Version", "2022-11-28")
        .call();
    match response {
        Ok(response) => Ok(Some(response)),
        Err(ureq::Error::StatusCode(404)) => Ok(None),
        Err(error) => Err(LauncherError::Network(error.to_string())),
    }
}

impl Release {
    pub fn asset(&self, is_wanted: impl Fn(&str) -> bool) -> Option<&Asset> {
        self.assets.iter().find(|asset| is_wanted(&asset.name.to_lowercase()))
    }
}

impl Asset {
    /// `None` when it cannot be checked, so it cannot be used either.
    pub fn sha256(&self) -> Option<&str> {
        let sha256 = self.digest.as_deref()?.strip_prefix("sha256:")?;
        let is_valid = sha256.len() == 64
            && sha256.bytes().all(|byte| matches!(byte, b'0'..=b'9' | b'a'..=b'f'));
        is_valid.then_some(sha256)
    }

    /// Leaves the file there once it has been checked.
    pub fn download(&self, repository: &str, target: &Path, progress: &dyn Fn(f32)) -> Result<()> {
        let site = TEST_SERVER.unwrap_or("https://github.com");
        let origin = format!("{site}/{repository}/releases/download/");
        let (Some(sha256), true) = (self.sha256(), self.browser_download_url.starts_with(&origin))
        else {
            return Err(LauncherError::InvalidInput(format!("{} cannot be checked", self.name)));
        };
        files::obtain_release(&self.browser_download_url, target, sha256, progress)
    }
}

#[cfg(test)]
pub mod tests {
    use super::*;

    pub fn asset(name: &str, digest: &str, url: &str) -> Asset {
        Asset {
            name: name.to_string(),
            size: 1,
            digest: Some(digest.to_string()),
            browser_download_url: url.to_string(),
        }
    }

    #[test]
    fn only_uses_files_that_can_be_checked() {
        let sha256 = "ba7816bf8f01cfea414140de5dae2223b00361a396177a9cb410ff61f20015ad";
        let good = asset("a.zip", &format!("sha256:{sha256}"), "https://github.com/a/b.zip");
        assert_eq!(good.sha256(), Some(sha256));
        assert_eq!(asset("a.zip", "md5:900150983cd24fb0d6963f7d28e17f72", "").sha256(), None);
        assert_eq!(asset("a.zip", "sha256:../../x", "").sha256(), None);
        assert_eq!(Asset::default().sha256(), None);

        // Neither files of another repository.
        let file = std::env::temp_dir().join("omp-launcher-never");
        let result = good.download(MODS, &file, &|_| ());
        assert!(matches!(result, Err(LauncherError::InvalidInput(_))) && !file.exists());
        assert!(!LAUNCHER.contains("openmultiplayer") && !MODS.contains("openmultiplayer"));

        assert_eq!(author("xkumorio/moderncore"), Some("xKumorio/ModernCore"));
        for other in ["", MODS, "xKumorio/Other", "xKumorio/ModernCore/../Other"] {
            assert_eq!(author(other), None, "{other}");
        }
    }

    #[test]
    fn reads_what_github_answers() {
        let release: Release = serde_json::from_str(
            r#"{"tag_name": "v1.2.0", "name": null, "body": null, "draft": false, "id": 5,
                "assets": [{"name": "Mod.JSON", "size": 3, "digest": null,
                            "browser_download_url": "https://github.com/x"}]}"#,
        )
        .unwrap();
        assert_eq!(release.tag_name, "v1.2.0");
        assert!(release.asset(|name| name == "mod.json").is_some());
    }

    /// Uses the network: `cargo test -- --ignored`. With the releases of
    /// another project, as the ones of this fork may not be there yet.
    #[test]
    #[ignore]
    fn downloads_from_a_real_release() {
        let repository = "BurntSushi/ripgrep";
        let release = latest(repository).unwrap().unwrap();
        assert_eq!(releases(repository).unwrap()[0].tag_name, release.tag_name);
        let assets = release.assets.iter().filter(|asset| asset.sha256().is_some());
        let asset = assets.min_by_key(|asset| asset.size).unwrap();
        let file = std::env::temp_dir().join(format!("omp-launcher-asset-{}", std::process::id()));
        asset.download(repository, &file, &|_| ()).unwrap();
        assert_eq!(std::fs::metadata(&file).unwrap().len(), asset.size);
        std::fs::remove_file(file).unwrap();
        assert!(latest("mendohub/this-does-not-exist").unwrap().is_none());
    }
}
