//! The game's languages: the text of every key in the chosen language, English under it (Java:
//! `net.minecraft.client.locale` and `net.minecraft.locale`).
//!
//! The server names items too, so the languages are shared by both sides.

pub mod format;
pub mod i18n;
pub mod language;
pub mod properties;

pub use i18n::I18n;
pub use language::Language;
