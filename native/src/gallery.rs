//! The screenshots of the game and the chats of each time that it was played.

use std::fs;
use std::os::windows::ffi::OsStrExt;
use std::path::{Path, PathBuf};
use std::rc::Rc;
use std::sync::atomic::{AtomicU32, Ordering};
use std::thread::JoinHandle;
use std::time::{Duration, SystemTime};

use log::{info, warn};
use slint::{ComponentHandle, Image, Model, ModelRc, SharedString, VecModel};
use windows_sys::Win32::UI::Shell::{
    SHFileOperationW, SHQueryRecycleBinW, FOF_ALLOWUNDO, FOF_NOCONFIRMATION, FOF_NOERRORUI,
    FOF_SILENT, FOF_WANTNUKEWARNING, FO_DELETE, SHFILEOPSTRUCTW, SHQUERYRBINFO,
};

use crate::{
    diagnosis, icons, logger, text, user_files, with_ui, App, Chat, Dialog, MainWindow, Notice,
    Shot, Ui,
};

/// In a page of the window.
const SHOTS: usize = 12;
/// Like the one of `ShotCard`.
const RADIUS: f32 = 5.0;
const SEARCH_DELAY: Duration = Duration::from_millis(250);
/// A longer chat only shows its end.
const MAX_CHAT_SIZE: usize = 4 * 1024 * 1024;

/// SA-MP writes this one again each time that the game opens.
const LAST_CHAT: &str = "chatlog.txt";
/// Some plugins keep the previous ones here.
const PREVIOUS_CHATS: &str = "chatlog";
/// In the folder of the launcher, only if the user wants them.
const SAVED_CHATS: &str = "omp-launcher-chats";

/// Only what was asked for the last time is shown.
static SHOTS_REQUEST: AtomicU32 = AtomicU32::new(0);
static CHATS_REQUEST: AtomicU32 = AtomicU32::new(0);

#[derive(Default)]
pub struct Gallery {
    shots: Vec<PathBuf>,
    /// The ones of the page in the window.
    shown: Vec<PathBuf>,
    page: usize,
    /// In pixels of the screen.
    shot_size: (u32, u32),
    chats: Vec<Found>,
    query: String,
    /// The one to choose when the list is read again.
    next_chat: usize,
    /// What the user is being asked about.
    to_delete: Vec<PathBuf>,
}

/// A chat with something of what is being looked for.
#[derive(Clone, PartialEq, Debug)]
struct Found {
    file: PathBuf,
    modified: SystemTime,
    is_last: bool,
    matches: usize,
}

/// The files with one of those extensions, the last one first.
fn list(dir: &Path, extensions: &[&str]) -> Vec<(PathBuf, SystemTime)> {
    let Ok(entries) = fs::read_dir(dir) else { return Vec::new() };
    let files = entries.flatten().map(|entry| entry.path()).filter(|path| {
        let extension = path.extension().unwrap_or_default().to_string_lossy().to_lowercase();
        extensions.contains(&extension.as_str())
    });
    let mut files: Vec<_> = files
        .filter_map(|path| {
            let found = fs::metadata(&path).ok().filter(|found| found.is_file())?;
            Some((path, found.modified().ok()?))
        })
        .collect();
    files.sort_by(|a, b| b.1.cmp(&a.1).then_with(|| b.0.cmp(&a.0)));
    files
}

fn chat_files(samp_dir: &Path, launcher_dir: &Path) -> Vec<Found> {
    let found = |is_last| move |(file, modified)| Found { file, modified, is_last, matches: 0 };
    let last = samp_dir.join(LAST_CHAT);
    let last = fs::metadata(&last).and_then(|file| file.modified()).ok().map(|time| (last, time));
    let mut previous = list(&samp_dir.join(PREVIOUS_CHATS), &["txt"]);
    previous.extend(list(&launcher_dir.join(SAVED_CHATS), &["txt"]));
    previous.sort_by(|a, b| b.1.cmp(&a.1));
    last.into_iter().map(found(true)).chain(previous.into_iter().map(found(false))).collect()
}

