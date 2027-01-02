//! The messages that the client writes in the chat by itself (connecting, lost
//! connection, screenshots...), in the language of the launcher. The ones of the
//! server are not touched.
//!
//! Each text is replaced in its own place, so a translation cannot be longer
//! than the original. In SA-MP it is done in the memory of the game, and never in
//! its file. In `omp-client.dll`, in the copy that `omp_client.rs` makes.

use std::process::Child;

use log::info;

use crate::constants::SAMP_DLL;
use crate::errors::Result;
use crate::inject;
use crate::texts::Language;

/// In English, Spanish and Portuguese. What is between braces is a color, and
/// what starts with % is a value: the same ones, in the same order.
type Message = [&'static str; 3];

const SAMP: [Message; 31] = [
    // After "SA-MP" and its version.
    ["{FFFFFF}Started", "{FFFFFF}listo", "{FFFFFF}pronto"],
    ["Connecting to %s:%d...", "Conectando a %s:%d...", "Conectando a %s:%d..."],
    [
        "The server didn't respond. Retrying..",
        "El servidor no responde. Reintentando..",
        "O servidor não respondeu. Tentando...",
    ],
    [
        "Connected. Joining the game...",
        "Conectado. Entrando al juego..",
        "Conectado. Entrando no jogo...",
    ],
    ["Connected to {B9C9BF}%.64s", "Conectado a {B9C9BF}%.64s", "Conectado a {B9C9BF}%.64s"],
    [
        "You are banned from this server.",
        "Estás baneado de este servidor.",
        "Você foi banido deste servidor.",
    ],
    [
        "Server has accepted the connection.",
        "El servidor aceptó la conexión.",
        "O servidor aceitou a conexão.",
    ],
    [
        "The server is full. Retrying...",
        "Servidor lleno. Reintentando...",
        "Servidor cheio. Tentando...",
    ],
    [
        "Server closed the connection.",
        "El servidor cerró la conexión.",
        "O servidor fechou a conexão.",
    ],
    ["Wrong server password.", "Contraseña incorrecta.", "Senha incorreta."],
    [
        "Failed to initialize encryption.",
        "No se pudo iniciar el cifrado.",
        "Falha ao iniciar a criptografia.",
    ],
    [
        "CONNECTION REJECTED: Incorrect Version.",
        "CONEXIÓN RECHAZADA: Versión incorrecta.",
        "CONEXÃO RECUSADA: Versão incorreta.",
    ],
    [
        "CONNECTION REJECTED: Unacceptable NickName",
        "CONEXIÓN RECHAZADA: Nombre no permitido",
        "CONEXÃO RECUSADA: Nome não permitido",
    ],
    [
        "CONNECTION REJECTED: Bad mod version.",
        "CONEXIÓN RECHAZADA: Mod incorrecto.",
        "CONEXÃO RECUSADA: Mod incorreto.",
    ],
    [
        "CONNECTION REJECTED: Unable to allocate a player slot.",
        "CONEXIÓN RECHAZADA: No hay lugar para otro jugador.",
        "CONEXÃO RECUSADA: Não há lugar para outro jogador.",
    ],
    [
        "Please choose another nick between and 3-20 characters",
        "Elige otro nombre, de entre 3 y 20 caracteres",
        "Escolha outro nome, de 3 a 20 caracteres",
    ],
    ["Please use only a-z, A-Z, 0-9", "Usa solo a-z, A-Z, 0-9", "Use apenas a-z, A-Z, 0-9"],
    [
        "Use /quit to exit or press ESC and select Quit Game",
        "Escribe /quit o pulsa ESC y elige Salir del juego",
        "Digite /quit ou pressione ESC e escolha Sair",
    ],
    [
        "Returning to class selection after next death",
        "Volverás a elegir personaje al morir",
        "Você voltará a escolher o personagem ao morrer",
    ],
    ["NameTag Player Status: ON", "Estado en los nombres: SÍ", "Status nos nomes: SIM"],
    ["NameTag Player Status: OFF", "Estado en los nombres: NO", "Status nos nomes: NÃO"],
    [
        "Screenshot Taken - sa-mp-%03i.png",
        "Captura guardada - sa-mp-%03i.png",
        "Captura salva - sa-mp-%03i.png",
    ],
    ["Unable to save screenshot.", "No se guardó la captura.", "A captura não foi salva."],
    ["Valid fontsize: -3 to 5", "Tamaño válido: -3 a 5", "Tamanho válido: -3 a 5"],
    ["-> Frame Limiter: %u", "-> Límite de FPS: %u", "-> Limite de FPS: %u"],
    [
        "-> Frame Limiter: valid amounts are 20-90",
        "-> Límite de FPS: puede ser de 20 a 90",
        "-> Limite de FPS: pode ser de 20 a 90",
    ],
    ["-> Head movements disabled", "-> La cabeza no se mueve", "-> A cabeça não se move"],
    ["-> Head movements enabled", "-> La cabeza se mueve", "-> A cabeça se move"],
    ["-> InCar position saved", "-> Posición guardada", "-> Posição salva"],
    ["-> OnFoot position saved", "-> Posición guardada", "-> Posição salva"],
    [
        "Removed player %u due to error.",
        "Jugador %u quitado por error.",
        "Jogador %u removido: erro.",
    ],
];

/// The plugin looks for these two in SA-MP, erases them for a while, and writes
/// them again: both have to have the same ones.
const SHARED: [Message; 2] = [
    [
        "Lost connection to the server. Reconnecting..",
        "Conexión perdida. Reconectando...",
        "Conexão perdida. Reconectando...",
    ],
    ["The server is restarting..", "Reiniciando el servidor..", "Reiniciando o servidor..."],
];

const OMP: [Message; 8] = [
    [
        "Connected to an {8477B7}open.mp {A9C4E4}server.",
        "Conectado a un servidor {8477B7}open.mp",
        "Conectado a um servidor {8477B7}open.mp",
    ],
    [
        "This server is secured with {8477B7}open.mp {A9C4E4}protocol and packet encryption.",
        "Servidor protegido con el protocolo y el cifrado de paquetes de {8477B7}open.mp",
        "Servidor protegido com o protocolo e a criptografia de pacotes do {8477B7}open.mp",
    ],
    [
        "Disconnected from the server. Will attempt to reconnect in a few seconds.",
        "Desconectado del servidor. Se intentará reconectar en unos segundos.",
        "Desconectado do servidor. Tentando reconectar em alguns segundos.",
    ],
    // It writes these two over the ones of `SHARED` while it reconnects.
    ["Connnecting to the server..", "Volviendo a conectar...", "Conectando de novo..."],
    ["Network data has changed.", "Cambió la conexión de red", "A conexão de rede mudou."],
    [
        "Screenshot Taken - sa-mp-%07i.png",
        "Captura guardada - sa-mp-%07i.png",
        "Captura salva - sa-mp-%07i.png",
    ],
    // The plugin copies these two with a fixed length: the rest are spaces.
    [
        " - {8477B7}open.mp {FFFFFF}modification",
        " - modificación de {8477B7}open.mp     ",
        " - modificação do {8477B7}open.mp      ",
    ],
    [
        "{FFFFFF}Possible {FF3B3B}RCE {FFFFFF}attempt from currently connected server. \
         {FF3B3B}RCE Type: ",
        "{FFFFFF}Posible ataque de {FF3B3B}RCE {FFFFFF}desde el servidor conectado. \
         {FF3B3B}Tipo de RCE: ",
        "{FFFFFF}Possível ataque de {FF3B3B}RCE {FFFFFF}vindo do servidor atual. \
         {FF3B3B}Tipo do ataque: ",
    ],
];

/// What is said after a screenshot, with the path after it. It is told from the
/// folder of documents: the rest has the name of the user, and the chat is seen
/// in the next one.
const SAVED: Message = [
    "Screenshot saved in Documents\\",
    "Captura guardada en Documentos\\",
    "Captura salva em Documentos\\",
];
/// The same with the copies. The game changes the number if there are less.
const SAVED_WITH_COPIES: Message = [
    "3 screenshots saved in Documents\\",
    "3 capturas guardadas en Documentos\\",
    "3 capturas salvas em Documentos\\",
];

/// The text for `screenshots.rs`.
pub fn saved(copies: bool, language: Language) -> Vec<u8> {
    let message = if copies { &SAVED_WITH_COPIES } else { &SAVED };
    bytes(in_language(message, language))
}

/// The pause menu of `pause_menu.rs`: its title, its options in order, and what
/// is asked before closing the game, with both answers. The letters of the game do
/// not have ã nor õ.
const PAUSE_MENU: [Message; PAUSE_MENU_LEN] = [
    ["open.mp menu", "Menú de open.mp", "Menu do open.mp"],
    ["Continue", "Continuar", "Continuar"],
    ["Reconnect", "Reconectar", "Reconectar"],
    ["View map", "Ver mapa", "Ver mapa"],
    ["Options", "Opciones", "Ajustes"],
    ["Quit the game", "Salir del juego", "Sair do jogo"],
    [
        "Are you sure you want to quit the game?",
        "¿Seguro que quieres salir del juego?",
        "Quer mesmo sair do jogo?",
    ],
    ["No", "No", "Cancelar"],
    ["Yes", "Sí", "Sair"],
];
pub const PAUSE_MENU_LEN: usize = 9;

/// The texts for `pause_menu.rs`, as the menus of the game read them.
pub fn pause_menu(language: Language) -> [Vec<u8>; PAUSE_MENU_LEN] {
    PAUSE_MENU.map(|message| {
        let text = in_language(&message, language);
        text.chars().map(menu_letter).chain([0]).collect()
    })
}

/// The menus have their own numbers for the letters that are not in English.
fn menu_letter(letter: char) -> u8 {
    match letter {
        'í' => 0xa2,
        'ú' => 0xaa,
        '¿' => 0xaf,
        _ if letter.is_ascii() => letter as u8,
        _ => b'?',
    }
}

fn in_language(message: &Message, language: Language) -> &'static str {
    match language {
        Language::English => message[0],
        Language::Spanish => message[1],
        Language::Portuguese => message[2],
    }
}

