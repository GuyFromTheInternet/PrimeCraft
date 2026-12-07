//! `CompoundTag` (Java: `com.mojang.nbt.CompoundTag`): named tags, kept in a port of Java's `HashMap` so they iterate
//! and are written in Java's order.
//!
//! The getters return what Java's return for a missing key: 0, `""`, an empty array, an empty compound or list. Java
//! throws `ClassCastException` when the key holds another type; the plain getters return the same default then, and
//! each has a `try_` twin that gives the error, for code that must fail where b1.7.3 failed.

use crate::error::{NbtError, Result};
use crate::java_map::{JavaHashMap, Key};
use crate::tag::{EMPTY_LIST, ListTag, Tag, tag_name};
use std::fmt;

/// A compound: tags by name, in Java's `HashMap` order.
#[derive(Clone, Default)]
pub struct CompoundTag {
    /// Boxed so that a `Tag` stays small, and absent until the first put, as Java's table is.
    map: Option<Box<JavaHashMap<Tag>>>,
}

/// The empty compound `getCompound` gives for a missing key.
static EMPTY: CompoundTag = CompoundTag::new();

macro_rules! getters {
    ($($get:ident, $try_get:ident, $put:ident, $variant:ident, $t:ty, $id:expr;)*) => {$(
        #[doc = concat!("`", stringify!($get), "`: the value, or 0 if the key is missing (or holds another type).")]
        pub fn $get(&self, name: &str) -> $t {
            match self.get(name) {
                Some(Tag::$variant(v)) => *v,
                _ => Default::default(),
            }
        }

        /// As the plain getter, but another type under the key is an error, as Java's cast throws.
        pub fn $try_get(&self, name: &str) -> Result<$t> {
            match self.get(name) {
                Some(Tag::$variant(v)) => Ok(*v),
                None => Ok(Default::default()),
                Some(other) => Err(wrong($id, other)),
            }
        }

        #[doc = concat!("`", stringify!($put), "`.")]
        pub fn $put(&mut self, name: impl Into<Key>, value: $t) {
            self.put(name, Tag::$variant(value));
        }
    )*};
}

fn wrong(expected: u8, found: &Tag) -> NbtError {
    NbtError::WrongType { expected: tag_name(expected), found: tag_name(found.id()) }
}

impl CompoundTag {
    /// `new CompoundTag()`.
    pub const fn new() -> Self {
        Self { map: None }
    }

    /// The number of tags (`getAllTags().size()`).
    pub fn len(&self) -> usize {
        self.map.as_ref().map_or(0, |m| m.len())
    }

    pub fn is_empty(&self) -> bool {
        self.len() == 0
    }

    /// `contains(name)`.
    pub fn contains(&self, name: &str) -> bool {
        self.map.as_ref().is_some_and(|m| m.contains_key(name))
    }

    /// `get(name)`: the tag under `name`, if any.
    pub fn get(&self, name: &str) -> Option<&Tag> {
        self.map.as_ref()?.get(name)
    }

    pub fn get_mut(&mut self, name: &str) -> Option<&mut Tag> {
        self.map.as_mut()?.get_mut(name)
    }

    /// `put(name, tag)`. A key already here keeps its place in the order; the old tag is returned.
    pub fn put(&mut self, name: impl Into<Key>, tag: impl Into<Tag>) -> Option<Tag> {
        self.map.get_or_insert_with(Default::default).insert(name.into(), tag.into())
    }

    /// `remove(name)`.
    pub fn remove(&mut self, name: &str) -> Option<Tag> {
        self.map.as_mut()?.remove(name)
    }