/// Its lines, without the colors.
fn read_chat(file: &Path) -> Vec<String> {
    let content = fs::read(file).unwrap_or_else(|error| {
        warn!("Could not read {}: {error}", file.display());
        Vec::new()
    });
    let content = &content[content.len().saturating_sub(MAX_CHAT_SIZE)..];
    let text = text::decode(content, "");
    text.lines().map(clean_line).filter(|line| !line.is_empty()).collect()
}

/// The colors are written like `{FF0000}`.
fn clean_line(line: &str) -> String {
    let mut clean = String::with_capacity(line.len());
    let mut rest = line;
    while let Some(start) = rest.find('{') {
        clean.push_str(&rest[..start]);
        rest = &rest[start..];
        let is_color = rest
            .as_bytes()
            .get(..8)
            .is_some_and(|color| color[7] == b'}' && color[1..7].iter().all(u8::is_ascii_hexdigit));
        let (skipped, next) = rest.split_at(if is_color { 8 } else { 1 });
        if !is_color {
            clean.push_str(skipped);
        }
        rest = next;
    }
    clean.push_str(rest);
    clean.retain(|c| !c.is_control());
    clean.trim_end().to_string()
}

fn has(line: &str, query: &str) -> bool {
    line.to_lowercase().contains(query)
}

/// Keeps the chat of the game that was just closed, before the next one
/// replaces it.
fn save_chat(samp_dir: &Path, launcher_dir: &Path, started: SystemTime) -> std::io::Result<()> {
    let last = samp_dir.join(LAST_CHAT);
    let found = fs::metadata(&last)?;
    // Not the one of another time.
    if found.len() == 0 || found.modified()? < started {
        return Ok(());
    }
    let dir = launcher_dir.join(SAVED_CHATS);
    fs::create_dir_all(&dir)?;
    let name = logger::now().replace(':', "-");
    fs::copy(last, dir.join(format!("{name}.txt")))?;
    info!("The chat was saved in {}", dir.display());
    Ok(())
}

/// The paths as Windows wants them: each one ends in zero, and so does the list.
fn path_list(files: &[PathBuf]) -> Vec<u16> {
    let paths = files.iter().flat_map(|file| file.as_os_str().encode_wide().chain(Some(0)));
    paths.chain(Some(0)).collect()
}

/// How many things there are in the recycle bin of every disk.
fn recycled_count() -> i64 {
    let mut bin =
        SHQUERYRBINFO { cbSize: size_of::<SHQUERYRBINFO>() as u32, i64Size: 0, i64NumItems: 0 };
    // SAFETY: it has its size, and outlives the call.
    unsafe { SHQueryRecycleBinW(std::ptr::null(), &mut bin) };
    bin.i64NumItems
}

#[derive(PartialEq)]
enum Deleted {
    Recycled,
    /// The recycle bin is turned off, or they do not fit in it.
    Forever,
    NotAll,
}

/// Takes them to the recycle bin. When that is not possible, Windows asks the
/// user before deleting them forever.
fn recycle(files: &[PathBuf]) -> Deleted {
    let files: Vec<_> = files.iter().filter(|file| file.is_file()).cloned().collect();
    if files.is_empty() {
        return Deleted::Forever;
    }
    let paths = path_list(&files);
    let flags =
        FOF_ALLOWUNDO | FOF_NOCONFIRMATION | FOF_NOERRORUI | FOF_SILENT | FOF_WANTNUKEWARNING;
    let mut operation = SHFILEOPSTRUCTW {
        hwnd: std::ptr::null_mut(),
        wFunc: FO_DELETE,
        pFrom: paths.as_ptr(),
        pTo: std::ptr::null(),
        fFlags: flags as u16,
        fAnyOperationsAborted: 0,
        hNameMappings: std::ptr::null_mut(),
        lpszProgressTitle: std::ptr::null(),
    };
    let before = recycled_count();
    // SAFETY: the list has the two zeros that end it, and outlives the call.
    let code = unsafe { SHFileOperationW(&mut operation) };
    let left = files.iter().filter(|file| file.exists()).count();
    let is_recycled = recycled_count() > before;
    info!("Deleted {} files of the gallery, to the recycle bin: {is_recycled}", files.len() - left);
    if left > 0 {
        warn!("{left} files of the gallery were not deleted: {code:#x}");
        return Deleted::NotAll;
    }
    if is_recycled {
        Deleted::Recycled
    } else {
        Deleted::Forever
    }
}

