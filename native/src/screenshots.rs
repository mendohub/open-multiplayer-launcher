//! Saves the screenshots of SA-MP (F8) without stopping the game, and two more
//! of each one if the user wants: only the chat, and without the chat nor what
//! the game draws over the world.
//!
//! SA-MP makes the `.png` while the game waits. Here the game only leaves the
//! picture in its memory and tells the launcher, which reads and saves it. If
//! the launcher is not open, SA-MP saves it by itself, as always.

use std::arch::global_asm;
use std::fs::File;
use std::io::{BufWriter, Write};
use std::os::windows::io::{AsRawHandle, FromRawHandle, OwnedHandle};
use std::process::Child;
use std::sync::{mpsc, Condvar, Mutex};

use log::{info, warn};
use windows_sys::Win32::Foundation::{
    DuplicateHandle, DUPLICATE_SAME_ACCESS, HANDLE, INVALID_HANDLE_VALUE, WAIT_OBJECT_0,
};
use windows_sys::Win32::Storage::FileSystem::{
    CreateFileA, CREATE_ALWAYS, FILE_ATTRIBUTE_NORMAL, FILE_GENERIC_WRITE, FILE_SHARE_READ,
};
use windows_sys::Win32::System::Threading::{
    CreateEventW, GetCurrentProcess, WaitForMultipleObjects, EVENT_MODIFY_STATE, INFINITE,
    PROCESS_SYNCHRONIZE,
};

use crate::client_texts;
use crate::constants::SAMP_DLL;
use crate::errors::*;
use crate::inject::{self, go, Patch};
use crate::texts::Language;

/// In the code below, the address of `Shared`.
const PLACEHOLDER: u32 = 0x5a5a_a5a5;

// What the code below and the launcher share, in the memory of the game. First,
// what the launcher writes once: its process, the event that wakes it up, two
// functions of Windows, the one of SA-MP that saves a picture, where SA-MP keeps
// its chat, and if the user wants the copies.
const LAUNCHER: usize = 0;
const EVENT: usize = 4;
const WAIT: usize = 8;
const SET_EVENT: usize = 12;
const SAVE: usize = 16;
const CHAT: usize = 20;
const COPIES: usize = 24;
/// The next frame has to be kept before the game draws over it, with this name.
const PENDING: usize = 28;
const PENDING_PATH: usize = 32;
/// What is written in the chat: the function of SA-MP that does it, how many
/// pictures were kept, where the path goes in the text, how each line is passed,
/// and the text.
const PRINT: usize = 0x124;
const COUNT: usize = 0x128;
const PATH_PLACE: usize = 0x12c;
const LINE_FORMAT: usize = 0x130;
const MESSAGE: usize = 0x138;
/// The pictures: each one is free, waits for the launcher, or is already read
/// and the game can forget it. It has as many bytes for each row as its pitch.
const SLOTS: usize = 0x300;
const SLOT_LEN: usize = 0x140;
const SLOT_COUNT: usize = 6;
const SHARED_LEN: usize = SLOTS + SLOT_LEN * SLOT_COUNT;
const FREE: u32 = 0;
const READY: u32 = 1;
const READ: u32 = 2;
const PITCH: usize = 4;
const BITS: usize = 8;
const AREA: usize = 12;
const SURFACE: usize = 28;
const KIND: usize = 32;
const PATH: usize = 36;
const PATH_LEN: usize = 260;

const _: () = assert!(PATH + PATH_LEN <= SLOT_LEN && PENDING_PATH + PATH_LEN <= PRINT);

