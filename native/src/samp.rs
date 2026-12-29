//! Tells which SA-MP a game folder has, and installs another one there.

use std::fs::{self, File};
use std::io::Read;
use std::path::{Path, PathBuf};

use log::info;

use crate::constants::*;
use crate::errors::*;
use crate::files::{matches, ClientFiles};
use crate::game;

pub struct Version {
    pub name: &'static str,
    md5: &'static str,
    /// Where its code starts. It is still the same in modified copies.
    entry_point: u32,
}

#[rustfmt::skip]
pub const VERSIONS: [Version; 7] = [
    Version { name: "0.3.7-R1", md5: "1d22eaa2605717ddf215f68e861de378", entry_point: 0x31df13 },
    Version { name: "0.3.7-R2", md5: "074241172174f9f2f93afce3261f97ad", entry_point: 0x3195dd },
    Version { name: "0.3.7-R3", md5: "61dfd96e0bb01e2fd8cd27e0df18e653", entry_point: 0xcc490 },
    Version { name: "0.3.7-R3-1", md5: "08cf4166d916e314ed3ee8cff2f13cca", entry_point: 0xcc4d0 },
    Version { name: "0.3.7-R4", md5: "7b3a5b379848eda9f9e26f633515a77d", entry_point: 0xcbcb0 },
    Version { name: "0.3.7-R5", md5: "5ba5f0be7af99dfd03fb39e88a970a2b", entry_point: 0xcbc90 },
    Version { name: "0.3.DL", md5: "449e4f985215ffb5bffadf23551c0d50", entry_point: 0xfdb60 },
];

/// Versions that can be installed, as indexes of `VERSIONS`. The R3 is the
/// R3-1: a fix of two days later, and the one that mods for "R3" expect.
pub const INSTALLABLE: [usize; 4] = [0, 3, 5, 6];

/// Files that SA-MP needs in the game folder. The ones marked as data belong
/// to the version; the rest are often customized.
const SHARED_FILES: [(&str, &str, bool); 14] = [
    ("bass.dll", "8f5b9b73d33e8c99202b5058cb6dce51", false),
    ("gtaweap3.ttf", "59cbae9fd42a9a4eea90af7f81e5e734", false),
    ("mouse.png", "337ddcbe53be7dd8032fb8f6fe1b607b", false),
    ("samp.saa", "833af65bc94eea6f8503900ef597ad51", true),
    ("sampaux3.ttf", "6a03a32076e76f6c1720cad6c6ea6915", false),
    ("sampgui.png", "1423c18dfa2064d967b397227960b93d", false),
    ("SAMP/blanktex.txd", "00dc42d499f5ca6059e4683fd761f032", true),
    ("SAMP/CUSTOM.ide", "d41d8cd98f00b204e9800998ecf8427e", true),
    ("SAMP/custom.img", "8fc7f2ec79402a952d5b896b710b3a41", true),
    ("SAMP/samaps.txd", "e0fdfd9fbe272baa9284e275fb426610", true),
    ("SAMP/SAMP.ide", "9fc8a6769f18d3daceabbbed8632c68e", true),
    ("SAMP/SAMP.img", "c85eb523407583f602a2f48df572081f", true),
    ("SAMP/SAMP.ipl", "f5fc70efa49b43fc48fc71e3c680b50e", true),
    ("SAMP/SAMPCOL.img", "eb690e98b644fa584be6917d48ee6cbc", true),
];

#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Installed {
    No,
    /// Index of `VERSIONS`.
    Original(usize),
    Modified(usize),
    Unknown,
}

pub fn installed(game_dir: &Path) -> Installed {
    let dll = game_dir.join(SAMP_DLL);
    if !dll.is_file() {
        return Installed::No;
    }
    let Some(entry_point) = entry_point(&dll) else { return Installed::Unknown };
    match VERSIONS.iter().position(|version| version.entry_point == entry_point) {
        Some(index) if matches(&dll, VERSIONS[index].md5) => Installed::Original(index),
        Some(index) => Installed::Modified(index),
        None => Installed::Unknown,
    }
}

/// From the header of an executable file.
pub fn entry_point(file: &Path) -> Option<u32> {
    let mut header = Vec::new();
    File::open(file).ok()?.take(4096).read_to_end(&mut header).ok()?;
    let read = |at: usize| {
        let bytes = header.get(at..at.checked_add(4)?)?;
        Some(u32::from_le_bytes(bytes.try_into().ok()?))
    };
    let pe = read(0x3c)? as usize;
    (header.starts_with(b"MZ") && read(pe)? == 0x4550).then(|| read(pe + 40))?
}

/// Leaves that version in the game folder, whatever it had before. Files that
/// are not from a known SA-MP are kept with another name.
pub fn install(
    version: &Version,
    game_dir: &Path,
    files: &ClientFiles,
    progress: &dyn Fn(f32),
) -> Result<()> {
    if !game::has_game(game_dir) {
        return Err(LauncherError::NotFound(GTA_SA_EXECUTABLE.to_string()));
    }
    let dll_name = format!("{}/{SAMP_DLL}", version.name);
    let mut needed = vec![(dll_name.clone(), version.md5)];
    needed.extend(SHARED_FILES.iter().map(|(name, md5, _)| (format!("shared/{name}"), *md5)));
    let source = files.samp_clients(&needed, progress)?;

    let previous = installed(game_dir);
    for (name, md5, is_data) in SHARED_FILES {
        let target = game_dir.join(name);
        let exists = target.exists();
        // Those of a known version are fine, or were changed on purpose.
        let is_fine =
            || !is_data || matches!(previous, Installed::Original(_)) || matches(&target, md5);
        if !exists || !is_fine() {
            replace(&source.join("shared").join(name), &target, exists)?;
        }
    }
    // The last one: until then, the folder still has the previous version.
    let dll = game_dir.join(SAMP_DLL);
    let keeps_copy = matches!(previous, Installed::Modified(_) | Installed::Unknown);
    replace(&source.join(dll_name), &dll, keeps_copy)?;
    info!("Installed SA-MP {} in {}", version.name, game_dir.display());
    Ok(())
}