pub fn connect(window: &MainWindow, ui: &Rc<Ui>) {
    let handler = ui.clone();
    window.on_open_gallery(move || handler.open_gallery());
    let handler = ui.clone();
    window.on_close_gallery(move || handler.close_gallery());
    let handler = ui.clone();
    window.on_shots_resized(move |width, height| {
        let Some(window) = handler.window.upgrade() else { return };
        let scale = window.window().scale_factor();
        let pixels = |size: f32| (size * scale).round().max(0.0) as u32;
        handler.state.borrow_mut().gallery.shot_size = (pixels(width), pixels(height));
        handler.load_shots();
    });
    let handler = ui.clone();
    window.on_turn_shots(move |pages| {
        {
            let gallery = &mut handler.state.borrow_mut().gallery;
            let last = gallery.shots.len().saturating_sub(1) / SHOTS;
            gallery.page = gallery.page.saturating_add_signed(pages as isize).min(last);
        }
        handler.load_shots();
    });
    let handler = ui.clone();
    window.on_open_shot(move |index| {
        let gallery = &handler.state.borrow().gallery;
        if let Some(file) = gallery.shots.get(gallery.page * SHOTS + index as usize) {
            diagnosis::open(file);
        }
    });
    window.on_open_samp_folder(|shots| {
        let Some(dir) = user_files::samp_dir() else { return };
        let screens = dir.join("screens");
        diagnosis::open(if shots && screens.is_dir() { &screens } else { &dir });
    });
    let handler = ui.clone();
    window.on_search_chats(move |query| {
        handler.state.borrow_mut().gallery.query = query.trim().to_lowercase();
        CHATS_REQUEST.fetch_add(1, Ordering::Relaxed);
        handler.chats_timer.start(slint::TimerMode::SingleShot, SEARCH_DELAY, || {
            with_ui(|ui| ui.look_for_chats());
        });
    });
    let handler = ui.clone();
    window.on_choose_chat(move |index| handler.show_chat(index as usize));
    let handler = ui.clone();
    window.on_open_chat(move |index| {
        if let Some(found) = handler.state.borrow().gallery.chats.get(index as usize) {
            diagnosis::open(&found.file);
        }
    });
    let handler = ui.clone();
    window
        .on_ask_delete(move |shots, index| handler.ask_delete(shots, usize::try_from(index).ok()));
    let handler = ui.clone();
    window.on_delete_files(move || handler.delete_files());
    let handler = ui.clone();
    window.on_toggle_save_chats(move || {
        let Some(window) = handler.window.upgrade() else { return };
        let saves = {
            let data = &mut handler.state.borrow_mut().store.data;
            data.save_chats = !data.save_chats;
            data.save_chats
        };
        window.set_save_chats(saves);
        handler.save_later();
        handler.show_toast(Notice::Done, |texts| {
            if saves {
                texts.done_save_chats_on
            } else {
                texts.done_save_chats_off
            }
        });
    });
}

impl Ui {
    fn open_gallery(&self) {
        let Some(window) = self.window.upgrade() else { return };
        window.set_save_chats(self.state.borrow().store.data.save_chats);
        window.set_chat_query(SharedString::new());
        window.set_gallery_loading(true);
        window.set_asks_delete(false);
        window.set_dialog(Dialog::Gallery);
        self.look_for_shots();
        self.look_for_chats();
    }

