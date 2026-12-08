//! The game's text in the chosen language (Java: `net.minecraft.client.locale.Language`, PrimeCraft's).
//!
//! English (`/lang/en_US.lang` and `/lang/stats_US.lang`) is always read first, so a key another language leaves out
//! still reads in English. `/lang/languages.txt` lists the languages a player can choose, as `code=Name`; each one's
//! text is in `/lang/<code>.lang`. Every file is read as UTF-8 by Java's `Properties.load` ([`properties`]).
//!
//! Java read the files from the game's jar. Here they are built into the game from the repository's `assets/lang/`
//! (PrimeCraft's `en_US.lang`, `ru_RU.lang` and `languages.txt`, and b1.7.3's `stats_US.lang`), so the server and the
//! client have them without reading files. Java kept one `Language` for the whole game (`getInstance`); here whoever
//! shows text owns one ([`super::I18n`] on the client).

use super::format::{FormatError, format};
use super::properties;
use crate::stats::Translator;
use std::collections::HashMap;

/// A language file by its path in the Java game's resources, such as `/lang/en_US.lang`; `None` if there is none.
pub type Resources = fn(&str) -> Option<&'static str>;

/// The language files built into the game.
pub fn built_in(path: &str) -> Option<&'static str> {
    Some(match path {
        "/lang/languages.txt" => include_str!("../../../../assets/lang/languages.txt"),
        "/lang/en_US.lang" => include_str!("../../../../assets/lang/en_US.lang"),
        "/lang/stats_US.lang" => include_str!("../../../../assets/lang/stats_US.lang"),
        "/lang/ru_RU.lang" => include_str!("../../../../assets/lang/ru_RU.lang"),
        _ => return None,
    })
}

/// One language's text, and the list of languages to choose from.
#[derive(Clone, Debug)]
pub struct Language {
    resources: Resources,
    /// `languageRepository`: the current language's text over English's.
    repository: HashMap<String, String>,
    /// `languages`: code and own name, English first, then the rest by code.
    languages: Vec<(String, String)>,
    current: String,
}

impl Default for Language {
    fn default() -> Self {
        Self::new()
    }
}

impl Language {
    pub const DEFAULT: &'static str = "en_US";

    /// The game's languages, set to English (`Language.getInstance()` the first time).
    pub fn new() -> Self {
        Self::with_resources(built_in)
    }

    /// The languages of other files, as the Java game read another jar's.
    pub fn with_resources(resources: Resources) -> Self {
        let mut list = HashMap::new();
        load(&mut list, resources, "/lang/languages.txt");
        let mut languages = vec![(
            Self::DEFAULT.to_string(),
            list.get(Self::DEFAULT).cloned().unwrap_or_else(|| "English (US)".to_string()),
        )];
        let mut codes: Vec<&String> = list.keys().collect();
        codes.sort();
        for code in codes {
            // A `LinkedHashMap.put` of a key it has keeps the key's place.
            match languages.iter_mut().find(|(c, _)| c == code) {
                Some(entry) => entry.1 = list[code].clone(),
                None => languages.push((code.clone(), list[code].clone())),
            }
        }
        let mut language =
            Language { resources, repository: HashMap::new(), languages, current: Self::DEFAULT.to_string() };
        language.set_language(Self::DEFAULT);
        language
    }

    /// `getLanguages()`: the languages a player can choose, code and the language's own name, English first.
    pub fn get_languages(&self) -> &[(String, String)] {
        &self.languages
    }

    /// Whether `code` is one of [`get_languages`](Self::get_languages) (`getLanguages().containsKey`).
    pub fn has_language(&self, code: &str) -> bool {
        self.languages.iter().any(|(c, _)| c == code)
    }

    /// `getLanguage()`: the current language's code.
    pub fn get_language(&self) -> &str {
        &self.current
    }

    /// `setLanguage(code)`: switches to a language from the list; an unknown code falls back to English.
    pub fn set_language(&mut self, code: &str) {
        let code = if self.has_language(code) { code } else { Self::DEFAULT };
        let mut text = HashMap::new();
        load(&mut text, self.resources, "/lang/en_US.lang");
        load(&mut text, self.resources, "/lang/stats_US.lang");
        if code != Self::DEFAULT {
            load(&mut text, self.resources, &format!("/lang/{code}.lang"));
        }
        self.repository = text;
        self.current = code.to_string();
    }

    /// `getElement(id)`: the key's text, or the key itself where neither the language nor English has it.
    pub fn get_element<'a>(&'a self, id: &'a str) -> &'a str {
        self.repository.get(id).map_or(id, String::as_str)
    }

