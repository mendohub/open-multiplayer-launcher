//! The pause menu of the game with only what is used in SA-MP: continue,
//! reconnect, map, options, and quit.
//!
//! The game keeps its menus in a table. It is changed before `omp-client.dll` is
//! loaded, because the plugin makes its own copy of it and the game uses that one.
//! To reconnect, the plugin already has a function, which it only uses when its
//! own launcher asks for it: the new option calls it.

use std::process::Child;

use log::info;

use crate::client_texts;
use crate::constants::OMP_CLIENT_DLL;
use crate::errors::*;
use crate::inject::{self, go, Patch};
use crate::texts::Language;

/// What each menu takes in the table.
const MENU_LEN: usize = 0xe2;
/// One of the places where the game has the address of the options of the first
/// menu. The table starts at 0x8ce008, but ModLoader moves it when it is loaded,
/// and changes all of them.
const ITEMS_ADDRESS: usize = 0x57345a;
/// Inside of a menu, after its name: the option of the menu it comes from, which
/// is selected again when the player goes back, and then its options.
const CAME_FROM: usize = 9;
const ITEMS: usize = 10;
const ITEM_LEN: usize = 18;
const ITEM_COUNT: usize = 12;

const MAP: u8 = 5;
const OPTIONS: u8 = 33;
const QUIT: u8 = 35;
const PAUSE: u8 = 41;

/// What an option does.
const OPEN_MENU: u8 = 5;
const RESUME: u8 = 54;
/// The game draws this number as the one before, and none of its options uses it.
const RECONNECT: u8 = 38;

/// End of the code of the game, which is empty. The rest is for `camera.rs`.
pub const SPACE: usize = 0x857fa0;
/// Where the code of `reconnect_code` goes, after the one of `TEXT_CODE`.
const RECONNECT_CODE: usize = SPACE + TEXT_CODE.len();

/// The function of the game that finds a text by its name.
const FIND_TEXT: usize = 0x6a0050;
/// What the menus call instead. A name that starts with 1 is not a name: the
/// place of the text comes after it.
const TEXT_CODE: [u8; 19] = {
    let [a, b, c, d] = (FIND_TEXT as u32).wrapping_sub(SPACE as u32 + 13).to_le_bytes();
    [
        0x8b, 0x44, 0x24, 0x04, // mov eax, [esp + 4]
        0x80, 0x38, 0x01, // cmp byte ptr [eax], 1
        0x0f, 0x85, a, b, c, d, // jne FIND_TEXT
        0x8b, 0x40, 0x01, // mov eax, [eax + 1]
        0xc2, 0x04, 0x00, // ret 4
    ]
};
/// The calls to `FIND_TEXT` for the title of a menu, its question, its options,
/// and how wide each option is for the mouse.
const TEXT_CALLS: [(usize, [u8; 5]); 4] = [
    (0x579688, [0xe8, 0xc3, 0x69, 0x12, 0x00]),
    (0x579824, [0xe8, 0x27, 0x68, 0x12, 0x00]),
    (0x579d73, [0xe8, 0xd8, 0x62, 0x12, 0x00]),
    (0x57fe2f, [0xe8, 0x1c, 0x02, 0x12, 0x00]),
];

/// The game looks for what an option does in two lists: in this place of the
/// first one, which place of the second one has the code of `RECONNECT`.
const RECONNECT_CASE: usize = 0x57d4dc + (RECONNECT as usize - 6);
const UNUSED_CASE: u8 = 7;
const CASES: usize = 0x57d454;
/// The second list cannot grow, but 4 of the 8 bytes that are not used after both
/// are also a place of it.
const FREE_CASE: usize = 0x57d518;
/// Nothing hurts the player until it appears again, as SA-MP does before the first
/// time. Without it, the damage of a fall while the connection is opened is sent
/// too soon, and then the server ignores the player.
const PROTECT_CODE: [u8; 16] = [
    0xa1, 0xf0, 0xf5, 0xb6, 0x00, // mov eax, [0xb6f5f0]: the player
    0x85, 0xc0, // test eax, eax
    0x74, 0x07, // je the end
    0x81, 0x48, 0x40, 0x00, 0x00, 0xfc, 0x00, // or dword ptr [eax + 0x40], 0xfc0000
];
/// What `RESUME` does, which ends the function: it closes the menu.
const CLOSE_MENU: usize = 0x57d25d;