// Code that runs in the game. It can only use what is in `Shared`, which is in
// ebx, and has to work at any address. The numbers of the calls are the places of
// the functions of Direct3D 9 in its tables.
global_asm!(
    ".globl _game_shots_start",
    "_game_shots_start:",
    // Forgets the pictures that the launcher has already read.
    "2:",
    "lea esi, [ebx + {slots}]",
    "3:",
    "cmp dword ptr [esi], {read}",
    "jne 4f",
    "mov eax, dword ptr [esi + {surface}]",
    "push eax",
    "mov ecx, dword ptr [eax]",
    "call dword ptr [ecx + {unlock}]",
    "mov eax, dword ptr [esi + {surface}]",
    "push eax",
    "mov ecx, dword ptr [eax]",
    "call dword ptr [ecx + {release}]",
    "and dword ptr [esi], 0",
    "4:",
    "add esi, {slot_len}",
    "lea eax, [ebx + {slots_end}]",
    "cmp esi, eax",
    "jb 3b",
    "ret",
    // Copies the path in edx to edi. Changes both.
    "20:",
    "push eax",
    "push ecx",
    "mov ecx, {path_len}",
    "21:",
    "mov al, byte ptr [edx]",
    "mov byte ptr [edi], al",
    "inc edx",
    "inc edi",
    "test al, al",
    "je 22f",
    "dec ecx",
    "jne 21b",
    "mov byte ptr [edi - 1], 0",
    "22:",
    "pop ecx",
    "pop eax",
    "ret",
    // Leaves a picture for the launcher: its surface in eax, the area in ecx, the
    // path in edx and its kind in edi. Returns 0 if it cannot. From then on, the
    // surface is of this code. Changes esi and edi.
    "5:",
    "push ebp",
    "lea esi, [ebx + {slots}]",
    "lea ebp, [ebx + {slots_end}]",
    "6:",
    "cmp dword ptr [esi], {free}",
    "je 7f",
    "add esi, {slot_len}",
    "cmp esi, ebp",
    "jb 6b",
    "8:",
    "xor eax, eax",
    "pop ebp",
    "ret",
    "7:",
    "mov dword ptr [esi + {surface}], eax",
    "mov dword ptr [esi + {kind}], edi",
    "lea edi, [esi + {area}]",
    "xchg esi, ecx",
    "movsd",
    "movsd",
    "movsd",
    "movsd",
    "mov esi, ecx",
    "lea edi, [esi + {path}]",
    "call 20b",
    "push {only_read}",
    "push 0",
    "lea ecx, [esi + {pitch}]",
    "push ecx",
    "push eax",
    "mov ecx, dword ptr [eax]",
    "call dword ptr [ecx + {lock}]",
    "test eax, eax",
    "js 8b",
    "push {ready}",
    "pop eax",
    "mov dword ptr [esi], eax",
    "pop ebp",
    "ret",
    // Takes what is drawn in the surface in esi out of the graphics card, and
    // leaves it for the launcher, with the path in edx and the kind in edi.
    "9:",
    "push ebp",
    "mov ebp, esp",
    "sub esp, 56",
    "mov dword ptr [ebp - 56], edx",
    // Its description: the format first, and the size at the end.
    "lea eax, [ebp - 32]",
    "push eax",
    "push esi",
    "mov ecx, dword ptr [esi]",
    "call dword ptr [ecx + {describe}]",
    // The whole area.
    "xor eax, eax",
    "mov dword ptr [ebp - 52], eax",
    "mov dword ptr [ebp - 48], eax",
    "mov ecx, dword ptr [ebp - 8]",
    "mov dword ptr [ebp - 44], ecx",
    "mov ecx, dword ptr [ebp - 4]",
    "mov dword ptr [ebp - 40], ecx",
    "push eax",
    "lea ecx, [ebp - 36]",
    "push ecx",
    "push {system_memory}",
    "push dword ptr [ebp - 32]",
    "push dword ptr [ebp - 4]",
    "push dword ptr [ebp - 8]",
    "mov eax, dword ptr ds:[{device}]",
    "push eax",
    "mov ecx, dword ptr [eax]",
    "call dword ptr [ecx + {create_surface}]",
    "test eax, eax",
    "js 13f",
    "push dword ptr [ebp - 36]",
    "push esi",
    "mov eax, dword ptr ds:[{device}]",
    "push eax",
    "mov ecx, dword ptr [eax]",
    "call dword ptr [ecx + {get_data}]",
    "test eax, eax",
    "js 12f",
    "mov eax, dword ptr [ebp - 36]",
    "lea ecx, [ebp - 52]",
    "mov edx, dword ptr [ebp - 56]",
    "call 5b",
    "test eax, eax",
    "jne 13f",
    "12:",
    "mov eax, dword ptr [ebp - 36]",
    "push eax",
    "mov ecx, dword ptr [eax]",
    "call dword ptr [ecx + {release}]",
    "13:",
    "leave",
    "ret",
    // Instead of the call with which SA-MP saves a screenshot, with its same
    // arguments: path, format, surface, palette and area.
    ".globl _game_shots_save",
    "_game_shots_save:",
    "push ebx",
    "push esi",
    "push edi",
    "push ebp",
    "mov ebx, {placeholder}",
    "call 2b",
    // Nobody would save it if the launcher has been closed.
    "push 0",
    "push dword ptr [ebx + {launcher}]",
    "call dword ptr [ebx + {wait}]",
    "cmp eax, {is_running}",
    "jne 14f",
    "mov eax, dword ptr [esp + 28]",
    "mov ecx, dword ptr [esp + 36]",
    "mov edx, dword ptr [esp + 20]",
    "xor edi, edi",
    "call 5b",
    "test eax, eax",
    "je 14f",
    "push 1",
    "pop dword ptr [ebx + {count}]",
    "cmp dword ptr [ebx + {copies}], 0",
    "je 15f",
    // SA-MP draws its chat in a picture of its own. Not if it is hidden, or with
    // its option to draw it directly.
    "mov eax, dword ptr [ebx + {chat}]",
    "mov eax, dword ptr [eax]",
    "test eax, eax",
    "je 16f",
    "cmp dword ptr [eax + {chat_mode}], 0",
    "je 16f",
    "cmp dword ptr [eax + {chat_has_surface}], 0",
    "je 16f",
    "mov esi, dword ptr [eax + {chat_surface}]",
    "test esi, esi",
    "je 16f",
    "inc dword ptr [ebx + {count}]",
    "push {only_chat}",
    "pop edi",
    "mov edx, dword ptr [esp + 20]",
    "call 9b",
    "16:",
    "mov edx, dword ptr [esp + 20]",
    "lea edi, [ebx + {pending_path}]",
    "call 20b",
    "push 1",
    "pop dword ptr [ebx + {pending}]",
    "inc dword ptr [ebx + {count}]",
    "15:",
    "push dword ptr [ebx + {event}]",
    "call dword ptr [ebx + {set_event}]",
    // Tells where it is, from the folder that is inside the one of documents:
    // the last four parts of the path.
    "mov edx, dword ptr [esp + 20]",
    "mov eax, edx",
    "24:",
    "cmp byte ptr [eax], 0",
    "je 25f",
    "inc eax",
    "jmp 24b",
    "25:",
    "push 4",
    "pop ecx",
    "26:",
    "cmp eax, edx",
    "jbe 27f",
    "dec eax",
    "cmp byte ptr [eax], 0x5c",
    "jne 26b",
    "dec ecx",
    "jne 26b",
    "inc eax",
    "27:",
    "mov edx, eax",
    "cmp dword ptr [ebx + {copies}], 0",
    "je 28f",
    "mov al, byte ptr [ebx + {count}]",
    "add al, 0x30",
    "mov byte ptr [ebx + {message}], al",
    "28:",
    "mov edi, dword ptr [ebx + {path_place}]",
    "add edi, ebx",
    "call 20b",
    // How many letters fit in a line, in ebp: each one is less than 8/17 of the
    // height wide. The chat leaves a margin, and can show the time before.
    "mov edi, dword ptr [ebx + {chat}]",
    "mov edi, dword ptr [edi]",
    "mov eax, dword ptr ds:[{screen_width}]",
    "sub eax, 60",
    "cmp byte ptr [edi + {chat_has_time}], 0",
    "je 29f",
    "sub eax, dword ptr [edi + {chat_time_width}]",
    "29:",
    "imul eax, eax, 17",
    "mov ecx, dword ptr [edi + {chat_letter_height}]",
    "shl ecx, 3",
    "je 30f",
    "cdq",
    "idiv ecx",
    "30:",
    "cmp eax, {longest_line}",
    "jbe 31f",
    "push {longest_line}",
    "pop eax",
    "31:",
    "cmp eax, 20",
    "jae 32f",
    "push 20",
    "pop eax",
    "32:",
    "mov ebp, eax",
    // Writes each line until the last space or folder that fits.
    "lea esi, [ebx + {message}]",
    "33:",
    "xor ecx, ecx",
    "xor edx, edx",
    "34:",
    "mov al, byte ptr [esi + ecx]",
    "test al, al",
    "je 37f",
    "cmp ecx, ebp",
    "jae 36f",
    "inc ecx",
    "cmp al, 0x20",
    "je 35f",
    "cmp al, 0x5c",
    "jne 34b",
    "35:",
    "mov edx, ecx",
    "jmp 34b",
    "36:",
    "test edx, edx",
    "je 37f",
    "mov ecx, edx",
    "37:",
    "push ecx",
    "push esi",
    "push ecx",
    "lea eax, [ebx + {line_format}]",
    "push eax",
    "push edi",
    "call dword ptr [ebx + {print}]",
    "add esp, 16",
    "pop ecx",
    "add esi, ecx",
    "cmp byte ptr [esi], 0",
    "jne 33b",
    // And goes back after the message of SA-MP.
    "add dword ptr [esp + 16], {own_message}",
    "pop ebp",
    "pop edi",
    "pop esi",
    "pop ebx",
    "xor eax, eax",
    "ret 20",
    "14:",
    "mov eax, dword ptr [ebx + {save}]",
    "pop ebp",
    "pop edi",
    "pop esi",
    "pop ebx",
    "jmp eax",
    // Instead of the start of the function that draws what goes over the world.
    // SA-MP draws its own after it.
    ".globl _game_shots_frame",
    "_game_shots_frame:",
    "pushad",
    "mov ebx, {placeholder}",
    "call 2b",
    "cmp dword ptr [ebx + {pending}], 0",
    "je 19f",
    "and dword ptr [ebx + {pending}], 0",
    "mov ebp, esp",
    "sub esp, 40",
    "lea eax, [ebp - 36]",
    "push eax",
    "push 0",
    "push 0",
    "push 0",
    "mov eax, dword ptr ds:[{device}]",
    "push eax",
    "mov ecx, dword ptr [eax]",
    "call dword ptr [ecx + {get_back_buffer}]",
    "test eax, eax",
    "js 18f",
    "mov eax, dword ptr [ebp - 36]",
    "lea ecx, [ebp - 32]",
    "push ecx",
    "push eax",
    "mov ecx, dword ptr [eax]",
    "call dword ptr [ecx + {describe}]",
    // With antialiasing it cannot be read: it goes first to another one.
    "xor eax, eax",
    "push eax",
    "lea ecx, [ebp - 40]",
    "push ecx",
    "push eax",
    "push eax",
    "push eax",
    "push {format}",
    "push dword ptr [ebp - 4]",
    "push dword ptr [ebp - 8]",
    "mov eax, dword ptr ds:[{device}]",
    "push eax",
    "mov ecx, dword ptr [eax]",
    "call dword ptr [ecx + {create_target}]",
    "test eax, eax",
    "js 17f",
    "xor eax, eax",
    "push eax",
    "push eax",
    "push dword ptr [ebp - 40]",
    "push eax",
    "push dword ptr [ebp - 36]",
    "mov eax, dword ptr ds:[{device}]",
    "push eax",
    "mov ecx, dword ptr [eax]",
    "call dword ptr [ecx + {stretch}]",
    "test eax, eax",
    "js 23f",
    "mov esi, dword ptr [ebp - 40]",
    "push {clean}",
    "pop edi",
    "lea edx, [ebx + {pending_path}]",
    "call 9b",
    "push dword ptr [ebx + {event}]",
    "call dword ptr [ebx + {set_event}]",
    "23:",
    "mov eax, dword ptr [ebp - 40]",
    "push eax",
    "mov ecx, dword ptr [eax]",
    "call dword ptr [ecx + {release}]",
    "17:",
    "mov eax, dword ptr [ebp - 36]",
    "push eax",
    "mov ecx, dword ptr [eax]",
    "call dword ptr [ecx + {release}]",
    "18:",
    "mov esp, ebp",
    "19:",
    "popad",
    // What was there.
    "mov eax, dword ptr ds:[{render_engine}]",
    "push {draw_over}",
    "ret",
    ".globl _game_shots_end",
    "_game_shots_end:",
    placeholder = const PLACEHOLDER,
    launcher = const LAUNCHER,
    event = const EVENT,
    wait = const WAIT,
    set_event = const SET_EVENT,
    save = const SAVE,
    chat = const CHAT,
    copies = const COPIES,
    print = const PRINT,
    count = const COUNT,
    path_place = const PATH_PLACE,
    line_format = const LINE_FORMAT,
    message = const MESSAGE,
    longest_line = const 120,
    screen_width = const 0xc17044, // RsGlobal.maximumWidth
    own_message = const OWN_MESSAGE,
    pending = const PENDING,
    pending_path = const PENDING_PATH,
    slots = const SLOTS,
    slots_end = const SHARED_LEN,
    slot_len = const SLOT_LEN,
    free = const FREE,
    ready = const READY,
    read = const READ,
    pitch = const PITCH,
    area = const AREA,
    surface = const SURFACE,
    kind = const KIND,
    path = const PATH,
    path_len = const PATH_LEN,
    only_chat = const ONLY_CHAT,
    clean = const CLEAN,
    is_running = const 0x102, // WAIT_TIMEOUT
    // In the chat, the same in every version.
    chat_mode = const 0x8,
    chat_has_surface = const 0x63b2,
    chat_surface = const 0x63be,
    chat_has_time = const 0xc,
    chat_letter_height = const 0x63e2,
    chat_time_width = const 0x63e6,
    // Of a surface.
    release = const 0x8,
    describe = const 0x30,
    lock = const 0x34,
    unlock = const 0x38,
    only_read = const 0x10,
    // Of the device, which the game keeps here.
    device = const 0xc97c28,
    get_back_buffer = const 0x48,
    create_target = const 0x70,
    get_data = const 0x80,
    stretch = const 0x88,
    create_surface = const 0x90,
    system_memory = const 2,
    format = const 0x16, // X8R8G8B8
    render_engine = const 0xc97b24,
    draw_over = const DRAW_OVER + 5,
);

