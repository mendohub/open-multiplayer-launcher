//! What is downloaded: omp-client.dll, the plugin loaded in the game along
//! with SA-MP, the versions of SA-MP to install, and the installers of what
//! Windows is missing. Only when needed, and
//! nothing is ever used without matching its known checksum. The one of the
//! files of a release is given by GitHub: see github.rs.

use std::fs::{self, File};
use std::io::{Read, Write};
use std::path::{Path, PathBuf};

use log::info;
use sha2::{Digest, Sha256};

use crate::constants::*;
use crate::errors::*;
use crate::net;

// Only changes by editing it here. omp_client.rs has patches for this build.
const OMP_CLIENT_URL: &str = "https://assets.open.mp/omp-client-7.dll";
const OMP_CLIENT_MD5: &str = "dd705a6c2c9a668c0c0c7ab224e36dc0";

// Every version of SA-MP, and the files that all of them share.
const ARCHIVE_URL: &str = "https://assets.open.mp/samp_clients.7z";
const ARCHIVE_MD5: &str = "5572377f1c6f9fbcb673a8cf26c19984";
const ARCHIVE_NAME: &str = "samp_clients.7z";

pub struct ClientFiles {
    root: PathBuf,
}

impl ClientFiles {
    pub fn new(data_dir: &Path) -> Self {
        Self { root: data_dir.join("omp-launcher-files") }
    }

    /// Deletes everything that was downloaded.
    pub fn remove(&self) -> std::io::Result<()> {
        fs::remove_dir_all(&self.root)
    }

    /// Path of the verified omp-client.dll.
    pub fn omp_client(&self, progress: &dyn Fn(f32)) -> Result<PathBuf> {
        let dll = self.root.join("omp").join(OMP_CLIENT_DLL);
        if !matches(&dll, OMP_CLIENT_MD5) {
            let installed = previous_launcher_dir().map(|dir| dir.join("omp").join(OMP_CLIENT_DLL));
            obtain(OMP_CLIENT_URL, installed, &dll, OMP_CLIENT_MD5, progress)?;
        }
        Ok(dll)
    }

    /// Folder with the verified SA-MP files. `needed` has their names in the
    /// archive and their checksums.
    pub fn samp_clients(
        &self,
        needed: &[(String, &str)],
        progress: &dyn Fn(f32),
    ) -> Result<PathBuf> {
        let dir = self.root.join("samp");
        let damaged = || needed.iter().find(|(name, md5)| !matches(&dir.join(name), md5));
        if damaged().is_none() {
            return Ok(dir);
        }
        let archive = self.root.join(ARCHIVE_NAME);
        let installed = previous_launcher_dir().map(|dir| dir.join("samp").join(ARCHIVE_NAME));
        obtain(ARCHIVE_URL, installed, &archive, ARCHIVE_MD5, progress)?;
        let result = sevenz_rust::decompress_file(&archive, &dir);
        let _ = fs::remove_file(&archive);
        result.map_err(|error| std::io::Error::other(format!("Failed to extract: {error}")))?;
        match damaged() {
            Some((name, _)) => {
                Err(std::io::Error::other(format!("{name} failed its check")).into())
            }
            None => Ok(dir),
        }
    }

    /// Where the catalog of mods, their images and their packages go.
    pub fn mods(&self) -> PathBuf {
        self.root.join("mods")
    }

    /// Where ModernCore goes, along with its settings and its log.
    pub fn dx11(&self) -> PathBuf {
        self.root.join("moderncore")
    }

    /// Where it was up to the version 0.2.0, with its previous name.
    pub fn old_dx11(&self) -> PathBuf {
        self.root.join("modernrender")
    }

    /// Folder where that verified installer is.
    pub fn installer(
        &self,
        name: &str,
        url: &str,
        md5: &str,
        progress: &dyn Fn(f32),
    ) -> Result<PathBuf> {
        let dir = self.root.join("components");
        let file = dir.join(name);
        if !matches(&file, md5) {
            obtain(url, None, &file, md5, progress)?;
        }
        Ok(dir)
    }
}

/// Files of the installed launcher, reused to avoid downloading them again.
pub fn previous_launcher_dir() -> Option<PathBuf> {
    dirs_next::data_local_dir().map(|dir| dir.join(DATA_DIR_NAME))
}

/// Puts a file in place only once its checksum has been verified.
fn obtain(
    url: &str,
    installed: Option<PathBuf>,
    target: &Path,
    md5: &str,
    progress: &dyn Fn(f32),
) -> Result<()> {
    let Some(file) = installed.filter(|file| matches(file, md5)) else {
        return download_checked(url, target, &|file| matches(file, md5), progress);
    };
    info!("Reusing {}", file.display());
    let partial = target.with_extension("download");
    if let Some(parent) = target.parent() {
        fs::create_dir_all(parent)?;
    }
    fs::copy(file, &partial)?;
    fs::rename(&partial, target)?;
    Ok(())
}