/// The part of `omp-client.dll` that reconnects when it is asked to, from its
/// start: it writes in the chat, and then closes the connection and opens it
/// again in two seconds. Only for the build that `omp_client.rs` knows.
const OMP_RECONNECT: usize = 0x4121c;
const OMP_RECONNECT_LEN: usize = 26;

/// A change in the game: where, what is there, and what goes instead.
struct Change {
    address: usize,
    original: Vec<u8>,
    replacement: Vec<u8>,
}

impl Change {
    fn new(address: usize, original: &[u8], replacement: &[u8]) -> Self {
        Self { address, original: original.to_vec(), replacement: replacement.to_vec() }
    }
}

/// All of them, or none.
fn make(game: &Child, changes: &[Change]) -> Result<()> {
    let patches: Vec<_> = changes
        .iter()
        .map(|change| Patch {
            address: change.address,
            original: &change.original,
            replacement: change.replacement.as_slice().into(),
        })
        .collect();
    inject::apply_all(game, &patches)
}

/// Something to choose in a menu.
fn item(action: u8, name: &[u8], target: u8, place: (i16, i16)) -> [u8; ITEM_LEN] {
    const NORMAL: u8 = 11;
    const CENTERED: u8 = 3;
    let mut item = [0; ITEM_LEN];
    item[0] = action;
    item[1..1 + name.len()].copy_from_slice(name);
    item[9] = NORMAL;
    item[10] = target;
    // With zeros, it goes below the one before.
    item[12..14].copy_from_slice(&place.0.to_le_bytes());
    item[14..16].copy_from_slice(&place.1.to_le_bytes());
    item[16] = CENTERED;
    item
}

fn items(items: &[[u8; ITEM_LEN]]) -> Vec<u8> {
    let mut bytes = items.concat();
    bytes.resize(ITEM_LEN * ITEM_COUNT, 0);
    bytes
}

/// The name of a text that is there: see `TEXT_CODE`.
fn text_at(address: usize) -> [u8; 8] {
    let mut name = [0; 8];
    name[0] = 1;
    name[1..5].copy_from_slice(&(address as u32).to_le_bytes());
    name
}

/// The pause menu of the game.
fn original_items() -> Vec<u8> {
    items(&[
        item(RESUME, b"FEP_RES", 0, (320, 140)),
        item(OPEN_MENU, b"FEH_SGA", 1, (0, 0)),
        item(OPEN_MENU, b"FEH_MAP", MAP, (0, 0)),
        item(OPEN_MENU, b"FEP_STA", 0, (0, 0)),
        item(OPEN_MENU, b"FEH_BRI", 2, (0, 0)),
        item(OPEN_MENU, b"FEP_OPT", OPTIONS, (0, 0)),
        item(OPEN_MENU, b"FEP_QUI", QUIT, (0, 0)),
    ])
}

/// The changes in the menus. `menus` is where their table is, and `texts` where
/// each one of `client_texts::pause_menu` is.
fn menu_changes(
    menus: usize,
    texts: [usize; client_texts::PAUSE_MENU_LEN],
    reconnects: bool,
) -> Vec<Change> {
    let [title, resume, reconnect, map, options, quit, question, no, yes] = texts.map(text_at);
    let mut new = vec![item(RESUME, &resume, 0, (320, 160))];
    if reconnects {
        new.push(item(RECONNECT, &reconnect, 0, (0, 0)));
    }
    new.push(item(OPEN_MENU, &map, MAP, (0, 0)));
    new.push(item(OPEN_MENU, &options, OPTIONS, (0, 0)));
    new.push(item(OPEN_MENU, &quit, QUIT, (0, 0)));

    let mut changes = vec![Change::new(SPACE, &[0; TEXT_CODE.len()], &TEXT_CODE)];
    for (call, original) in TEXT_CALLS {
        changes.push(Change::new(call, &original, &go(0xe8, call, SPACE)));
    }
    let menu = |number: u8| menus + usize::from(number) * MENU_LEN;
    changes.push(Change::new(menu(PAUSE) + ITEMS, &original_items(), &items(&new)));
    for (target, original) in [(MAP, 2), (OPTIONS, 5), (QUIT, 6)] {
        let place = new.iter().position(|item| item[0] == OPEN_MENU && item[10] == target);
        let place = place.unwrap_or_default() as u8;
        changes.push(Change::new(menu(target) + CAME_FROM, &[original], &[place]));
    }
    changes.push(Change::new(menu(PAUSE), b"FET_PAU\0", &title));
    changes.push(Change::new(menu(QUIT), b"FET_QG\0\0", &quit));
    let names: [(&[u8; 8], _); 3] =
        [(b"FEQ_SRE\0", question), (b"FEM_NO\0\0", no), (b"FEM_YES\0", yes)];
    for (index, (original, name)) in names.iter().enumerate() {
        let place = menu(QUIT) + ITEMS + index * ITEM_LEN + 1;
        changes.push(Change::new(place, *original, name));
    }
    changes
}