extern "C" {
    static game_shots_start: u8;
    static game_shots_save: u8;
    static game_shots_frame: u8;
    static game_shots_end: u8;
}

/// `Render2dStuff` in gta-reversed, and how it starts.
const DRAW_OVER: usize = 0x53e230;
const DRAW_OVER_START: [u8; 5] = [0xa1, 0x24, 0x7b, 0xc9, 0x00];

const FULL: u32 = 0;
const ONLY_CHAT: u32 = 1;
const CLEAN: u32 = 2;

/// Where a version of SA-MP saves its screenshots, from its start.
struct Version {
    /// The call that saves one, and its bytes.
    call: usize,
    bytes: [u8; 5],
    /// Where it keeps its chat.
    chat: usize,
}

#[rustfmt::skip]
const VERSIONS: [Version; 7] = [
    Version { call: 0x710cc, bytes: [0xe8, 0x8f, 0x34, 0x04, 0x00], chat: 0x21a0e4 }, // 0.3.7-R1
    Version { call: 0x7116c, bytes: [0xe8, 0xbf, 0x35, 0x04, 0x00], chat: 0x21a0ec }, // R2
    Version { call: 0x74fbc, bytes: [0xe8, 0x39, 0x15, 0x05, 0x00], chat: 0x26e8c8 }, // R3
    Version { call: 0x74fbc, bytes: [0xe8, 0x79, 0x15, 0x05, 0x00], chat: 0x26e8c8 }, // R3-1
    Version { call: 0x756fc, bytes: [0xe8, 0xc9, 0x05, 0x05, 0x00], chat: 0x26e9f8 }, // R4
    Version { call: 0x756cc, bytes: [0xe8, 0xd9, 0x05, 0x05, 0x00], chat: 0x26eb80 }, // R5
    Version { call: 0x7514c, bytes: [0xe8, 0x19, 0x22, 0x05, 0x00], chat: 0x2aca10 }, // 0.3.DL
];

