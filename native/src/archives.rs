//! The compressed files that the user has are .zip, .7z or .rar. Everything
//! else in the launcher only knows about .zip, so the other two are turned into
//! one, without deciding here whether what they have is allowed.

use std::cell::{Cell, RefCell};
use std::fs::{self, File};
use std::io::{ErrorKind, Read, Write};
use std::path::{Path, PathBuf};
use std::rc::Rc;

use log::{info, warn};
use zip::write::SimpleFileOptions;
use zip::{CompressionMethod, ZipWriter};

use crate::errors::*;

use crate::packages::{MAX_FILES, MAX_SIZE};
use crate::text;

/// For the file picker.
pub const EXTENSIONS: [&str; 3] = ["zip", "7z", "rar"];

/// The names of the files cannot be trusted: a .rar called .7z is common.
const SEVEN_ZIP: &[u8] = b"7z\xBC\xAF\x27\x1C";
const RAR: &[u8] = b"Rar!\x1A\x07";

/// What the file asks for to be extracted. A process of 32 bits has little.
const MAX_MEMORY: usize = 256 * 1024 * 1024;

const CONVERTED_NAME: &str = "own.zip";

/// A .zip: the one of the user, or one made from another kind of file, which is
/// deleted when it is not needed anymore.
#[derive(Debug)]
pub struct Archive {
    zip: PathBuf,
    is_converted: bool,
}

impl Archive {
    pub fn zip(&self) -> &Path {
        &self.zip
    }
}

impl Drop for Archive {
    fn drop(&mut self) {
        if self.is_converted {
            if let Err(error) = fs::remove_file(&self.zip) {
                warn!("Could not delete {}: {error}", self.zip.display());
            }
        }
    }
}

/// `dir` is for the .zip, if it has to be made. Only one of them at a time.
pub fn open(file: &Path, dir: &Path) -> Result<Archive> {
    let mut start = Vec::new();
    File::open(file)?.take(8).read_to_end(&mut start)?;
    let convert = if start.starts_with(SEVEN_ZIP) {
        from_7z
    } else if start.starts_with(RAR) {
        from_rar
    } else {
        return Ok(Archive { zip: file.to_path_buf(), is_converted: false });
    };
    fs::create_dir_all(dir)?;
    let zip = dir.join(CONVERTED_NAME);
    let content = File::create(&zip)?;
    // From here on it is deleted, also when something fails: after the writer.
    let archive = Archive { zip, is_converted: true };
    let writer = Writer::new(content);
    convert(file, &writer)?;
    writer.finish()?;
    info!("{} files were taken from a file that is not a .zip", writer.files.get());
    Ok(archive)
}

fn invalid(error: impl std::fmt::Display) -> LauncherError {
    LauncherError::InvalidInput(error.to_string())
}

/// Empty once it is finished.
type SharedZip = Rc<RefCell<Option<ZipWriter<File>>>>;

/// The .zip being made, with the limits that it would have to respect later.
struct Writer {
    zip: SharedZip,
    files: Cell<usize>,
    /// How much can still be written.
    left: Rc<Cell<u64>>,
}

/// One of its files. It does not hold the .zip between two writes.
struct Entry {
    zip: SharedZip,
    left: Rc<Cell<u64>>,
}

impl Writer {
    fn new(file: File) -> Self {
        Self {
            zip: Rc::new(RefCell::new(Some(ZipWriter::new(file)))),
            files: Cell::new(0),
            left: Rc::new(Cell::new(MAX_SIZE)),
        }
    }

    /// It fails with a name that is already there.
    fn start(&self, name: &str) -> std::io::Result<Entry> {
        self.files.set(self.files.get() + 1);
        if self.files.get() > MAX_FILES {
            return Err(std::io::Error::other("too many files"));
        }
        // It only lasts until it is installed: compressing it again is a waste.
        let options = SimpleFileOptions::default()
            .compression_method(CompressionMethod::Stored)
            .large_file(true);
        let mut zip = self.zip.borrow_mut();
        zip.as_mut().ok_or(ErrorKind::BrokenPipe)?.start_file(name.replace('\\', "/"), options)?;
        Ok(Entry { zip: self.zip.clone(), left: self.left.clone() })
    }

    fn finish(&self) -> Result<()> {
        match self.zip.borrow_mut().take() {
            Some(zip) => zip.finish().map(drop).map_err(invalid),
            None => Ok(()),
        }
    }
}