/// Changes the menu of a game that has just been opened, before the plugin.
/// `reconnects`: `connect` will be called with the plugin loaded.
pub fn apply(game: &Child, reconnects: bool, language: Language) -> Result<()> {
    let items = u32::from_le_bytes(inject::read(game, ITEMS_ADDRESS)?) as usize;
    let menus = items.wrapping_sub(ITEMS);
    let texts = client_texts::pause_menu(language);
    let mut start = inject::leave(game, &texts.concat())?;
    let texts = texts.map(|text| {
        let place = start;
        start += text.len();
        place
    });
    make(game, &menu_changes(menus, texts, reconnects))
}

/// What the new option does, from what the plugin has in `OMP_RECONNECT`, which
/// is at `start`. None if it is not the expected code.
fn reconnect_code(start: usize, plugin: &[u8; OMP_RECONNECT_LEN]) -> Option<Vec<u8>> {
    // mov ecx, chat; push text; push color; call print; call reconnect
    let calls = [16, 21];
    let is_known = plugin.starts_with(&[0x8b, 0x0d])
        && plugin[6] == 0x68
        && plugin[11..16] == [0x68, 0xff, 0xe4, 0xc4, 0xa9]
        && calls.iter().all(|call| plugin[*call] == 0xe8);
    if !is_known {
        return None;
    }
    let mut code = [&PROTECT_CODE, &plugin[..calls[0]]].concat();
    for call in calls {
        let distance = u32::from_le_bytes(plugin[call + 1..call + 5].try_into().ok()?);
        let function = (start + call + 5).wrapping_add(distance as usize);
        code.extend(go(0xe8, RECONNECT_CODE + code.len(), function));
    }
    code.extend(go(0xe9, RECONNECT_CODE + code.len(), CLOSE_MENU));
    Some(code)
}

/// The code first, and what leads to it at the end: the game is already running.
fn reconnect_changes(code: &[u8]) -> [Change; 3] {
    let case = ((FREE_CASE - CASES) / 4) as u8;
    [
        Change::new(RECONNECT_CODE, &vec![0; code.len()], code),
        Change::new(FREE_CASE, &[0x90; 4], &(RECONNECT_CODE as u32).to_le_bytes()),
        Change::new(RECONNECT_CASE, &[UNUSED_CASE], &[case]),
    ]
}