/// How much code SA-MP has after that call to write its message in the chat.
const OWN_MESSAGE: usize = 20;

/// The function that it uses for it, if the code is the expected one. `call` is
/// where the call before it starts.
fn print_function(library: &[u8], call: usize) -> Option<usize> {
    let code = library.get(call + 5..call + 5 + OWN_MESSAGE)?;
    // mov eax, chat; push edi; push text; push eax; call function; add esp, 12
    let expected = [(0, 0xa1), (5, 0x57), (6, 0x68), (11, 0x50), (12, 0xe8), (17, 0x83)];
    if expected.iter().any(|(place, byte)| code[*place] != *byte) || code[18..] != [0xc4, 12] {
        return None;
    }
    let distance = i32::from_le_bytes(code[13..17].try_into().ok()?);
    (call + 5 + 17).checked_add_signed(distance as isize)
}

/// The code above, for that address of `Shared`.
fn code(shared: u32) -> Vec<u8> {
    // SAFETY: both labels are the limits of the same block of code, which is part
    // of the executable and never changes.
    let code = unsafe {
        let start = &raw const game_shots_start;
        let len = (&raw const game_shots_end) as usize - start as usize;
        std::slice::from_raw_parts(start, len)
    };
    let mut code = code.to_vec();
    let placeholder = PLACEHOLDER.to_le_bytes();
    while let Some(place) = code.windows(4).position(|bytes| bytes == placeholder) {
        code[place..place + 4].copy_from_slice(&shared.to_le_bytes());
    }
    code
}