    /// `getAllTags()`, with names: in Java's iteration order, the order they are written in.
    pub fn iter(&self) -> impl Iterator<Item = (&str, &Tag)> + '_ {
        self.map.as_deref().into_iter().flat_map(|m| m.iter())
    }

    /// Calls `f` on every tag, mutably, in Java's order.
    pub fn for_each_mut(&mut self, f: impl FnMut(&str, &mut Tag)) {
        if let Some(m) = self.map.as_mut() {
            m.for_each_mut(f);
        }
    }

    /// The size of the underlying table, for tests against Java's `HashMap`.
    #[doc(hidden)]
    pub fn table_capacity(&self) -> usize {
        self.map.as_ref().map_or(0, |m| m.capacity())
    }

    getters! {
        get_byte, try_get_byte, put_byte, Byte, i8, crate::tag::id::BYTE;
        get_short, try_get_short, put_short, Short, i16, crate::tag::id::SHORT;
        get_int, try_get_int, put_int, Int, i32, crate::tag::id::INT;
        get_long, try_get_long, put_long, Long, i64, crate::tag::id::LONG;
        get_float, try_get_float, put_float, Float, f32, crate::tag::id::FLOAT;
        get_double, try_get_double, put_double, Double, f64, crate::tag::id::DOUBLE;
    }

    /// `getBoolean`: the byte under `name` is not 0.
    pub fn get_boolean(&self, name: &str) -> bool {
        self.get_byte(name) != 0
    }

    pub fn try_get_boolean(&self, name: &str) -> Result<bool> {
        Ok(self.try_get_byte(name)? != 0)
    }

    /// `putBoolean`: a byte, 1 or 0.
    pub fn put_boolean(&mut self, name: impl Into<Key>, value: bool) {
        self.put_byte(name, value as i8);
    }

    /// `getString`: the string, or `""`.
    pub fn get_string(&self, name: &str) -> &str {
        match self.get(name) {
            Some(Tag::String(s)) => s,
            _ => "",
        }
    }

    pub fn try_get_string(&self, name: &str) -> Result<&str> {
        match self.get(name) {
            Some(Tag::String(s)) => Ok(s),
            None => Ok(""),
            Some(other) => Err(wrong(crate::tag::id::STRING, other)),
        }
    }

    /// `putString`.
    pub fn put_string(&mut self, name: impl Into<Key>, value: impl Into<String>) {
        self.put(name, Tag::String(value.into()));
    }

    /// `getByteArray`: the bytes, or none.
    pub fn get_byte_array(&self, name: &str) -> &[u8] {
        match self.get(name) {
            Some(Tag::ByteArray(b)) => b,
            _ => &[],
        }
    }

    pub fn try_get_byte_array(&self, name: &str) -> Result<&[u8]> {
        match self.get(name) {
            Some(Tag::ByteArray(b)) => Ok(b),
            None => Ok(&[]),
            Some(other) => Err(wrong(crate::tag::id::BYTE_ARRAY, other)),
        }
    }

    /// `putByteArray`.
    pub fn put_byte_array(&mut self, name: impl Into<Key>, value: impl Into<Vec<u8>>) {
        self.put(name, Tag::ByteArray(value.into()));
    }

    /// `getCompound`: the compound, or an empty one (not stored, as in Java).
    pub fn get_compound(&self, name: &str) -> &CompoundTag {
        match self.get(name) {
            Some(Tag::Compound(c)) => c,
            _ => &EMPTY,
        }
    }

    pub fn try_get_compound(&self, name: &str) -> Result<&CompoundTag> {
        match self.get(name) {
            Some(Tag::Compound(c)) => Ok(c),
            None => Ok(&EMPTY),
            Some(other) => Err(wrong(crate::tag::id::COMPOUND, other)),
        }
    }

    /// The compound under `name`, mutably, if there is one.
    pub fn get_compound_mut(&mut self, name: &str) -> Option<&mut CompoundTag> {
        self.get_mut(name)?.as_compound_mut()
    }

    /// `putCompound`.
    pub fn put_compound(&mut self, name: impl Into<Key>, value: CompoundTag) {
        self.put(name, Tag::Compound(value));
    }

    /// `getList`: the list, or an empty one of element type 0.
    pub fn get_list(&self, name: &str) -> &ListTag {
        match self.get(name) {
            Some(Tag::List(l)) => l,
            _ => &EMPTY_LIST,
        }
    }

    pub fn try_get_list(&self, name: &str) -> Result<&ListTag> {
        match self.get(name) {
            Some(Tag::List(l)) => Ok(l),
            None => Ok(&EMPTY_LIST),
            Some(other) => Err(wrong(crate::tag::id::LIST, other)),
        }
    }

    /// The list under `name`, mutably, if there is one.
    pub fn get_list_mut(&mut self, name: &str) -> Option<&mut ListTag> {
        self.get_mut(name)?.as_list_mut()
    }

    /// `put(name, list)`.
    pub fn put_list(&mut self, name: impl Into<Key>, value: impl Into<ListTag>) {
        self.put(name, Tag::List(value.into()));
    }
}

/// Equal when they hold the same names with equal tags, whatever their order.
impl PartialEq for CompoundTag {
    fn eq(&self, other: &Self) -> bool {
        self.len() == other.len() && self.iter().all(|(k, v)| other.get(k) == Some(v))
    }
}

impl fmt::Debug for CompoundTag {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_map().entries(self.iter()).finish()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn java_defaults() {
        let mut c = CompoundTag::new();
        assert_eq!(c.get_int("x"), 0);
        assert_eq!(c.get_string("x"), "");
        assert!(c.get_compound("x").is_empty());
        assert_eq!(c.get_list("x").element_type(), 0);
        c.put_short("x", 5);
        assert_eq!(c.get_int("x"), 0);
        assert!(c.try_get_int("x").is_err());
        assert_eq!(c.try_get_short("x").unwrap(), 5);
        c.put_boolean("b", true);
        assert!(c.get_boolean("b"));
        assert_eq!(c.get_byte("b"), 1);
    }
}