/// samp.dll -> samp.dll.old, or .old2, .old3... if there is one already.
pub fn copy_name(file: &Path) -> PathBuf {
    let name = |i: u32| match i {
        1 => with_suffix(file, ".old"),
        i => with_suffix(file, &format!(".old{i}")),
    };
    (1..).map(name).find(|copy| !copy.exists()).unwrap_or_else(|| name(1))
}

pub fn with_suffix(file: &Path, suffix: &str) -> PathBuf {
    let mut name = file.as_os_str().to_owned();
    name.push(suffix);
    PathBuf::from(name)
}

/// The target is always complete: either the previous file or the new one.
fn replace(source: &Path, target: &Path, keeps_copy: bool) -> Result<()> {
    if let Some(parent) = target.parent() {
        fs::create_dir_all(parent)?;
    }
    let partial = with_suffix(target, ".new");
    let copy = keeps_copy.then(|| copy_name(target));
    let discard = || {
        let _ = fs::remove_file(&partial);
        if let Some(copy) = &copy {
            let _ = fs::remove_file(copy);
        }
    };
    let copied = fs::copy(source, &partial).and_then(|_| match &copy {
        Some(copy) => fs::copy(target, copy),
        None => Ok(0),
    });
    if let Err(error) = copied {
        discard();
        return Err(error.into());
    }
    if let Err(error) = fs::rename(&partial, target) {
        discard();
        // The folder can be written, so it is this file what is being used.
        return Err(LauncherError::InUse(format!("{}: {error}", target.display())));
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    fn folder(name: &str) -> PathBuf {
        let dir = std::env::temp_dir().join(format!("omp-launcher-{name}-{}", std::process::id()));
        let _ = fs::remove_dir_all(&dir);
        fs::create_dir_all(&dir).unwrap();
        dir
    }

    /// The start of an executable with that entry point.
    fn dll(entry_point: u32) -> Vec<u8> {
        let mut data = vec![0; 256];
        data[..2].copy_from_slice(b"MZ");
        data[0x3c] = 64;
        data[64..68].copy_from_slice(b"PE\0\0");
        data[104..108].copy_from_slice(&entry_point.to_le_bytes());
        data
    }

    #[test]
    fn tells_what_a_folder_has() {
        let dir = folder("detect");
        assert_eq!(installed(&dir), Installed::No);
        for (content, expected) in [
            (dll(0x31df13), Installed::Modified(0)),
            (dll(0x1234), Installed::Unknown),
            (b"MZ".to_vec(), Installed::Unknown),
            (Vec::new(), Installed::Unknown),
        ] {
            fs::write(dir.join(SAMP_DLL), content).unwrap();
            assert_eq!(installed(&dir), expected);
        }
        // A header that points out of the file.
        let mut broken = dll(1);
        broken[0x3c..0x40].fill(0xff);
        fs::write(dir.join(SAMP_DLL), broken).unwrap();
        assert_eq!(installed(&dir), Installed::Unknown);
        fs::remove_dir_all(dir).unwrap();
    }

    /// Uses the network: `cargo test -- --ignored`.
    #[test]
    #[ignore]
    fn installs_and_replaces_every_version() {
        let (root, game) = (folder("clients"), folder("game"));
        let files = ClientFiles::new(&root);
        let install = |index: usize| install(&VERSIONS[index], &game, &files, &|_| ());
        assert!(matches!(install(0), Err(LauncherError::NotFound(_))));

        fs::write(game.join(GTA_SA_EXECUTABLE), b"").unwrap();
        fs::write(game.join("mouse.png"), b"mine").unwrap();
        for index in INSTALLABLE {
            install(index).unwrap();
            assert_eq!(installed(&game), Installed::Original(index));
        }
        for (name, md5, _) in SHARED_FILES {
            assert!(name == "mouse.png" || matches(&game.join(name), md5), "{name}");
        }
        assert_eq!(fs::read(game.join("mouse.png")).unwrap(), b"mine");
        assert!(!game.join("samp.dll.old").exists());

        // The files of another SA-MP are replaced, but not lost.
        fs::write(game.join(SAMP_DLL), dll(0x1234)).unwrap();
        fs::write(game.join("samp.saa"), b"old data").unwrap();
        install(0).unwrap();
        assert_eq!(installed(&game), Installed::Original(0));
        assert_eq!(fs::read(game.join("samp.dll.old")).unwrap(), dll(0x1234));
        assert_eq!(fs::read(game.join("samp.saa.old")).unwrap(), b"old data");
        assert_eq!(fs::read(game.join("mouse.png")).unwrap(), b"mine");

        // While the game runs, its samp.dll cannot be replaced.
        use std::os::windows::fs::OpenOptionsExt;
        let used = fs::OpenOptions::new().read(true).share_mode(1).open(game.join(SAMP_DLL));
        assert!(matches!(install(3), Err(LauncherError::InUse(_))));
        drop(used);
        assert_eq!(installed(&game), Installed::Original(0));
        assert!(!game.join("samp.dll.new").exists());

        fs::remove_dir_all(root).unwrap();
        fs::remove_dir_all(game).unwrap();
    }
}