/// The empty end of the code of a library, from its start: where, and how much.
/// Windows gives it the memory in whole pages.
fn empty_end(library: &[u8]) -> Option<(usize, usize)> {
    let number = |place: usize| {
        let bytes = library.get(place..place + 4)?;
        Some(u32::from_le_bytes(bytes.try_into().ok()?) as usize)
    };
    let header = number(0x3c)?;
    let sections = header.checked_add(24 + (number(header.checked_add(20)?)? & 0xffff))?;
    let (len, start) = (number(sections + 8)?, number(sections + 12)?);
    let end = start.checked_add(len)?.next_multiple_of(16);
    let limit = end.next_multiple_of(0x1000);
    library.get(end..limit)?.iter().all(|byte| *byte == 0).then_some((end, limit - end))
}

/// Makes the game leave its screenshots to this launcher, which saves them until
/// it is closed. `copies` adds the two more.
pub fn start(game: &Child, copies: bool, language: Language) -> Result<()> {
    let unknown = || LauncherError::Injection(format!("This {SAMP_DLL} is not a known one"));
    let samp = inject::find_module(game, SAMP_DLL).ok_or_else(unknown)?;
    let library = inject::read_library(game, samp)?;
    let samp = samp as usize;
    let version = VERSIONS
        .into_iter()
        .find(|version| library.get(version.call..version.call + 5) == Some(&version.bytes))
        .ok_or_else(unknown)?;
    let print = print_function(&library, version.call).ok_or_else(unknown)?;
    let (place, room) = empty_end(&library).ok_or_else(unknown)?;

    // SAFETY: it has no name nor attributes, and belongs to `event` from here.
    let event = unsafe {
        let event = CreateEventW(std::ptr::null(), 0, 0, std::ptr::null());
        if event.is_null() {
            return Err(inject::last_error("create an event"));
        }
        OwnedHandle::from_raw_handle(event)
    };
    // SAFETY: this one is always valid, and is not closed.
    let (launcher, process) = unsafe { (GetCurrentProcess(), game.as_raw_handle() as HANDLE) };
    let in_game = |handle, access| share(launcher, handle, process, access);
    let original = i32::from_le_bytes(version.bytes[1..].try_into().unwrap_or_default());
    let values = [
        in_game(launcher, PROCESS_SYNCHRONIZE)? as u32,
        in_game(event.as_raw_handle() as HANDLE, EVENT_MODIFY_STATE)? as u32,
        inject::system_function(game, windows_sys::core::s!("WaitForSingleObject"))? as u32,
        inject::system_function(game, windows_sys::core::s!("SetEvent"))? as u32,
        (samp + version.call + 5).wrapping_add_signed(original as isize) as u32,
        (samp + version.chat) as u32,
        u32::from(copies),
    ];
    let mut shared = vec![0; SHARED_LEN];
    for (bytes, value) in shared.chunks_mut(4).zip(values) {
        bytes.copy_from_slice(&value.to_le_bytes());
    }
    let message = client_texts::saved(copies, language);
    let path_place = ((MESSAGE + message.len()) as u32).to_le_bytes();
    for (place, bytes) in [
        (PRINT, &((samp + print) as u32).to_le_bytes()[..]),
        (PATH_PLACE, &path_place),
        (LINE_FORMAT, b"%.*s\0"),
        (MESSAGE, &message),
    ] {
        shared[place..place + bytes.len()].copy_from_slice(bytes);
    }
    let shared = inject::leave(game, &shared)?;

    let code = code(shared as u32);
    if code.len() > room {
        return Err(unknown());
    }
    let label =
        |label: *const u8| samp + place + (label as usize - (&raw const game_shots_start) as usize);
    let (save, frame) = (label(&raw const game_shots_save), label(&raw const game_shots_frame));
    let call = samp + version.call;
    let empty = vec![0; code.len()];
    let mut patches =
        vec![Patch { address: samp + place, original: &empty, replacement: code.into() }];
    if copies {
        let replacement = go(0xe9, DRAW_OVER, frame).into();
        patches.push(Patch { address: DRAW_OVER, original: &DRAW_OVER_START, replacement });
    }
    let replacement = go(0xe8, call, save).into();
    patches.push(Patch { address: call, original: &version.bytes, replacement });
    inject::apply_all(game, &patches)?;

    let game = share(launcher, process, launcher, 0)?;
    // SAFETY: it has just been made, and belongs to `game` from here.
    let game = unsafe { OwnedHandle::from_raw_handle(game) };
    std::thread::spawn(move || watch(&game, &event, shared));
    Ok(())
}

