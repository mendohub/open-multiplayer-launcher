//! Servers send their texts in the code page of their owner without saying
//! which, and the public list passes them on as if they were always Latin.

use chardetng::EncodingDetector;
use encoding_rs::*;

/// Decodes text from a server. `language` is the one it says to speak, which
/// settles the texts that are too short to tell their code page.
pub fn decode(bytes: &[u8], language: &str) -> String {
    match std::str::from_utf8(bytes) {
        Ok(text) => repair_utf8(text.to_owned()),
        Err(_) => code_page(bytes, language).decode_without_bom_handling(bytes).0.into_owned(),
    }
}

/// Fixes a text of the public list that was decoded as Latin when it was not.
pub fn repair(text: &str, language: &str) -> String {
    if text.is_ascii() {
        return text.to_owned();
    }
    original_bytes(text).map_or_else(|| text.to_owned(), |bytes| decode(&bytes, language))
}

/// Undoes UTF-8 that was read as Latin and encoded again.
fn repair_utf8(mut text: String) -> String {
    while !text.is_ascii() {
        match original_bytes(&text).map(String::from_utf8) {
            Some(Ok(original)) => text = original,
            _ => break,
        }
    }
    text
}

fn original_bytes(text: &str) -> Option<Vec<u8>> {
    for encoding in [WINDOWS_1252, WINDOWS_1254] {
        let (bytes, _, unmappable) = encoding.encode(text);
        if !unmappable {
            return Some(bytes.into_owned());
        }
    }
    text.chars().map(|c| u8::try_from(u32::from(c)).ok()).collect()
}

fn code_page(bytes: &[u8], language: &str) -> &'static Encoding {
    // In these code pages the letters are above 0xC0, and most of the symbols
    // below are the same ones in all of them.
    let is_letter = |byte: &u8| *byte >= 0xc0;
    let letters = bytes.iter().filter(|byte| is_letter(byte)).count();
    let longest_run = bytes.split(|byte| !is_letter(byte)).map(<[u8]>::len).max().unwrap_or(0);
    let inside_latin_word = longest_run == 1
        && bytes.windows(2).any(|pair| {
            (is_letter(&pair[0]) && pair[1].is_ascii_lowercase())
                || (is_letter(&pair[1]) && pair[0].is_ascii_lowercase())
        });

    let hint = language_code_page(language);
    match hint {
        Some(encoding) if encoding == GBK => return detect_chinese(bytes),
        Some(encoding) if encoding == WINDOWS_1251 && !inside_latin_word => return encoding,
        _ => {}
    }
    let is_latin = |encoding: &'static Encoding| {
        [WINDOWS_1250, WINDOWS_1251, WINDOWS_1252, WINDOWS_1254, WINDOWS_1257].contains(&encoding)
    };
    // Latin languages do not put so many accented letters together.
    if longest_run >= 3 && hint.is_none_or(is_latin) {
        return WINDOWS_1251;
    }
    match hint {
        _ if letters == 0 => WINDOWS_1252,
        Some(encoding) if encoding != WINDOWS_1251 => encoding,
        _ if inside_latin_word || letters == 1 => WINDOWS_1252,
        _ => detect(bytes, None),
    }
}

fn detect_chinese(bytes: &[u8]) -> &'static Encoding {
    let encoding = detect(bytes, Some(b"cn"));
    if encoding == BIG5 {
        BIG5
    } else {
        GBK
    }
}

fn detect(bytes: &[u8], country: Option<&[u8]>) -> &'static Encoding {
    let mut detector = EncodingDetector::new();
    detector.feed(bytes, true);
    detector.guess(country, false)
}

fn language_code_page(language: &str) -> Option<&'static Encoding> {
    let language = language.trim().to_lowercase();
    let known: [(&[&str], &'static Encoding); 10] = [
        (&["ru", "ру", "ukr", "укр", "bulg", "бълг"], WINDOWS_1251),
        (&["esp", "spa", "port", "pt", "bra", "fr", "ger", "deu", "ita"], WINDOWS_1252),
        (&["pol", "pl", "hun", "mag", "cz", "če", "rom", "ro", "hrv", "cro", "slo"], WINDOWS_1250),
        (&["tur", "tür", "tr"], WINDOWS_1254),
        (&["lit", "liet", "lt", "latv"], WINDOWS_1257),
        (&["greek", "gr", "ελ"], WINDOWS_1253),
        (&["arab", "عر"], WINDOWS_1256),
        (&["viet", "vn"], WINDOWS_1258),
        (&["thai"], WINDOWS_874),
        (&["chin", "cn", "zh", "中"], GBK),
    ];
    let mut matching =
        known.iter().filter(|(names, _)| names.iter().any(|name| language.starts_with(name)));
    matching.next().map(|(_, encoding)| *encoding)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn uses_the_language_for_short_texts() {
        assert_eq!(decode(b"Trinity Roleplay  \xb92", "Russian"), "Trinity Roleplay  №2");
        let (bytes, _, _) = WINDOWS_1251.encode("Marti Online | Сервер: 01");
        assert_eq!(decode(&bytes, "RU"), "Marti Online | Сервер: 01");
        assert_eq!(decode(b"Rol en espa\xf1ol", "Español"), "Rol en español");
    }

    #[test]
    fn repairs_the_public_list() {
        assert_eq!(repair("Marti Online | Ñåðâåð: 01", "Russian"), "Marti Online | Сервер: 01");
        assert_eq!(repair("LA-RP Roleplay | EspaÃƒÂ±ol", "Spanish"), "LA-RP Roleplay | Español");
        assert_eq!(repair("Trinity ¹1", "Russian"), "Trinity №1");
        assert_eq!(repair("ÑÑÑÐ Mobile", "EN"), "СССР Mobile");
        assert_eq!(repair("Äàëüíîáîéùèêè • (Áîíóñ!)", "RU/UA"), "Дальнобойщики • (Бонус!)");
        assert_eq!(repair("SILE | Ñåğâåğ", "Russia"), "SILE | Сервер");
    }

    #[test]
    fn keeps_correct_texts() {
        for text in
            ["Los Santos Roleplay", "¡Entra a rolear! Español", "Сервер", "™ • «ñ»", "日本", "© ×2"]
        {
            assert_eq!(repair(text, "Spanish"), text);
            assert_eq!(decode(text.as_bytes(), "Spanish"), text);
        }
    }

    #[test]
    fn keeps_latin_texts_of_servers_that_speak_russian() {
        let text = "Feliz Año Nuevo";
        assert_eq!(repair(text, "Russian · English · Español"), text);
        assert_eq!(repair("» HG «", "Ex-Yu"), "» HG «");
    }

    /// Prints what changes in a real list: `SERVERS=file cargo test -- --nocapture real`
    #[test]
    fn real_list() {
        let Ok(file) = std::env::var("SERVERS") else { return };
        let list: serde_json::Value =
            serde_json::from_slice(&std::fs::read(file).unwrap()).unwrap();
        for server in list.as_array().unwrap() {
            let core = &server["core"];
            let (language, name) = (core["la"].as_str().unwrap(), core["hn"].as_str().unwrap());
            let mode = core["gm"].as_str().unwrap();
            for text in [name, mode, language] {
                if !text.is_ascii() {
                    println!(
                        "[{}] {text}  =>  {}",
                        repair(language, language),
                        repair(text, language)
                    );
                }
            }
        }
    }
}