    fn look_for_shots(&self) {
        std::thread::spawn(|| {
            let dir = user_files::samp_dir().unwrap_or_default();
            let shots = list(&dir.join("screens"), &["png", "jpg", "jpeg", "bmp"]);
            with_ui(move |ui| {
                let Some(window) = ui.window.upgrade() else { return };
                if window.get_dialog() != Dialog::Gallery {
                    return;
                }
                {
                    let gallery = &mut ui.state.borrow_mut().gallery;
                    gallery.shots = shots.into_iter().map(|(file, _)| file).collect();
                    let last = gallery.shots.len().saturating_sub(1) / SHOTS;
                    gallery.page = gallery.page.min(last);
                }
                window.set_gallery_loading(false);
                ui.load_shots();
            });
        });
    }

    /// One of the screenshots of the page or of the chats, or all of them. Only
    /// what the user was asked about is deleted.
    fn ask_delete(&self, shots: bool, index: Option<usize>) {
        let Some(window) = self.window.upgrade() else { return };
        let (files, name) = {
            let gallery = &mut self.state.borrow_mut().gallery;
            gallery.next_chat = index.unwrap_or_default();
            let files: Vec<_> = match index {
                Some(index) if shots => gallery.shown.get(index).cloned().into_iter().collect(),
                None if shots => gallery.shots.clone(),
                Some(index) => {
                    gallery.chats.get(index).map(|c| c.file.clone()).into_iter().collect()
                }
                // The last one is the first. The game may be using it, and
                // Windows stops in the first one that fails.
                None => gallery.chats.iter().rev().map(|chat| chat.file.clone()).collect(),
            };
            gallery.to_delete = files.clone();
            let name = index.and_then(|index| {
                if shots {
                    window.get_shots().row_data(index).map(|shot| shot.name)
                } else {
                    window.get_chats().row_data(index).map(|chat| chat.title)
                }
            });
            (files, name)
        };
        if files.is_empty() {
            return;
        }
        window.set_delete_count(files.len() as i32);
        window.set_delete_name(name.unwrap_or_default());
        window.set_deletes_shots(shots);
        window.set_asks_delete(true);
    }

    fn delete_files(&self) {
        let files = std::mem::take(&mut self.state.borrow_mut().gallery.to_delete);
        std::thread::spawn(move || {
            let result = recycle(&files);
            let is_one = files.len() == 1;
            with_ui(move |ui| {
                let kind =
                    if result == Deleted::NotAll { Notice::Warning } else { Notice::Removed };
                ui.show_toast(kind, |texts| match result {
                    Deleted::Recycled if is_one => texts.done_recycled_one,
                    Deleted::Recycled => texts.done_recycled,
                    Deleted::Forever => texts.done_deleted,
                    Deleted::NotAll => texts.error_delete,
                });
                let window = ui.window.upgrade();
                if window.is_some_and(|window| window.get_dialog() == Dialog::Gallery) {
                    ui.look_for_shots();
                    ui.look_for_chats();
                }
            });
        });
    }

    /// The images and the texts are only in memory while they can be seen.
    fn close_gallery(&self) {
        let Some(window) = self.window.upgrade() else { return };
        SHOTS_REQUEST.fetch_add(1, Ordering::Relaxed);
        CHATS_REQUEST.fetch_add(1, Ordering::Relaxed);
        let size = self.state.borrow().gallery.shot_size;
        self.state.borrow_mut().gallery = Gallery { shot_size: size, ..Default::default() };
        window.set_shots(ModelRc::default());
        window.set_chats(ModelRc::default());
        window.set_chat_lines(ModelRc::default());
        window.set_dialog(Dialog::None);
    }

