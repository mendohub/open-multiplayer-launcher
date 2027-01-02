//! Turns off the in-game launcher of omp-client.dll (F9) and the page that it
//! adds to the pause menu: its option is in the settings of this launcher. Its
//! loading screen is fixed, or turned off too, and its messages are translated.
//!
//! The plugin is closed source, so a patched copy is made on this computer and
//! injected instead. The downloaded file is never modified, and only the exact
//! build the offsets below belong to is patched: with any other one the plugin
//! is used as is.

use std::fs;
use std::path::{Path, PathBuf};

use log::warn;

use crate::client_texts;
use crate::constants::*;
use crate::errors::*;
use crate::texts::Language;

// Must match the one in files.rs. The patches have to be reviewed
// whenever the pinned build changes.
const PATCHED_BUILD_MD5: &str = "dd705a6c2c9a668c0c0c7ab224e36dc0";
/// Folder of the patched copy, next to the original.
const PATCHED_DIR: &str = "patched";

struct Patch {
    offset: usize,
    original: &'static [u8],
    replacement: &'static [u8],
}

const PATCHES: &[Patch] = &[
    // Pause menu: the function that adds the entry of its settings looks for
    // the place of "back" in the Options page. It jumps to its end, which is
    // also where it goes when there is no such place.
    Patch { offset: 0x3eaa0, original: &[0x8d, 0x83], replacement: &[0xeb, 0x12] },
    // The launcher shown over the game with F9: its setup returns right away,
    // so the plugin neither hooks the keyboard nor captures the window.
    Patch { offset: 0x42070, original: &[0x55], replacement: &[0xc3] },
    // Loading screen: before drawing its images it calls the function of the
    // game that sets the depth of the 2D drawing (0x727350), as the one it
    // replaces does. Without it the depth is 0 and they are not visible, only
    // the loading bar. It goes where a check already done was repeated.
    Patch {
        offset: 0x462fc,
        original: &[0x75, 0x05, 0xe8, 0x7d, 0x8c, 0xff, 0xff],
        replacement: &[0xb8, 0x50, 0x73, 0x72, 0x00, 0xff, 0xd0],
    },
    // The signature no longer applies to the patched copy.
    Patch {
        offset: 0x1b0,
        original: &[0x00, 0x7e, 0x1e, 0x00, 0xf0, 0x28, 0x00, 0x00],
        replacement: &[0; 8],
    },
];

// The setup of the loading screen returns right away, so its images are not
// even read. The rest of skipping it is in game.rs.
const NO_LOADING_SCREEN: Patch = Patch { offset: 0x454d0, original: &[0x55], replacement: &[0xc3] };

const _: () = {
    let mut i = 0;
    while i < PATCHES.len() {
        assert!(PATCHES[i].original.len() == PATCHES[i].replacement.len());
        i += 1;
    }
};

/// Returns the plugin to inject: the patched copy, or the given file when it is
/// another build or the copy cannot be made.
pub fn prepare(omp_file: &str, skip_loading: bool, language: Language) -> PathBuf {
    let original = PathBuf::from(omp_file);
    match create_patched_copy(&original, skip_loading, language) {
        Ok(patched) => patched,
        Err(e) => {
            warn!("Using the original {}: {}", OMP_CLIENT_DLL, e);
            original
        }
    }
}

/// It is the copy that `prepare` makes, so it is the build that is known.
pub fn is_patched(dll: &Path) -> bool {
    dll.parent().is_some_and(|dir| dir.ends_with(PATCHED_DIR))
}

fn create_patched_copy(original: &Path, skip_loading: bool, language: Language) -> Result<PathBuf> {
    let mut data = fs::read(original)?;
    if format!("{:x}", md5::compute(&data)) != PATCHED_BUILD_MD5 {
        return Err(LauncherError::InvalidInput("its patches are for another build".to_string()));
    }
    apply_patches(&mut data, skip_loading)?;
    client_texts::translate_omp(&mut data, language);

    // The file name stays the same, as other modules look the plugin up by it.
    let dir = original.with_file_name(PATCHED_DIR);
    let patched = dir.join(OMP_CLIENT_DLL);

    // It cannot be overwritten while a running game uses it.
    if !matches!(fs::read(&patched), Ok(current) if current == data) {
        fs::create_dir_all(&dir)?;
        fs::write(&patched, &data)?;
    }
    Ok(patched)
}

fn apply_patches(data: &mut [u8], skip_loading: bool) -> Result<()> {
    let optional = skip_loading.then_some(&NO_LOADING_SCREEN);
    for patch in PATCHES.iter().chain(optional) {
        apply(data, patch.offset, patch.original, patch.replacement)?;
    }
    Ok(())
}

fn apply(data: &mut [u8], offset: usize, original: &[u8], replacement: &[u8]) -> Result<()> {
    let target = data
        .get_mut(offset..offset + original.len())
        .filter(|bytes| *bytes == original)
        .ok_or_else(|| {
        LauncherError::InvalidInput(format!("unexpected data at {offset:#x}"))
    })?;
    target.copy_from_slice(replacement);
    Ok(())
}
