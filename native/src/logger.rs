//! What the launcher does at each moment, written in a file next to it, to
//! find out later why something failed. It is made to be shared: it never has
//! passwords, nicknames, or the name of the user of Windows.

use std::fs::{self, File, OpenOptions};
use std::io::Write;
use std::path::{Path, PathBuf};
use std::sync::{Mutex, MutexGuard};
use std::time::{SystemTime, UNIX_EPOCH};

use log::{error, Level, LevelFilter, Log, Metadata, Record};
use windows_sys::Win32::Foundation::{FILETIME, SYSTEMTIME};
use windows_sys::Win32::System::SystemInformation::GetLocalTime;
use windows_sys::Win32::System::Time::{FileTimeToSystemTime, SystemTimeToTzSpecificLocalTime};

pub const FILE_NAME: &str = "omp-launcher.log";
/// What the log had when it became too big.
const PREVIOUS_NAME: &str = "omp-launcher.old.log";
/// With the previous one, there is never more than a megabyte.
const MAX_SIZE: u64 = 512 * 1024;

struct Logger(Mutex<Option<Output>>);

struct Output {
    dir: PathBuf,
    file: File,
    size: u64,
}

static LOGGER: Logger = Logger(Mutex::new(None));

/// Adds to what is already there. Without a place to write, there is no log.
pub fn start(dir: &Path) {
    *LOGGER.output() = Output::open(dir);
    // The libraries only tell what is wrong: see `enabled`.
    if log::set_logger(&LOGGER).is_ok() {
        log::set_max_level(LevelFilter::Info);
    }
    std::panic::set_hook(Box::new(|panic| {
        let thread = std::thread::current();
        error!("The launcher failed in {}: {panic}", thread.name().unwrap_or("a thread"));
    }));
}

pub fn remove(dir: &Path) {
    // Any of them may not exist.
    let _ = fs::remove_file(dir.join(FILE_NAME));
    let _ = fs::remove_file(dir.join(PREVIOUS_NAME));
}

/// Forgets everything written until now, and goes on in the same file.
pub fn clear(dir: &Path) {
    let _ = fs::remove_file(dir.join(PREVIOUS_NAME));
    if let Some(output) = &mut *LOGGER.output() {
        // `output` can only add to its end.
        if fs::write(dir.join(FILE_NAME), b"").is_ok() {
            output.size = 0;
        }
    }
}

/// The end of the log.
pub fn last_lines(dir: &Path, count: usize) -> String {
    let content = fs::read(dir.join(FILE_NAME)).unwrap_or_default();
    let content = String::from_utf8_lossy(&content);
    let lines: Vec<_> = content.lines().collect();
    lines[lines.len().saturating_sub(count)..].join("\n")
}

/// Date and time of this computer.
pub fn now() -> String {
    write_time(&local_time())
}

/// When something happened, in the time of this computer.
pub fn date_of(time: SystemTime) -> String {
    // From 1601, in tenths of a microsecond.
    let since_1970 = time.duration_since(UNIX_EPOCH).unwrap_or_default();
    let time = since_1970.as_nanos() as u64 / 100 + 116_444_736_000_000_000;
    let time = FILETIME { dwLowDateTime: time as u32, dwHighDateTime: (time >> 32) as u32 };
    // SAFETY: they only have numbers, and the functions only read and write
    // them. Without a time zone, it uses the one of the computer.
    let local = unsafe {
        let (mut universal, mut local) = (std::mem::zeroed(), std::mem::zeroed());
        FileTimeToSystemTime(&time, &mut universal);
        SystemTimeToTzSpecificLocalTime(std::ptr::null(), &universal, &mut local);
        local
    };
    write_time(&local)
}

fn write_time(time: &SYSTEMTIME) -> String {
    format!(
        "{:04}-{:02}-{:02} {:02}:{:02}:{:02}",
        time.wYear, time.wMonth, time.wDay, time.wHour, time.wMinute, time.wSecond
    )
}

fn local_time() -> SYSTEMTIME {
    // SAFETY: it only has numbers, and the function only writes them.
    unsafe {
        let mut time = std::mem::zeroed();
        GetLocalTime(&mut time);
        time
    }
}

impl Output {
    fn open(dir: &Path) -> Option<Self> {
        let path = dir.join(FILE_NAME);
        let file = OpenOptions::new().create(true).append(true).open(path).ok()?;
        let size = file.metadata().map_or(0, |file| file.len());
        Some(Self { dir: dir.to_owned(), file, size })
    }