    fn load_shots(&self) {
        let Some(window) = self.window.upgrade() else { return };
        let request = SHOTS_REQUEST.fetch_add(1, Ordering::Relaxed) + 1;
        let (files, before, (width, height)) = {
            let gallery = &mut self.state.borrow_mut().gallery;
            window.set_shot_page(gallery.page as i32);
            window.set_shot_pages(gallery.shots.len().div_ceil(SHOTS) as i32);
            window.set_shot_count(gallery.shots.len() as i32);
            let files = gallery.shots.iter().skip(gallery.page * SHOTS).take(SHOTS);
            let files: Vec<_> = files.cloned().collect();
            let before = std::mem::replace(&mut gallery.shown, files.clone());
            (files, before, gallery.shot_size)
        };
        // After deleting one, the others are already there.
        let previous = window.get_shots();
        let image_of = |file: &PathBuf| {
            let index = before.iter().position(|other| other == file)?;
            let image = previous.row_data(index)?.image;
            ((image.size().width, image.size().height) == (width, height)).then_some(image)
        };
        let shots: Vec<_> = files
            .iter()
            .map(|file| Shot {
                name: file.file_stem().unwrap_or_default().to_string_lossy().as_ref().into(),
                image: image_of(file).unwrap_or_default(),
            })
            .collect();
        let missing: Vec<_> = shots.iter().map(|shot| shot.image.size().width == 0).collect();
        window.set_shots(Rc::new(VecModel::from(shots)).into());
        if width == 0 || height == 0 {
            return;
        }
        let radius = RADIUS * window.window().scale_factor();
        std::thread::spawn(move || {
            let files = files.into_iter().enumerate().zip(missing);
            for ((index, file), _) in files.filter(|(_, is_missing)| *is_missing) {
                if SHOTS_REQUEST.load(Ordering::Relaxed) != request {
                    return;
                }
                let Some(pixels) = icons::cover(&file, width, height, radius) else {
                    warn!("{} cannot be read", file.display());
                    continue;
                };
                with_ui(move |ui| {
                    let Some(window) = ui.window.upgrade() else { return };
                    let shots = window.get_shots();
                    if SHOTS_REQUEST.load(Ordering::Relaxed) != request {
                        return;
                    }
                    if let Some(mut shot) = shots.row_data(index) {
                        shot.image = Image::from_rgba8_premultiplied(pixels);
                        shots.set_row_data(index, shot);
                    }
                });
            }
        });
    }

    /// The chats with the text that is being looked for, or all of them.
    fn look_for_chats(&self) {
        let request = CHATS_REQUEST.fetch_add(1, Ordering::Relaxed) + 1;
        let (query, launcher_dir) = {
            let state = self.state.borrow();
            (state.gallery.query.clone(), state.store.dir.clone())
        };
        std::thread::spawn(move || {
            let mut chats = chat_files(&user_files::samp_dir().unwrap_or_default(), &launcher_dir);
            if !query.is_empty() {
                for chat in &mut chats {
                    if CHATS_REQUEST.load(Ordering::Relaxed) != request {
                        return;
                    }
                    let lines = read_chat(&chat.file);
                    chat.matches = lines.iter().filter(|line| has(line, &query)).count();
                }
                chats.retain(|chat| chat.matches > 0);
            }
            with_ui(move |ui| {
                if CHATS_REQUEST.load(Ordering::Relaxed) == request {
                    ui.show_chats(chats);
                }
            });
        });
    }

    fn show_chats(&self, chats: Vec<Found>) {
        let Some(window) = self.window.upgrade() else { return };
        let texts = window.global::<App>().get_texts();
        let rows = chats.iter().map(|chat| Chat {
            title: if chat.is_last {
                texts.last_chat.clone()
            } else {
                logger::date_of(chat.modified).into()
            },
            detail: if chat.matches > 0 {
                slint::format!("{} {}", texts.chat_matches, chat.matches)
            } else if chat.is_last {
                logger::date_of(chat.modified).into()
            } else {
                SharedString::new()
            },
        });
        window.set_chats(Rc::new(VecModel::from(rows.collect::<Vec<_>>())).into());
        let chosen = {
            let gallery = &mut self.state.borrow_mut().gallery;
            gallery.chats = chats;
            std::mem::take(&mut gallery.next_chat).min(gallery.chats.len().saturating_sub(1))
        };
        self.show_chat(chosen);
    }