/// The same handle for another process, with only that access, or with 0, the same.
fn share(from: HANDLE, handle: HANDLE, to: HANDLE, access: u32) -> Result<HANDLE> {
    let mut copy = std::ptr::null_mut();
    let options = if access == 0 { DUPLICATE_SAME_ACCESS } else { 0 };
    // SAFETY: the three handles are valid while they are used here.
    if unsafe { DuplicateHandle(from, handle, to, &mut copy, access, 0, options) } == 0 {
        return Err(inject::last_error("share a handle with the game"));
    }
    Ok(copy)
}

/// How many screenshots are being saved.
static SAVING: Mutex<usize> = Mutex::new(0);
static SAVED: Condvar = Condvar::new();

/// Counts as one of them while it exists.
struct Saving;

impl Saving {
    fn new() -> Self {
        *SAVING.lock().unwrap_or_else(|error| error.into_inner()) += 1;
        Self
    }
}

impl Drop for Saving {
    fn drop(&mut self) {
        *SAVING.lock().unwrap_or_else(|error| error.into_inner()) -= 1;
        SAVED.notify_all();
    }
}

/// Waits for the screenshots that are being saved. Before the launcher closes.
pub fn finish() {
    let saving = SAVING.lock().unwrap_or_else(|error| error.into_inner());
    drop(SAVED.wait_while(saving, |count| *count > 0));
}

/// Saves what the game leaves, until it closes.
fn watch(game: &OwnedHandle, event: &OwnedHandle, shared: usize) {
    // The files are made here, as soon as the game leaves each picture: SA-MP
    // gives the next one the first name that does not exist. Writing them takes
    // longer. If there are too many, this waits, and then SA-MP saves the rest.
    let (sender, receiver) = mpsc::sync_channel::<(Shot, File, Saving)>(SLOT_COUNT);
    std::thread::spawn(move || {
        for (shot, file, _saving) in receiver {
            if let Err(error) = shot.save(file) {
                warn!("Could not save a screenshot: {error}");
            }
        }
    });
    let handles = [event.as_raw_handle() as HANDLE, game.as_raw_handle() as HANDLE];
    // SAFETY: both are open until this function ends.
    while unsafe { WaitForMultipleObjects(2, handles.as_ptr(), 0, INFINITE) } == WAIT_OBJECT_0 {
        let _taking = Saving::new();
        // All of them are read first, in case the game closes.
        let mut shots = Vec::new();
        for index in 0..SLOT_COUNT {
            match take(game, shared + SLOTS + index * SLOT_LEN) {
                Ok(shot) => shots.extend(shot),
                Err(error) => {
                    warn!("Could not read a screenshot: {error}");
                    break;
                }
            }
        }
        for (shot, file) in shots {
            let _ = sender.send((shot, file, Saving::new()));
        }
    }
}

/// Four bytes for each point: blue, green, red and opacity.
struct Shot {
    kind: u32,
    width: usize,
    height: usize,
    points: Vec<u8>,
}

