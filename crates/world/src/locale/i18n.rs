//! `I18n`: the game's text, looked up by key in the current language (Java: `net.minecraft.locale.I18n`).
//!
//! Java's `I18n` was a static front to the one `Language`. Here it owns its language, and whoever shows text keeps
//! one: the client keeps the game's (`pc_client::game::play::Play::i18n`), and the options switch it
//! (`Options.lang`). It is also the [`Translator`] the stats read their names and units through.

use super::language::Language;
use crate::stats::Translator;
use std::ops::{Deref, DerefMut};

/// The names containers give themselves, in English, which multiplayer servers send too, with the keys they are shown
/// through (`CONTAINER_KEYS`).
const CONTAINER_KEYS: [(&str, &str); 7] = [
    ("Inventory", "container.inventory"),
    ("Crafting", "container.crafting"),
    ("Chest", "container.chest"),
    ("Large chest", "container.chestDouble"),
    ("Furnace", "container.furnace"),
    ("Trap", "container.dispenser"),
    ("Minecart", "container.minecart"),
];

/// The game's text in the current language.
#[derive(Clone, Debug, Default)]
pub struct I18n {
    pub language: Language,
}

impl I18n {
    /// The game's languages, in English.
    pub fn new() -> Self {
        Self { language: Language::new() }
    }

    /// `I18n.get(id)`: the key's text, or the key itself.
    pub fn get<'a>(&'a self, id: &'a str) -> &'a str {
        self.language.get_element(id)
    }

    /// `I18n.get(id, objects...)`: the key's text through `String.format`, every argument already a string (Java's
    /// `%s` turned each into one).
    pub fn get_with(&self, id: &str, args: &[&str]) -> String {
        self.language.get_element_with(id, args)
    }

    /// `I18n.containerName(name)`: a container's title in the current language: one of the game's own names
    /// translated, any other as it is.
    pub fn container_name<'a>(&'a self, name: &'a str) -> &'a str {
        match CONTAINER_KEYS.iter().find(|(n, _)| *n == name) {
            Some((_, key)) => self.get(key),
            None => name,
        }
    }
}

impl Deref for I18n {
    type Target = Language;

    fn deref(&self) -> &Language {
        &self.language
    }
}

impl DerefMut for I18n {
    fn deref_mut(&mut self) -> &mut Language {
        &mut self.language
    }
}

impl Translator for I18n {
    fn get(&self, key: &str) -> String {
        self.language.get_element(key).to_string()
    }

    fn get_with(&self, key: &str, args: &[&str]) -> String {
        self.language.get_element_with(key, args)
    }

    fn decimal_separator(&self) -> char {
        self.language.decimal_separator()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn container_names() {
        let mut i18n = I18n::new();
        assert_eq!(i18n.container_name("Large chest"), "Large chest");
        assert_eq!(i18n.container_name("My chest"), "My chest");
        i18n.set_language("ru_RU");
        assert_eq!(i18n.container_name("Chest"), "Сундук");
    }
}