/// Makes the option to reconnect work, with the plugin already loaded.
pub fn connect(game: &Child) -> Result<()> {
    let plugin = inject::find_module(game, OMP_CLIENT_DLL).ok_or_else(|| {
        LauncherError::Injection(format!("{OMP_CLIENT_DLL} was not found in the game"))
    })?;
    let start = plugin as usize + OMP_RECONNECT;
    let code = reconnect_code(start, &inject::read(game, start)?)
        .ok_or_else(|| LauncherError::Injection(format!("unexpected code in {OMP_CLIENT_DLL}")))?;
    make(game, &reconnect_changes(&code))?;
    info!("The pause menu can reconnect");
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    /// The table of the menus, where it is without ModLoader.
    const MENUS: usize = 0x8ce008;
    const SPACE_END: usize = 0x858000;
    const TEXTS: [usize; client_texts::PAUSE_MENU_LEN] = [0x100; client_texts::PAUSE_MENU_LEN];
    /// As it is in the plugin, loaded in 0x10000000.
    const PLUGIN: [u8; OMP_RECONNECT_LEN] = [
        0x8b, 0x0d, 0x88, 0xad, 0x1d, 0x10, 0x68, 0xf0, 0x08, 0x15, 0x10, 0x68, 0xff, 0xe4, 0xc4,
        0xa9, 0xe8, 0xbf, 0x2e, 0xfc, 0xff, 0xe8, 0x1a, 0x44, 0xfc, 0xff,
    ];

    fn code() -> Vec<u8> {
        reconnect_code(0x1000_0000 + OMP_RECONNECT, &PLUGIN).unwrap()
    }

    fn menu(changes: &[Change]) -> Vec<Vec<u8>> {
        let address = MENUS + usize::from(PAUSE) * MENU_LEN + ITEMS;
        let menu = changes.iter().find(|change| change.address == address).unwrap();
        let items = menu.replacement.chunks(ITEM_LEN).map(<[u8]>::to_vec);
        items.take_while(|item| item[0] != 0).collect()
    }

    /// Where a call or a jump of that code goes.
    fn target(from: usize, code: &[u8]) -> usize {
        let distance = u32::from_le_bytes(code[1..5].try_into().unwrap());
        (from as u32 + 5).wrapping_add(distance) as usize
    }

    #[test]
    fn replaces_what_it_checks() {
        for change in menu_changes(MENUS, TEXTS, true).iter().chain(&reconnect_changes(&code())) {
            assert_eq!(change.original.len(), change.replacement.len(), "{:#x}", change.address);
        }
        assert!(RECONNECT_CODE + code().len() <= SPACE_END);
        assert_eq!((FREE_CASE - CASES) % 4, 0);
    }

    #[test]
    fn goes_back_to_the_option_that_was_chosen() {
        for reconnects in [true, false] {
            let changes = menu_changes(MENUS, TEXTS, reconnects);
            let items = menu(&changes);
            assert_eq!(items.len(), if reconnects { 5 } else { 4 });
            assert_eq!(items.iter().any(|item| item[0] == RECONNECT), reconnects);
            for target in [MAP, OPTIONS, QUIT] {
                let address = MENUS + usize::from(target) * MENU_LEN + CAME_FROM;
                let change = changes.iter().find(|change| change.address == address).unwrap();
                let item = &items[usize::from(change.replacement[0])];
                assert_eq!((item[0], item[10]), (OPEN_MENU, target));
            }
        }
    }

    #[test]
    fn calls_the_plugin_and_closes_the_menu() {
        let code = code();
        let (protect, code) = code.split_at(PROTECT_CODE.len());
        assert_eq!(protect, PROTECT_CODE);
        assert_eq!(code[..16], PLUGIN[..16]);
        let start = RECONNECT_CODE + PROTECT_CODE.len();
        assert_eq!(target(start + 16, &code[16..]), 0x1000_40f0);
        assert_eq!(target(start + 21, &code[21..]), 0x1000_5650);
        assert_eq!(target(start + 26, &code[26..]), CLOSE_MENU);
        assert_eq!(target(SPACE + 8, &TEXT_CODE[8..]), FIND_TEXT);
        for (call, original) in TEXT_CALLS {
            assert_eq!(target(call, &original), FIND_TEXT);
        }
        let mut other = PLUGIN;
        other[11] = 0x6a;
        assert_eq!(reconnect_code(0x1000_0000, &other), None);
    }

    /// `GTA_SA_EXE` is the path of an unpacked 1.0 US, and `OMP_CLIENT` the one of
    /// the original plugin.
    #[test]
    #[ignore = "needs the game and omp-client.dll"]
    fn knows_the_menu_of_the_game() {
        let exe = std::fs::read(std::env::var("GTA_SA_EXE").unwrap()).unwrap();
        for change in menu_changes(MENUS, TEXTS, true).iter().chain(&reconnect_changes(&code())) {
            // How much sooner it is in the file. The empty end of the code is not there.
            let sooner = match change.address {
                ..SPACE => 0x400c00,
                MENUS.. => 0x402400,
                _ => continue,
            };
            let is_known = exe[change.address - sooner..].starts_with(&change.original);
            assert!(is_known, "{:#x}", change.address);
        }
        let items = (MENUS + ITEMS) as u32;
        assert!(exe[ITEMS_ADDRESS - 0x400c00..].starts_with(&items.to_le_bytes()));
        let plugin = std::fs::read(std::env::var("OMP_CLIENT").unwrap()).unwrap();
        // Its code is 0xc00 bytes sooner in the file.
        assert!(plugin[OMP_RECONNECT - 0xc00..].starts_with(&PLUGIN));
    }
}
