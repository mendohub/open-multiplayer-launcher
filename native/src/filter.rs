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
    pub languages: [bool; LANGUAGES.len()],
}

impl Filter {
    pub fn is_active(&self) -> bool {
        self.only_omp
            || self.only_samp
            || self.only_with_players
            || self.only_unlocked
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
            _ => self.only_unlocked = !self.only_unlocked,
        }
    }

    pub fn allows(&self, server: &Server) -> bool {
        (!self.only_omp || server.omp)
            && (!self.only_samp || !server.omp)
            && (!self.only_with_players || server.players > 0)
            && (!self.only_unlocked || !server.password)
            && (!self.languages.contains(&true) || self.allows_language(&server.language))
    }

    fn allows_language(&self, language: &str) -> bool {
        let language = language.to_lowercase();
        let chosen = LANGUAGES.iter().zip(self.languages).filter(|(_, chosen)| *chosen);
        chosen.flat_map(|(names, _)| *names).any(|name| {
            let name = name.to_lowercase();
            // Codes have to be a word: there is an "es" in "Indonesian".
            if name.len() <= 3 {
                language.split(|c: char| !c.is_alphanumeric()).any(|word| word == name)
            } else {
                language.contains(&name)
            }
        })
    }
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
    fn client_types_exclude_each_other() {
        let mut filter = Filter::default();
        filter.toggle(0);
        filter.toggle(1);
        assert!(filter.only_samp && !filter.only_omp);
        filter.toggle(1);
        assert!(!filter.is_active());
    }
}