/// One byte for each letter, which is how the chat reads them.
fn bytes(text: &str) -> Vec<u8> {
    text.chars().map(|letter| u8::try_from(letter).unwrap_or(b'?')).collect()
}

/// What to write in `data`, and where. A text that is not there, or whose
/// translation does not fit, stays as it is.
fn changes<'a>(
    data: &[u8],
    messages: impl IntoIterator<Item = &'a Message>,
    language: Language,
) -> Vec<(usize, Vec<u8>)> {
    let translation = match language {
        Language::English => return Vec::new(),
        Language::Spanish => 1,
        Language::Portuguese => 2,
    };
    let texts: Vec<_> = messages
        .into_iter()
        .map(|message| {
            let original = [message[0].as_bytes(), &[0]].concat();
            let mut text = bytes(message[translation]);
            text.resize(text.len().max(message[0].len()) + 1, 0);
            (original, text)
        })
        .collect();
    // All of them at once: the game is already starting.
    let mut first_letters = [false; 256];
    for (original, _) in &texts {
        first_letters[usize::from(original[0])] = true;
    }
    let mut changes = Vec::new();
    for (start, letter) in data.iter().enumerate() {
        if !first_letters[usize::from(*letter)] {
            continue;
        }
        let found = texts.iter().find(|(original, _)| data[start..].starts_with(original));
        let Some((original, text)) = found else { continue };
        // Texts start at multiples of 4, and what is left until the next one is
        // not used.
        let end = (start + original.len()).next_multiple_of(4);
        let rest = data.get(start + original.len()..end);
        let is_free = rest.is_some_and(|rest| rest.iter().all(|byte| *byte == 0));
        if text.len() <= original.len() || (is_free && start + text.len() <= end) {
            changes.push((start, text.clone()));
        }
    }
    changes
}

