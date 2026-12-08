//! `stats.Stat` and its subclasses `GeneralStat` and `ItemStat`: a thing a player counts (Java:
//! `net.minecraft.stats.Stat`, `GeneralStat`, `ItemStat`).
//!
//! The subclasses are [`StatKind`]s. Which list a stat is in (`Stats.general`, `itemStats`, `blockStats`) is the
//! registry's ([`super::Stats`]).

use super::achievement::Achievement;
use super::stat_value_format::StatValueFormat;
use crate::block::blocks;
use crate::item::items;

/// What stat text needs of the game's language (Java: `I18n`). The game's language implements it (WP19).
pub trait Translator {
    /// `I18n.get(key)`: the key's text, or the key itself where the language has none.
    fn get(&self, key: &str) -> String;

    /// `I18n.get(key, args...)`: the key's text, with `String.format` filling in the arguments.
    fn get_with(&self, key: &str, args: &[&str]) -> String;

    /// The decimal separator in a time or a distance, such as the "." in "1.50 km". `Stat`'s
    /// `DecimalFormat("########0.00")` took it from the machine's locale: a "," on a Russian Windows. The thousands
    /// comma of a count is always the US one.
    fn decimal_separator(&self) -> char {
        '.'
    }
}

/// How a stat names itself (Java: the `Supplier` from `Stat.translated`). It is looked up each time it is read, so
/// that it follows a change of language.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum StatName {
    /// `Stat.translated(key)`: the key's text.
    Key(&'static str),
    /// `Stat.translated(key, tile)`: the key's text with the block's name, such as "%1$s Mined".
    Block(&'static str, i32),
    /// `Stat.translated(key, item)`: the key's text with the item's name, such as "%1$s Crafted".
    Item(&'static str, i32),
}

impl StatName {
    /// The name in the current language.
    pub fn get(&self, tr: &dyn Translator) -> String {
        match *self {
            StatName::Key(key) => tr.get(key),
            StatName::Block(key, id) => tr.get_with(key, &[&tr.get(&block_name_key(id))]),
            StatName::Item(key, id) => tr.get_with(key, &[&tr.get(&item_name_key(id))]),
        }
    }
}

/// The key of `Tile.getName()`: `getDescriptionId() + ".name"`, with Java's "null" for a block without one.
pub fn block_name_key(id: i32) -> String {
    let description = blocks().get(id).and_then(|b| b.get_description_id());
    format!("{}.name", description.unwrap_or("null"))
}

/// The key of `Item.getName()`: `getDescriptionId() + ".name"`, with Java's "null" for an item without one.
pub fn item_name_key(id: i32) -> String {
    let description = items().get(id).and_then(|i| i.get_description_id());
    format!("{}.name", description.as_deref().unwrap_or("null"))
}

/// Java's class of a stat.
#[derive(Debug)]
pub enum StatKind {
    /// `GeneralStat`: one of the general list (distances, jumps, deaths and the rest).
    General,
    /// `ItemStat`: a block's or an item's count: mined, crafted, used or broken.
    Item { item_id: i32 },
    /// `Achievement`.
    Achievement(Box<Achievement>),
}

/// One stat. See the module docs.
#[derive(Debug)]
pub struct Stat {
    pub id: i32,
    pub name: StatName,
    /// `localOnly`: b1.7.3's multiplayer client counted it itself; its server never sent it.
    pub local_only: bool,
    /// `mapId`: its line in `achievement/map.txt`, which the stats files' checksums are made of. `None` where the map
    /// has no line for it (Java's null, which a checksum spells "null").
    pub map_id: Option<&'static str>,
    pub value_format: StatValueFormat,
    pub kind: StatKind,
}

/// Java compared stats by identity; ids are unique, so the same stat is the same id.
impl PartialEq for Stat {
    fn eq(&self, other: &Self) -> bool {
        self.id == other.id
    }
}

impl Eq for Stat {}

impl Stat {
    /// A stat before `register()`, which fills in its map id.
    pub(crate) fn new(id: i32, name: StatName, value_format: StatValueFormat, kind: StatKind) -> Self {
        Stat { id, name, local_only: false, map_id: None, value_format, kind }
    }

    /// `getName()`: the name in the current language.
    pub fn get_name(&self, tr: &dyn Translator) -> String {
        self.name.get(tr)
    }

    /// `isAchievement()`.
    pub fn is_achievement(&self) -> bool {
        matches!(self.kind, StatKind::Achievement(_))
    }

    /// The achievement this stat is, if it is one.
    pub fn as_achievement(&self) -> Option<&Achievement> {
        match &self.kind {
            StatKind::Achievement(a) => Some(a),
            _ => None,
        }
    }

    /// `ItemStat.getItemId()`: the block's or item's id, for an item stat.
    pub fn get_item_id(&self) -> Option<i32> {
        match self.kind {
            StatKind::Item { item_id } => Some(item_id),
            _ => None,
        }
    }

    /// `formatValue(value)`: a count as the statistics screen shows it.
    pub fn format_value(&self, value: i32, tr: &dyn Translator) -> String {
        self.value_format.format(value, tr)
    }

    /// Whether the server counts this stat and sends it to its player's client (`IncreaseStat`), rather than the
    /// client counting it from its own player.
    ///
    /// b1.7.3's multiplayer split the stats by `localOnly`: its server sent the others, and its client counted the
    /// local-only ones (its movement, its jumps, its time played, the inventory achievement). Here the client always
    /// plays through a server, and that split stands, with one stat moved: "Items Dropped". b1.7.3's singleplayer
    /// counted every item the player dropped: with the drop key, from a screen, and on death. Its multiplayer client
    /// counted only the drops from a screen, since the drop key went to the server and the client never died its
    /// own death. Only the server sees all three, so it counts the drops, and the player sees singleplayer's count.
    pub fn counted_by_server(&self) -> bool {
        !self.local_only || self.id == super::stats::DROP
    }
}