    fn write(&mut self, line: &str) {
        if self.size > MAX_SIZE {
            let _ = fs::rename(self.dir.join(FILE_NAME), self.dir.join(PREVIOUS_NAME));
            // If it is still there, the next lines go on in it.
            if let Some(new) = Self::open(&self.dir) {
                *self = new;
            }
            self.size = 0;
        }
        if self.file.write_all(line.as_bytes()).is_ok() {
            self.size += line.len() as u64;
        }
    }
}

impl Logger {
    fn output(&self) -> MutexGuard<'_, Option<Output>> {
        self.0.lock().unwrap_or_else(|error| error.into_inner())
    }
}

impl Log for Logger {
    fn enabled(&self, metadata: &Metadata) -> bool {
        let is_own = metadata.target().starts_with(env!("CARGO_CRATE_NAME"));
        metadata.level() <= if is_own { Level::Info } else { Level::Warn }
    }

    fn log(&self, record: &Record) {
        if !self.enabled(record.metadata()) {
            return;
        }
        let module = record.target().rsplit("::").next().unwrap_or_default();
        let module = if module == env!("CARGO_CRATE_NAME") { "main" } else { module };
        // Nothing that comes from outside can look like another line.
        let text = record.args().to_string().replace('\r', "").replace('\n', "\n        ");
        let time = local_time();
        let line = format!(
            "{}.{:03} {:<5} {module}: {}\r\n",
            write_time(&time),
            time.wMilliseconds,
            record.level(),
            without_user(&text)
        );
        if let Some(output) = &mut *self.output() {
            output.write(&line);
        }
    }

    fn flush(&self) {}
}

/// The name of the user of Windows is in the path of most of their folders.
pub fn without_user(text: &str) -> String {
    const FOLDER: &str = "users";
    let is_separator = |c: char| c == '\\' || c == '/';
    // Changing the case of only these letters keeps every position.
    let lowercase = text.to_ascii_lowercase();
    let (mut clean, mut done) = (String::new(), 0);
    for (found, _) in lowercase.match_indices(FOLDER) {
        let end = found + FOLDER.len();
        if found < done || !text[..found].ends_with(is_separator) {
            continue;
        }
        let name = text[end..].trim_start_matches(is_separator);
        if name.len() == text.len() - end {
            continue;
        }
        let start = text.len() - name.len();
        let ends = |c: char| is_separator(c) || "\"':;,<>|\n".contains(c);
        clean.push_str(&text[done..start]);
        clean.push_str("***");
        done = start + name.find(ends).unwrap_or(name.len());
    }
    clean + &text[done..]
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn dates_are_in_local_time() {
        // Both clocks have the same time zone, whatever it is.
        let (before, date, after) = (now(), date_of(SystemTime::now()), now());
        assert!(before <= date && date <= after, "{before} {date} {after}");
    }

    #[test]
    fn hides_the_name_of_the_user() {
        for (text, expected) in [
            (r"In C:\Users\Carl J\GTA (1)", r"In C:\Users\***\GTA (1)"),
            (r#""C:\\users\\Carl\\a" "D:/Users/ñu/b""#, r#""C:\\users\\***\\a" "D:/Users/***/b""#),
            (r"C:\Users\Carl: denied", r"C:\Users\***: denied"),
            (r"C:\Users\Carl", r"C:\Users\***"),
            // Not that folder.
            (r"D:\Games\users.txt has 3 users", r"D:\Games\users.txt has 3 users"),
            ("users/ñ", "users/ñ"),
            ("", ""),
        ] {
            assert_eq!(without_user(text), expected);
        }
    }

    #[test]
    fn starts_another_file_when_it_is_too_big() {
        let dir = std::env::temp_dir().join(format!("omp-launcher-log-{}", std::process::id()));
        fs::create_dir_all(&dir).unwrap();
        fs::write(dir.join(FILE_NAME), "before\r\n").unwrap();
        let mut output = Output::open(&dir).unwrap();
        output.write("after\r\n");
        assert_eq!(last_lines(&dir, 5), "before\nafter");
        assert_eq!(last_lines(&dir, 1), "after");
        output.size = MAX_SIZE + 1;
        output.write("new\r\n");
        assert_eq!(last_lines(&dir, 5), "new");
        assert!(fs::read_to_string(dir.join(PREVIOUS_NAME)).unwrap().contains("after"));
        // As `clear` does while it is open.
        fs::write(dir.join(FILE_NAME), b"").unwrap();
        output.write("again\r\n");
        assert_eq!(fs::read(dir.join(FILE_NAME)).unwrap(), b"again\r\n");
        drop(output);
        remove(&dir);
        fs::remove_dir(dir).unwrap();
    }
}
