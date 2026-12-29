//! Adjusts the pause menu that omp-client.dll adds to the game, and turns off
//! its in-game launcher (F9). Its loading screen is fixed too, or turned off.
//!
//! The plugin is closed source, so a patched copy is made on this computer and
//! injected instead. The downloaded file is never modified, and only the exact
//! build the offsets below belong to is patched: with any other one the plugin
//! is used as is.

use std::fs;
use std::path::{Path, PathBuf};

use log::warn;

use crate::constants::*;
use crate::errors::*;
use crate::texts::Language;

// Must match the one in files.rs. The patches have to be reviewed
// whenever the pinned build changes.
const PATCHED_BUILD_MD5: &str = "dd705a6c2c9a668c0c0c7ab224e36dc0";

struct Patch {
    offset: usize,
    original: &'static [u8],
    replacement: &'static [u8],
}

const PATCHES: &[Patch] = &[
    // Settings page: its parent is now the pause menu (42) instead of Options.
    Patch { offset: 0x3e9e4, original: &[0x21], replacement: &[0x2a] },
    // Where the settings entry goes, see SETTINGS_ENTRY_CODE.
    Patch {
        offset: 0x3eaa0,
        original: &ORIGINAL_SETTINGS_ENTRY_CODE,
        replacement: &SETTINGS_ENTRY_CODE,
    },
    // Settings list: keep the first of its two entries, dropping "sun enabled".
    Patch {
        offset: 0x5591e,
        original: &[0x40, 0xff, 0xff, 0xff],
        replacement: &[0x00, 0xff, 0xff, 0xff],
    },
    // The remaining entry: its text and the length of it.
    Patch { offset: 0x15030c, original: b"discord status\0", replacement: b"Discord RPC\0\0\0\0" },
    Patch { offset: 0x55803, original: &[0x0e], replacement: &[0x0b] },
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

// The name of the settings entry, with all the space it has. It depends on the
// language, see Language::omp_settings.
const SETTINGS_NAME_OFFSET: usize = 0x14ef84;
const ORIGINAL_SETTINGS_NAME: [u8; 20] = *b"open.mp settings\0\0\0\0";

// A text or a patch that does not fit has to be shortened to compile.
const _: () = {
    let mut i = 0;
    while i < PATCHES.len() {
        assert!(PATCHES[i].original.len() == PATCHES[i].replacement.len());
        i += 1;
    }
    let mut i = 0;
    while i < Language::ALL.len() {
        let name = Language::ALL[i].omp_settings();
        // It ends in zero, and the letters with accents are others in the game.
        assert!(name.len() < ORIGINAL_SETTINGS_NAME.len() && name.is_ascii());
        i += 1;
    }
};

// Inserts the entry before "back" in the Options page.
#[rustfmt::skip]
const ORIGINAL_SETTINGS_ENTRY_CODE: [u8; 128] = [
    0x8d, 0x83, 0x2c, 0x1d, 0x00, 0x00, 0x80, 0x38, 0x02, 0x74, 0x1a, 0x42, 0x83, 0xc0, 0x12, 0x83,
    0xfa, 0x0b, 0x72, 0xf2, 0x5f, 0x5e, 0x5b, 0x8b, 0x4d, 0xfc, 0x33, 0xcd, 0xe8, 0x66, 0x81, 0x07,
    0x00, 0x8b, 0xe5, 0x5d, 0xc3, 0x8d, 0x0c, 0xd5, 0x91, 0x0e, 0x00, 0x00, 0x03, 0xca, 0x0f, 0x10,
    0x44, 0x4b, 0x0a, 0x66, 0x8b, 0x44, 0x4b, 0x1a, 0x8d, 0x0c, 0x4b, 0x5f, 0x0f, 0x11, 0x41, 0x1c,
    0x66, 0x89, 0x41, 0x2c, 0x0f, 0x57, 0xc0, 0x0f, 0x11, 0x41, 0x0a, 0x66, 0xc7, 0x41, 0x1a, 0x00,
    0x00, 0xc7, 0x41, 0x0b, 0x4f, 0x4d, 0x50, 0x5f, 0xc7, 0x41, 0x0f, 0x4f, 0x50, 0x54, 0x00, 0xc6,
    0x41, 0x0a, 0x05, 0x66, 0xc7, 0x41, 0x13, 0x0b, 0x7e, 0xc6, 0x41, 0x1a, 0x03, 0x8b, 0x4d, 0xfc,
    0x88, 0x56, 0x09, 0x33, 0xcd, 0x5e, 0x5b, 0xe8, 0x0b, 0x81, 0x07, 0x00, 0x8b, 0xe5, 0x5d, 0xc3,
];

// Inserts the entry below "Options" in the pause menu. ebx is the game's menu
// table (226 bytes per page, 12 entries of 18 bytes from byte 10) and esi the
// settings page:
//
//   for each entry of page 41: if its name starts with "FEP_OP":
//     settings page: selected row when going back = the new entry
//     quit page (35): selected row when going back += 1
//     move that entry and the next ones down, which also duplicates it
//     duplicate: name = "OMP_OPT", target page = 126
//     duplicate and next entry: position = 0, as SA-MP gives these entries fixed
//     ones; the game then places each of them below the previous one
#[rustfmt::skip]
const SETTINGS_ENTRY_CODE: [u8; 128] = [
    0x8d, 0xbb, 0x3c, 0x24, 0x00, 0x00, 0x31, 0xd2, 0xeb, 0x1b, 0xcc, 0xcc, 0xcc, 0xcc, 0xcc, 0xcc,
    0xcc, 0xcc, 0xcc, 0xcc, 0x5f, 0x5e, 0x5b, 0x8b, 0x4d, 0xfc, 0x33, 0xcd, 0xe8, 0x66, 0x81, 0x07,
    0x00, 0x8b, 0xe5, 0x5d, 0xc3, 0x81, 0x7f, 0x01, 0x46, 0x45, 0x50, 0x5f, 0x75, 0x08, 0x66, 0x81,
    0x7f, 0x05, 0x4f, 0x50, 0x74, 0x0b, 0x83, 0xc7, 0x12, 0x42, 0x83, 0xfa, 0x0b, 0x72, 0xe6, 0xeb,
    0xd3, 0x42, 0x88, 0x56, 0x09, 0xfe, 0x83, 0xef, 0x1e, 0x00, 0x00, 0x8d, 0xb3, 0x01, 0x25, 0x00,
    0x00, 0x89, 0xf8, 0x8d, 0x7e, 0x12, 0x89, 0xf1, 0x29, 0xc1, 0x41, 0xfd, 0xf3, 0xa4, 0xfc, 0xc7,
    0x40, 0x13, 0x4f, 0x4d, 0x50, 0x5f, 0xc7, 0x40, 0x17, 0x4f, 0x50, 0x54, 0x00, 0xc6, 0x40, 0x1c,
    0x7e, 0x89, 0x48, 0x1e, 0x89, 0x48, 0x30, 0xeb, 0x9b, 0xcc, 0xcc, 0xcc, 0xcc, 0xcc, 0xcc, 0xcc,
];

/// Returns the plugin to inject: the patched copy, or the given file when it is
/// another build or the copy cannot be made.
pub fn prepare(omp_file: &str, language: Language, skip_loading: bool) -> PathBuf {
    let original = PathBuf::from(omp_file);
    match create_patched_copy(&original, language, skip_loading) {
        Ok(patched) => patched,
        Err(e) => {
            warn!("Using the original {}: {}", OMP_CLIENT_DLL, e);
            original
        }
    }
}

fn create_patched_copy(original: &Path, language: Language, skip_loading: bool) -> Result<PathBuf> {
    let mut data = fs::read(original)?;
    if format!("{:x}", md5::compute(&data)) != PATCHED_BUILD_MD5 {
        return Err(LauncherError::InvalidInput("its patches are for another build".to_string()));
    }
    apply_patches(&mut data, language, skip_loading)?;

    // The file name stays the same, as other modules look the plugin up by it.
    let dir = original.with_file_name("patched");
    let patched = dir.join(OMP_CLIENT_DLL);

    // It cannot be overwritten while a running game uses it.
    if !matches!(fs::read(&patched), Ok(current) if current == data) {
        fs::create_dir_all(&dir)?;
        fs::write(&patched, &data)?;
    }
    Ok(patched)
}

fn apply_patches(data: &mut [u8], language: Language, skip_loading: bool) -> Result<()> {
    let optional = skip_loading.then_some(&NO_LOADING_SCREEN);
    for patch in PATCHES.iter().chain(optional) {
        apply(data, patch.offset, patch.original, patch.replacement)?;
    }
    let mut name = [0; ORIGINAL_SETTINGS_NAME.len()];
    let text = language.omp_settings().as_bytes();
    name[..text.len()].copy_from_slice(text);
    apply(data, SETTINGS_NAME_OFFSET, &ORIGINAL_SETTINGS_NAME, &name)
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