    /// `getElement(id, objects...)`: the key's text (or the key) through `String.format`, every argument a string.
    pub fn try_get_element_with(&self, id: &str, args: &[&str]) -> Result<String, FormatError> {
        format(self.get_element(id), args)
    }

    /// `getElement(id, objects...)`. Where Java's `String.format` threw (a text with a stray `%`), this gives the text
    /// unformatted and logs the reason; no text the game formats does that.
    pub fn get_element_with(&self, id: &str, args: &[&str]) -> String {
        self.try_get_element_with(id, args).unwrap_or_else(|e| {
            tracing::warn!("the text of {id} cannot be formatted: {e}");
            self.get_element(id).to_string()
        })
    }

    /// `has(id)`: whether the current language, or English under it, has text for the key.
    pub fn has(&self, id: &str) -> bool {
        self.repository.contains_key(id)
    }

    /// `getElementName(id)`: the text of `<id>.name`, or "" where there is none.
    pub fn get_element_name(&self, id: &str) -> &str {
        self.repository.get(&format!("{id}.name")).map_or("", String::as_str)
    }

    /// Every key the current language has text for, in no order.
    pub fn keys(&self) -> impl Iterator<Item = &str> {
        self.repository.keys().map(String::as_str)
    }

    /// The decimal separator of numbers shown in this language, such as the "," of "1,50 km" in Russian.
    ///
    /// Java's `DecimalFormat` took it from the machine's locale, whatever the game's language: a "," on a Russian
    /// Windows, a "." on an American one. Here it follows the game's language, which on the machines PrimeCraft is
    /// played on gives what Java gave: Russian writes a comma, English a point. (See docs/reports/WP19b.md.)
    pub fn decimal_separator(&self) -> char {
        decimal_separator(&self.current)
    }
}

/// The decimal separator a language writes: a comma for Russian, as the locale of a Russian Windows has it, and a
/// point for every other language the game has.
pub fn decimal_separator(code: &str) -> char {
    match code.split('_').next() {
        Some("ru") => ',',
        _ => '.',
    }
}

/// `Language.load`: one file's keys into `into`. A missing file is reported and left out, as Java printed "Missing
/// language file"; a malformed `\u` escape keeps the keys before it.
fn load(into: &mut HashMap<String, String>, resources: Resources, path: &str) {
    let Some(text) = resources(path) else {
        tracing::warn!("Missing language file {path}");
        return;
    };
    if let Err(e) = properties::load(into, text) {
        tracing::warn!("in language file {path}: {e}");
    }
}

impl Translator for Language {
    fn get(&self, key: &str) -> String {
        self.get_element(key).to_string()
    }

    fn get_with(&self, key: &str, args: &[&str]) -> String {
        self.get_element_with(key, args)
    }

    fn decimal_separator(&self) -> char {
        Language::decimal_separator(self)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn english_first_then_by_code() {
        let language = Language::new();
        let codes: Vec<&str> = language.get_languages().iter().map(|(c, _)| c.as_str()).collect();
        assert_eq!(codes, ["en_US", "ru_RU"]);
        assert_eq!(language.get_languages()[1].1, "Русский (Россия)");
    }

    #[test]
    fn russian_over_english() {
        let mut language = Language::new();
        assert_eq!(language.get_element("gui.done"), "Done");
        assert_eq!(language.get_element("no.such.key"), "no.such.key");
        assert_eq!(language.get_element("stat.walkOneCm"), "Distance Walked");
        language.set_language("ru_RU");
        assert_eq!(language.get_language(), "ru_RU");
        assert_eq!(language.get_element("gui.done"), "Готово");
        assert_eq!(language.decimal_separator(), ',');
        language.set_language("xx_XX");
        assert_eq!(language.get_language(), "en_US");
        assert_eq!(language.decimal_separator(), '.');
    }

    #[test]
    fn names_and_formats() {
        let language = Language::new();
        assert_eq!(language.get_element_name("tile.stone"), "Stone");
        assert_eq!(language.get_element_name("no.such"), "");
        assert_eq!(language.get_element_with("stat.unit.km", &["1.50"]), "1.50 km");
    }

    #[test]
    fn missing_files() {
        let language = Language::with_resources(|_| None);
        assert_eq!(language.get_languages(), [("en_US".to_string(), "English (US)".to_string())]);
        assert_eq!(language.get_element("gui.done"), "gui.done");
    }
}