/// The same for a file of a release.
pub fn obtain_release(
    url: &str,
    target: &Path,
    sha256: &str,
    progress: &dyn Fn(f32),
) -> Result<()> {
    let is_valid = |file: &Path| sha256_of(file).is_ok_and(|found| found == sha256);
    download_checked(url, target, &is_valid, progress)
}

fn download_checked(
    url: &str,
    target: &Path,
    is_valid: &dyn Fn(&Path) -> bool,
    progress: &dyn Fn(f32),
) -> Result<()> {
    let partial = target.with_extension("download");
    if let Some(parent) = target.parent() {
        fs::create_dir_all(parent)?;
    }
    info!("Downloading {url}");
    let downloaded = download(url, &partial, progress);
    if downloaded.is_err() || !is_valid(&partial) {
        let _ = fs::remove_file(&partial);
        downloaded?;
        return Err(LauncherError::Network("The download failed its check".to_string()));
    }
    fs::rename(&partial, target)?;
    Ok(())
}

fn download(url: &str, target: &Path, progress: &dyn Fn(f32)) -> Result<()> {
    let network = |error: ureq::Error| LauncherError::Network(error.to_string());
    let mut response = net::agent(None).get(url).call().map_err(network)?;
    let total = response.body().content_length().unwrap_or(0);
    let mut reader = response.body_mut().as_reader();
    let mut file = File::create(target)?;
    let mut buffer = vec![0u8; 64 * 1024];
    let mut done = 0u64;
    let mut reported = 0;
    loop {
        let read =
            reader.read(&mut buffer).map_err(|error| LauncherError::Network(error.to_string()))?;
        if read == 0 {
            break;
        }
        file.write_all(&buffer[..read])?;
        done += read as u64;
        let percent = (done * 100).checked_div(total).unwrap_or(0);
        if percent != reported {
            reported = percent;
            progress(percent as f32 / 100.0);
        }
    }
    file.flush()?;
    Ok(())
}

pub fn matches(file: &Path, md5: &str) -> bool {
    let Ok(mut file) = File::open(file) else { return false };
    let mut context = md5::Context::new();
    let mut buffer = vec![0u8; 64 * 1024];
    loop {
        match file.read(&mut buffer) {
            Ok(0) => return format!("{:x}", context.compute()) == md5,
            Ok(read) => context.consume(&buffer[..read]),
            Err(_) => return false,
        }
    }
}

pub fn sha256_of(file: &Path) -> std::io::Result<String> {
    let mut file = File::open(file)?;
    let mut context = Sha256::new();
    std::io::copy(&mut file, &mut context)?;
    Ok(format!("{:x}", context.finalize()))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_file_with_another_checksum_is_never_accepted() {
        let file = std::env::temp_dir().join("omp-launcher-checksum-test");
        fs::write(&file, b"abc").unwrap();
        assert!(matches(&file, "900150983cd24fb0d6963f7d28e17f72"));
        assert!(!matches(&file, OMP_CLIENT_MD5));
        assert!(!matches(&file.with_extension("missing"), OMP_CLIENT_MD5));
        let sha256 = "ba7816bf8f01cfea414140de5dae2223b00361a396177a9cb410ff61f20015ad";
        assert_eq!(sha256_of(&file).unwrap(), sha256);
        fs::remove_file(&file).unwrap();
    }

    /// Uses the network: `cargo test -- --ignored`.
    #[test]
    #[ignore]
    fn downloads_the_plugin() {
        let root =
            std::env::temp_dir().join(format!("omp-launcher-files-test-{}", std::process::id()));
        let last = std::cell::Cell::new(0.0);
        let dll = root.join(OMP_CLIENT_DLL);
        obtain(OMP_CLIENT_URL, None, &dll, OMP_CLIENT_MD5, &|done| last.set(done)).unwrap();
        assert!(last.get() > 0.99);
        assert!(matches(&dll, OMP_CLIENT_MD5));

        let other = "900150983cd24fb0d6963f7d28e17f72";
        let rejected = root.join("rejected.dll");
        assert!(obtain(OMP_CLIENT_URL, None, &rejected, other, &|_| ()).is_err());
        assert!(!rejected.exists());

        assert!(matches(&ClientFiles::new(&root).omp_client(&|_| ()).unwrap(), OMP_CLIENT_MD5));
        fs::remove_dir_all(&root).unwrap();
    }
}