/// Reads the picture of that slot, if there is one, and makes its file.
fn take(game: &OwnedHandle, slot: usize) -> Result<Option<(Shot, File)>> {
    let mut data = [0; SLOT_LEN];
    inject::read_memory(game.as_raw_handle() as HANDLE, slot, &mut data)?;
    let number = |place: usize| {
        u32::from_le_bytes([data[place], data[place + 1], data[place + 2], data[place + 3]])
    };
    if number(0) != READY {
        return Ok(None);
    }
    // The file exists from now on, so the next one gets another name.
    let kind = number(KIND);
    let file = create(&data[PATH..PATH + PATH_LEN], kind);
    let shot = read_shot(game, kind, number(BITS) as usize, number(PITCH) as usize, |side| {
        number(AREA + side * 4) as i32
    });
    inject::write_memory(game.as_raw_handle() as HANDLE, slot, &READ.to_le_bytes())?;
    Ok(Some((shot?, file?)))
}

fn read_shot(
    game: &OwnedHandle,
    kind: u32,
    bits: usize,
    pitch: usize,
    side: impl Fn(usize) -> i32,
) -> Result<Shot> {
    /// Larger than any screen.
    const LIMIT: usize = 16384;
    // A window can be partly out of the screen.
    let [left, top, right, bottom] = [0, 1, 2, 3].map(|index| side(index).max(0) as usize);
    let right = right.min(pitch / 4);
    let (width, height) = (right.saturating_sub(left), bottom.saturating_sub(top));
    if width == 0 || height == 0 || pitch / 4 > LIMIT || bottom > LIMIT {
        return Err(LauncherError::InvalidInput("a screenshot without size".to_string()));
    }
    let mut rows = vec![0; pitch * height];
    inject::read_memory(game.as_raw_handle() as HANDLE, bits + top * pitch, &mut rows)?;
    let points = rows.chunks(pitch).flat_map(|row| &row[left * 4..right * 4]).copied().collect();
    Ok(Shot { kind, width, height, points })
}

/// Makes the file of a picture. `path` is the one of SA-MP, which ends with 0.
fn create(path: &[u8], kind: u32) -> Result<File> {
    let path = file_name(path, kind)
        .ok_or_else(|| LauncherError::InvalidInput("the name of a screenshot".to_string()))?;
    // The name comes as SA-MP would use it, in the alphabet of the system.
    // SAFETY: `path` ends with 0, and the handle belongs to the file from here.
    unsafe {
        let file = CreateFileA(
            path.as_ptr(),
            FILE_GENERIC_WRITE,
            FILE_SHARE_READ,
            std::ptr::null(),
            CREATE_ALWAYS,
            FILE_ATTRIBUTE_NORMAL,
            std::ptr::null_mut(),
        );
        if file == INVALID_HANDLE_VALUE {
            return Err(inject::last_error("create the file of a screenshot"));
        }
        Ok(File::from_raw_handle(file))
    }
}

fn file_name(path: &[u8], kind: u32) -> Option<Vec<u8>> {
    let len = path.iter().position(|byte| *byte == 0)?;
    let name = path[..len].strip_suffix(b".png")?;
    let end: &[u8] = match kind {
        FULL => b".png\0",
        ONLY_CHAT => b"-chat.png\0",
        CLEAN => b"-clean.png\0",
        _ => return None,
    };
    Some([name, end].concat())
}

impl Shot {
    fn save(mut self, file: File) -> Result<()> {
        let is_chat = self.kind == ONLY_CHAT;
        if is_chat {
            self.keep_only_text();
        }
        let color = if is_chat { png::ColorType::Rgba } else { png::ColorType::Rgb };
        let len = color.samples();
        let data: Vec<u8> = self
            .points
            .chunks_exact(4)
            .flat_map(|point| [point[2], point[1], point[0], point[3]].into_iter().take(len))
            .collect();
        let error = |error: png::EncodingError| LauncherError::from(std::io::Error::other(error));
        let mut file = BufWriter::new(file);
        let mut encoder = png::Encoder::new(&mut file, self.width as u32, self.height as u32);
        encoder.set_color(color);
        encoder.set_depth(png::BitDepth::Eight);
        let mut writer = encoder.write_header().map_err(error)?;
        writer.write_image_data(&data).map_err(error)?;
        writer.finish().map_err(error)?;
        file.flush()?;
        info!("Screenshot saved: {} x {}", self.width, self.height);
        Ok(())
    }