impl Write for Entry {
    fn write(&mut self, data: &[u8]) -> std::io::Result<usize> {
        let left = self.left.get().checked_sub(data.len() as u64);
        self.left.set(left.ok_or_else(|| std::io::Error::other("it is too big"))?);
        self.zip.borrow_mut().as_mut().ok_or(ErrorKind::BrokenPipe)?.write_all(data)?;
        Ok(data.len())
    }

    fn flush(&mut self) -> std::io::Result<()> {
        Ok(())
    }
}

fn from_7z(file: &Path, writer: &Writer) -> Result<()> {
    let password = sevenz_rust2::Password::empty();
    let source = File::open(file)?;
    let mut archive =
        sevenz_rust2::ArchiveReader::new_with_memory_limit(source, password, MAX_MEMORY / 1024)
            .map_err(invalid)?;
    archive
        .for_each_entries(|entry, content| {
            if !entry.is_directory() && !entry.is_anti_item() {
                std::io::copy(content, &mut writer.start(entry.name())?)?;
            }
            Ok(true)
        })
        .map_err(invalid)
}

fn from_rar(file: &Path, writer: &Writer) -> Result<()> {
    let archive = rars::ArchiveReader::read_path(file).map_err(invalid)?;
    if archive.is_volume() {
        return Err(invalid("it is only a part of the whole"));
    }
    let options = rars::ArchiveReadOptions::new()
        .with_max_rar50_dictionary_bytes(MAX_MEMORY as u64)
        .with_max_total_output_bytes(MAX_SIZE)
        .with_threads(1);
    // It leaves out the links.
    let extracted = archive.extract_to_with_options(options, |entry| {
        if entry.is_directory {
            return Ok(Box::new(std::io::sink()));
        }
        // The old ones have the encoding of the computer of their author.
        let name = text::decode(&entry.name, "");
        Ok(Box::new(writer.start(&name)?))
    });
    extracted.map_err(invalid)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::packages;

    #[test]
    fn reads_every_kind_of_file() {
        let dir = std::env::temp_dir().join(format!("omp-archives-{}", std::process::id()));
        fs::create_dir_all(&dir).unwrap();
        let samples: [(&str, &[u8]); 3] = [
            ("lzma.7z", include_bytes!("../tests/archives/lzma.7z")),
            ("ppmd.7z", include_bytes!("../tests/archives/ppmd.7z")),
            // With what it has inside is enough to know what it is.
            ("solid.7z", include_bytes!("../tests/archives/solid.rar")),
        ];
        for (name, content) in samples {
            let file = dir.join(name);
            fs::write(&file, content).unwrap();
            let archive = open(&file, &dir).unwrap();
            let mut names = packages::names(archive.zip()).unwrap();
            names.sort();
            assert_eq!(names, ["Mod/cleo/a.cs", "Mod/ñandú.txt"], "{name}");
            let mut zip = zip::ZipArchive::new(File::open(archive.zip()).unwrap()).unwrap();
            let mut script = String::new();
            zip.by_name("Mod/cleo/a.cs").unwrap().read_to_string(&mut script).unwrap();
            assert_eq!(script, "script ".repeat(50), "{name}");
            drop((zip, archive));
            assert!(!dir.join(CONVERTED_NAME).exists() && file.exists());

            // Nothing is left from one that is damaged.
            fs::write(&file, &content[..content.len() - 30]).unwrap();
            assert!(open(&file, &dir).is_err(), "{name}");
            assert!(!dir.join(CONVERTED_NAME).exists());
        }
        for content in [
            &include_bytes!("../tests/archives/password.rar")[..],
            include_bytes!("../tests/archives/password.7z"),
            include_bytes!("../tests/archives/volume.part1.rar"),
        ] {
            fs::write(dir.join("a"), content).unwrap();
            assert!(open(&dir.join("a"), &dir).is_err());
        }
        // The .zip is used as it is.
        fs::write(dir.join("b.zip"), "PK").unwrap();
        drop(open(&dir.join("b.zip"), &dir).unwrap());
        assert!(dir.join("b.zip").exists());
        fs::remove_dir_all(dir).unwrap();
    }

    #[test]
    fn stops_at_the_limit() {
        let file = std::env::temp_dir().join(format!("omp-limit-{}.zip", std::process::id()));
        let writer = Writer::new(File::create(&file).unwrap());
        writer.left.set(5);
        let mut entry = writer.start("a").unwrap();
        entry.write_all(b"1234").unwrap();
        assert!(entry.write_all(b"56").is_err());
        assert!(writer.start("a").is_err());
        writer.files.set(MAX_FILES);
        assert!(writer.start("b").is_err());
        drop((entry, writer));
        fs::remove_file(file).unwrap();
    }
}
