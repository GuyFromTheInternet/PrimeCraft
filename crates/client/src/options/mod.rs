//! The player's settings and key bindings, kept in `options.txt` (Java: `net.minecraft.client.Options` and
//! `KeyMapping`).

pub mod key_mapping;
pub mod options;

pub use key_mapping::KeyMapping;
pub use options::{GameOption, OptionChanges, Options};