/// Translates the texts of the plugin, in the content of its file.
pub fn translate_omp(data: &mut [u8], language: Language) {
    for (start, text) in changes(data, OMP.iter().chain(&SHARED), language) {
        data[start..start + text.len()].copy_from_slice(&text);
    }
}

/// Translates the ones of the SA-MP that the game has already loaded.
pub fn translate_samp(game: &Child, language: Language) -> Result<()> {
    if language == Language::English {
        return Ok(());
    }
    let Some(samp) = inject::find_module(game, SAMP_DLL) else { return Ok(()) };
    let data = inject::read_library(game, samp)?;
    let changes = changes(&data, SAMP.iter().chain(&SHARED), language);
    for (start, text) in &changes {
        inject::write_constant(game, samp as usize + start, text)?;
    }
    info!("{} texts of {SAMP_DLL} are in the language of the launcher", changes.len());
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    const TRANSLATED: [Language; 2] = [Language::Spanish, Language::Portuguese];

    /// Colors and values, in order.
    fn marks(text: &str) -> Vec<&str> {
        let colors = text.match_indices('{').map(|(start, _)| (start, &text[start..start + 8]));
        let values = text.match_indices('%').map(|(start, _)| {
            let len = text[start..].find(|c: char| c.is_ascii_lowercase()).unwrap() + 1;
            (start, &text[start..start + len])
        });
        let mut marks: Vec<_> = colors.chain(values).collect();
        marks.sort();
        marks.into_iter().map(|(_, mark)| mark).collect()
    }

    #[test]
    fn translations_can_replace_the_originals() {
        for message in SAMP.iter().chain(&SHARED).chain(&OMP) {
            for text in &message[1..] {
                assert!(text.chars().all(|letter| u32::from(letter) < 256), "{text}");
                // Up to 3 more, if that place is free: see the test with the files.
                assert!(text.chars().count() <= message[0].len() + 3, "{text}");
                let (original, translated) = (marks(message[0]), marks(text));
                // A wrong value would close the game. The colors can be less.
                let values = |marks: &[&str]| -> Vec<String> {
                    marks.iter().filter(|m| m.starts_with('%')).map(|m| m.to_string()).collect()
                };
                assert_eq!(values(&original), values(&translated), "{text}");
                assert!(translated.iter().all(|mark| original.contains(mark)), "{text}");
            }
        }
        for message in &SHARED {
            // The plugin restores them with the length of the original, and looks
            // for them with "?" as any letter.
            assert!(message[1..].iter().all(|text| text.chars().count() <= message[0].len()));
            assert!(!message.concat().contains('?'));
        }
        for message in &OMP[6..] {
            for text in &message[1..] {
                assert_eq!(text.chars().count(), message[0].len(), "{text}");
            }
        }
    }

    #[test]
    fn the_pause_menu_has_letters_of_the_game() {
        for language in [Language::English, Language::Spanish, Language::Portuguese] {
            for (text, message) in pause_menu(language).iter().zip(&PAUSE_MENU) {
                let questions = in_language(message, language).matches('?').count();
                assert_eq!(text.iter().filter(|letter| **letter == b'?').count(), questions);
                assert!(text.ends_with(&[0]) && text.len() > 1);
            }
        }
    }

    #[test]
    fn replaces_only_what_fits() {
        const MESSAGES: [Message; 2] = [["abc", "de", "defgh"], ["xyz1", "uvw12", "u"]];
        let data = b"\0\0\0\0abc\0xyz1\0\0\0\0abcd";
        let changes = |language| changes(data, &MESSAGES, language);
        assert!(changes(Language::English).is_empty());
        let spanish = [(4, b"de\0\0".to_vec()), (8, b"uvw12\0".to_vec())];
        assert_eq!(changes(Language::Spanish), spanish);
        // There is another text where the first one would end.
        assert_eq!(changes(Language::Portuguese), [(8, b"u\0\0\0\0".to_vec())]);
        let used = b"xyz1\0\0\x01\0";
        assert!(super::changes(used, &MESSAGES, Language::Spanish).is_empty());
    }

    /// `SAMP_DLLS` is a folder with the `samp.dll` of each version, in folders,
    /// and `OMP_CLIENT` the path of the original plugin.
    #[test]
    #[ignore = "needs every samp.dll and omp-client.dll"]
    fn fits_in_every_client() {
        let check = |data: &[u8], messages: &[&Message], name: &str| {
            for message in messages {
                let original = [message[0].as_bytes(), &[0]].concat();
                let count = data.windows(original.len()).filter(|part| *part == original).count();
                // Some versions do not have all of them.
                println!("{name}: {count} {}", message[0]);
                for language in TRANSLATED {
                    let changes = changes(data, [*message], language);
                    assert_eq!(changes.len(), count, "{name}: {message:?}");
                }
            }
        };
        for folder in std::fs::read_dir(std::env::var("SAMP_DLLS").unwrap()).unwrap() {
            let path = folder.unwrap().path().join(SAMP_DLL);
            let Ok(data) = std::fs::read(&path) else { continue };
            let messages: Vec<_> = SAMP.iter().chain(&SHARED).collect();
            check(&data, &messages, &path.to_string_lossy());
            assert!(changes(&data, messages, Language::Spanish).len() > 25);
        }
        let data = std::fs::read(std::env::var("OMP_CLIENT").unwrap()).unwrap();
        check(&data, &OMP.iter().chain(&SHARED).collect::<Vec<_>>(), "omp-client.dll");
        let all = changes(&data, OMP.iter().chain(&SHARED), Language::Spanish);
        assert_eq!(all.len(), OMP.len() + SHARED.len());
    }
}