    fn show_chat(&self, index: usize) {
        let Some(window) = self.window.upgrade() else { return };
        window.set_chosen_chat(index as i32);
        let (file, query) = {
            let gallery = &self.state.borrow().gallery;
            (gallery.chats.get(index).map(|chat| chat.file.clone()), gallery.query.clone())
        };
        let Some(file) = file else { return window.set_chat_lines(ModelRc::default()) };
        let request = CHATS_REQUEST.load(Ordering::Relaxed);
        std::thread::spawn(move || {
            let mut lines = read_chat(&file);
            lines.retain(|line| has(line, &query));
            with_ui(move |ui| {
                let Some(window) = ui.window.upgrade() else { return };
                let is_wanted = CHATS_REQUEST.load(Ordering::Relaxed) == request
                    && window.get_chosen_chat() == index as i32;
                if is_wanted {
                    let lines: Vec<SharedString> = lines.iter().map(SharedString::from).collect();
                    window.set_chat_lines(Rc::new(VecModel::from(lines)).into());
                }
            });
        });
    }

    /// Only if the user wants them.
    pub fn keep_chat(&self, lasted: Duration) -> Option<JoinHandle<()>> {
        let state = self.state.borrow();
        if !state.store.data.save_chats {
            return None;
        }
        let dir = state.store.dir.clone();
        Some(std::thread::spawn(move || {
            let Some(samp_dir) = user_files::samp_dir() else { return };
            let started = SystemTime::now() - lasted;
            if let Err(error) = save_chat(&samp_dir, &dir, started) {
                warn!("The chat could not be saved: {error}");
            }
        }))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn cleans_the_lines() {
        let clean = |line: &str, expected: &str| assert_eq!(clean_line(line), expected);
        clean("[05:30:09] {FFFFFF}SA-MP {b9C9BF}0.3.7{FFFFFF} on", "[05:30:09] SA-MP 0.3.7 on");
        clean("{GGGGGG} {FFF} {ñFFFFF} {", "{GGGGGG} {FFF} {ñFFFFF} {");
        clean("{{FF0000}a\u{1}b  ", "{ab");
        clean("{FF0000", "{FF0000");
    }

    #[test]
    fn ends_the_list_of_paths() {
        let list = path_list(&[PathBuf::from("C:\\a"), PathBuf::from("ñ")]);
        assert_eq!(String::from_utf16(&list).unwrap(), "C:\\a\0ñ\0\0");
    }

    #[test]
    fn finds_and_keeps_the_chats() {
        let dir = std::env::temp_dir().join(format!("omp-chats-{}", std::process::id()));
        let _ = fs::remove_dir_all(&dir);
        let (samp, launcher) = (dir.join("SAMP"), dir.join("launcher"));
        assert!(chat_files(&samp, &launcher).is_empty());
        fs::create_dir_all(samp.join(PREVIOUS_CHATS)).unwrap();
        fs::write(samp.join(PREVIOUS_CHATS).join("a.txt"), "old").unwrap();
        fs::write(samp.join(PREVIOUS_CHATS).join("a.jpg"), "no").unwrap();
        fs::write(samp.join(LAST_CHAT), b"[1] {FF0000}Mu\xf1oz: hola\r\n\r\n[2] CHAU\r\n").unwrap();

        // It is older than that game.
        let later = SystemTime::now() + Duration::from_secs(60);
        save_chat(&samp, &launcher, later).unwrap();
        assert_eq!(chat_files(&samp, &launcher).len(), 2);
        save_chat(&samp, &launcher, SystemTime::UNIX_EPOCH).unwrap();
        let found = chat_files(&samp, &launcher);
        assert_eq!(found.len(), 3);
        assert!(found[0].is_last && !found[1].is_last && !found[2].is_last);
        let lines = read_chat(&found[0].file);
        assert_eq!(lines, ["[1] Muñoz: hola", "[2] CHAU"]);
        assert!(has(&lines[1], "chau") && !has(&lines[0], "chau") && has(&lines[0], ""));
        fs::remove_dir_all(&dir).unwrap();
    }
}