    /// Takes out what is empty around the text, except for a small margin.
    fn keep_only_text(&mut self) {
        const MARGIN: usize = 8;
        let is_text = |x: usize, y: usize| self.points[(y * self.width + x) * 4 + 3] != 0;
        let rows = |y: &usize| (0..self.width).any(|x| is_text(x, *y));
        let columns = |x: &usize| (0..self.height).any(|y| is_text(*x, y));
        let Some(top) = (0..self.height).find(rows) else { return };
        let bottom = (0..self.height).rev().find(rows).unwrap_or(top);
        let left = (0..self.width).find(columns).unwrap_or(0);
        let right = (0..self.width).rev().find(columns).unwrap_or(left);
        let (top, left) = (top.saturating_sub(MARGIN), left.saturating_sub(MARGIN));
        let bottom = (bottom + 1 + MARGIN).min(self.height);
        let right = (right + 1 + MARGIN).min(self.width);
        let rows = self.points.chunks(self.width * 4).take(bottom).skip(top);
        self.points = rows.flat_map(|row| &row[left * 4..right * 4]).copied().collect();
        (self.width, self.height) = (right - left, bottom - top);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// The least room that a version of SA-MP has for it: the one of R3.
    const LEAST_ROOM: usize = 848;

    #[test]
    fn the_code_fits_and_knows_its_data() {
        let code = code(0x1234_5678);
        assert!(code.len() <= LEAST_ROOM, "{} bytes", code.len());
        let count = |number: u32| code.windows(4).filter(|b| *b == number.to_le_bytes()).count();
        assert_eq!((count(PLACEHOLDER), count(0x1234_5678)), (0, 2));
    }

    #[test]
    fn the_messages_fit() {
        for language in Language::ALL {
            for copies in [false, true] {
                let text = client_texts::saved(copies, language);
                assert!(MESSAGE + text.len() + PATH_LEN <= SLOTS);
                assert_eq!(text[0] == b'3', copies);
            }
        }
    }

    #[test]
    fn finds_the_empty_end_of_the_code() {
        let mut library = vec![0; 0x3000];
        library[0x3c] = 0x80;
        library[0x80 + 20] = 0xe0;
        let section = 0x80 + 24 + 0xe0;
        library[section + 8..section + 12].copy_from_slice(&0xca4u32.to_le_bytes());
        library[section + 12..section + 16].copy_from_slice(&0x1000u32.to_le_bytes());
        assert_eq!(empty_end(&library), Some((0x1cb0, 0x350)));
        library[0x1ff0] = 1;
        assert_eq!(empty_end(&library), None);
        assert_eq!(empty_end(&library[..0x50]), None);
        assert_eq!(empty_end(&[0xff; 0x100]), None);
    }

    #[test]
    fn names_each_picture() {
        let name = |path: &[u8], kind| file_name(path, kind);
        assert_eq!(name(b"C:\\a\\sa-mp-1.png\0x", FULL).unwrap(), b"C:\\a\\sa-mp-1.png\0");
        assert_eq!(name(b"a.png\0", ONLY_CHAT).unwrap(), b"a-chat.png\0");
        assert_eq!(name(b"a.png\0", CLEAN).unwrap(), b"a-clean.png\0");
        assert!(name(b"a.exe\0", FULL).is_none() && name(b"a.png", FULL).is_none());
        assert!(name(b"a.png\0", 3).is_none());
    }

    #[test]
    fn waits_for_what_is_being_saved() {
        let saving = Saving::new();
        let waiting = std::thread::spawn(finish);
        std::thread::sleep(std::time::Duration::from_millis(50));
        assert!(!waiting.is_finished());
        drop(saving);
        waiting.join().unwrap();
    }

    #[test]
    fn crops_the_chat_to_its_text() {
        let (width, height) = (40, 30);
        let mut points = vec![0; width * height * 4];
        for (x, y) in [(20, 12), (23, 14)] {
            points[(y * width + x) * 4 + 3] = 255;
        }
        let mut shot = Shot { kind: ONLY_CHAT, width, height, points };
        shot.keep_only_text();
        assert_eq!((shot.width, shot.height), (8 + 4 + 8, 8 + 3 + 8));
        assert_eq!(shot.points.len(), shot.width * shot.height * 4);
        assert_eq!(shot.points[(8 * shot.width + 8) * 4 + 3], 255);
    }

    /// `SAMP_DLLS` is a folder with the `samp.dll` of each version, in folders.
    #[test]
    #[ignore = "needs every samp.dll"]
    fn knows_every_samp() {
        let mut known = 0;
        for folder in std::fs::read_dir(std::env::var("SAMP_DLLS").unwrap()).unwrap() {
            let Ok(data) = std::fs::read(folder.unwrap().path().join(SAMP_DLL)) else { continue };
            // Its code is at the same place in the file as in the memory.
            let found: Vec<_> = VERSIONS
                .iter()
                .filter(|version| data[version.call..version.call + 5] == version.bytes)
                .collect();
            assert_eq!(found.len(), 1);
            // It reads its chat from there, with "mov eax" or "mov ecx".
            let chat = (0x1000_0000 + found[0].chat as u32).to_le_bytes();
            assert!(data.windows(4).filter(|bytes| *bytes == chat).count() > 50);
            assert!(print_function(&data, found[0].call).is_some());
            assert!(empty_end(&data).unwrap().1 >= LEAST_ROOM);
            known += 1;
        }
        assert!(known >= VERSIONS.len());
    }
}
