//! What the filter window lets through.

use crate::net::Server;

/// How servers write each language, in the order of `Language::language_names`.
const LANGUAGES: [&[&str]; 23] = [
    &["English", "EN", "Eng"],
    &["Arabic", "العربية"],
    &["Czech", "CZ", "Čeština"],
    &["Chinese", "CN", "ZH", "中文"],
    &["Bulgarian", "BG", "Български"],
    &["Dutch", "NL", "Nederlands"],
    &["French", "FR", "Français"],
    &["Georgian", "KA", "GEO", "ქართული"],
    &["German", "DE", "GER", "Deutsch"],
    &["Greek", "EL", "Ελληνικά"],
    &["Hungarian", "HU", "Magyar"],
    &["Indonesian", "ID", "Bahasa Indonesia"],
    &["Italian", "IT", "Italiano"],
    &["Lithuanian", "LT", "Lietuvių"],
    &["Polish", "PL", "Polski"],
    &["Portuguese", "PT", "BR", "Português", "Portugues"],
    &["Romanian", "RO", "Română"],
    &["Russian", "RU", "RUS", "Русский"],
    &["Spanish", "ES", "Español", "Espanol"],
    &["Swedish", "SV", "Svenska"],
    &["Turkish", "TR", "Türkçe"],
    &["Ukrainian", "UK", "Українська"],
    &["Vietnamese", "VI", "Viet Nam", "Tiếng Việt"],
];

#[derive(Default)]
pub struct Filter {
    pub only_omp: bool,
    pub only_samp: bool,
    pub only_with_players: bool,
    pub only_unlocked: bool,
    pub only_with_room: bool,
    pub languages: [bool; LANGUAGES.len()],
    /// The ones that were written instead of chosen. Any of them is enough.
    written: Vec<Written>,
}

enum Written {
    /// One of `LANGUAGES`.
    Known(usize),
    Text(String),
}

impl Filter {
    pub fn is_active(&self) -> bool {
        self.only_omp
            || self.only_samp
            || self.only_with_players
            || self.only_unlocked
            || self.only_with_room
            || !self.written.is_empty()
            || self.languages.contains(&true)
    }

    pub fn toggle(&mut self, option: i32) {
        match option {
            0 => {
                self.only_omp = !self.only_omp;
                // Both together would leave the list empty.
                self.only_samp = false;
            }
            1 => {
                self.only_samp = !self.only_samp;
                self.only_omp = false;
            }
            2 => self.only_with_players = !self.only_with_players,
            3 => self.only_unlocked = !self.only_unlocked,
            _ => self.only_with_room = !self.only_with_room,
        }
    }

    /// Languages with commas between them. `names` are the ones that the user
    /// reads, as the servers do not write "Inglés".
    pub fn write_languages(&mut self, text: &str, names: &[&str]) {
        let texts = text.split(',').map(plain).filter(|text| !text.is_empty());
        self.written = texts
            .map(|text| {
                let is_known = |index: &usize| {
                    names.get(*index).is_some_and(|name| plain(name) == text)
                        || LANGUAGES[*index].iter().any(|name| plain(name) == text)
                };
                (0..LANGUAGES.len()).find(is_known).map_or(Written::Text(text), Written::Known)
            })
            .collect();
    }

    pub fn allows(&self, server: &Server) -> bool {
        (!self.only_omp || server.omp)
            && (!self.only_samp || !server.omp)
            && (!self.only_with_players || server.players > 0)
            && (!self.only_unlocked || !server.password)
            && (!self.only_with_room || server.players < server.max_players)
            && (!self.languages.contains(&true) || self.allows_language(&server.language))
            && (self.written.is_empty() || self.allows_written(&server.language))
    }

    fn allows_language(&self, language: &str) -> bool {
        self.languages
            .iter()
            .enumerate()
            .any(|(index, chosen)| *chosen && speaks(&language.to_lowercase(), index))
    }

    fn allows_written(&self, language: &str) -> bool {
        self.written.iter().any(|written| match written {
            Written::Known(index) => speaks(&language.to_lowercase(), *index),
            Written::Text(text) => plain(language).contains(text.as_str()),
        })
    }
}

/// Whether one of `LANGUAGES` is in what a server wrote, in lowercase.
fn speaks(language: &str, index: usize) -> bool {
    LANGUAGES[index].iter().any(|name| {
        let name = name.to_lowercase();
        // Codes have to be a word: there is an "es" in "Indonesian".
        if name.len() <= 3 {
            language.split(|c: char| !c.is_alphanumeric()).any(|word| word == name)
        } else {
            language.contains(&name)
        }
    })
}

/// To find "Inglés" when it is written as "ingles".
fn plain(text: &str) -> String {
    let letters = text.trim().chars().flat_map(char::to_lowercase);
    letters
        .map(|letter| match letter {
            'á' | 'à' | 'â' | 'ã' => 'a',
            'é' | 'ê' => 'e',
            'í' => 'i',
            'ó' | 'ô' | 'õ' => 'o',
            'ú' | 'ü' => 'u',
            'ç' => 'c',
            'ñ' => 'n',
            letter => letter,
        })
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn finds_languages_by_name_and_code() {
        let mut filter = Filter::default();
        filter.languages[18] = true;
        for language in ["Español", "ES", "español / english", "Spanish", "es-AR"] {
            assert!(filter.allows_language(language), "{language}");
        }
        for language in ["Indonesian", "Vietnamese", "English", "", "-"] {
            assert!(!filter.allows_language(language), "{language}");
        }
    }

    #[test]
    fn finds_written_languages() {
        let names = crate::texts::Language::Spanish.language_names();
        let allows = |text: &str, language: &str| {
            let mut filter = Filter::default();
            filter.write_languages(text, &names);
            filter.allows_written(language)
        };
        // By its name in the launcher, its code, or a part of what the server says.
        for text in ["ingles", "Inglés", "EN", "english", "engl", "ruso, inglés"] {
            assert!(allows(text, "English"), "{text}");
        }
        assert!(allows("esp", "ESP v6.3.27") && allows("espan", "Español"));
        assert!(!allows("es", "Indonesian") && !allows("ruso", "English"));

        let mut filter = Filter::default();
        filter.write_languages(" , ", &names);
        assert!(!filter.is_active());
        filter.write_languages("ruso", &names);
        assert!(filter.is_active());
    }

    #[test]
    fn client_types_exclude_each_other() {
        let mut filter = Filter::default();
        filter.toggle(0);
        filter.toggle(1);
        assert!(filter.only_samp && !filter.only_omp);
        filter.toggle(1);
        assert!(!filter.is_active());
    }
}
