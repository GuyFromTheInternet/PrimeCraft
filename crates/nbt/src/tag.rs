//! The tags (Java: `com.mojang.nbt.Tag` and its thirteen subclasses), as one [`Tag`] enum, a borrowed view of it
//! ([`TagRef`]), and [`ListTag`] with its elements stored by type.
//!
//! Java gives every tag a name field. Here a name lives only where it is written: as a compound's key, and beside the
//! root tag of a file. Lists never write their elements' names, so nothing is lost.

use crate::compound::CompoundTag;
use crate::error::{NbtError, Result};

/// Tag type ids, as written before each tag (`Tag.getId`).
pub mod id {
    pub const END: u8 = 0;
    pub const BYTE: u8 = 1;
    pub const SHORT: u8 = 2;
    pub const INT: u8 = 3;
    pub const LONG: u8 = 4;
    pub const FLOAT: u8 = 5;
    pub const DOUBLE: u8 = 6;
    pub const BYTE_ARRAY: u8 = 7;
    pub const STRING: u8 = 8;
    pub const LIST: u8 = 9;
    pub const COMPOUND: u8 = 10;
}

/// `Tag.getTagName`: `"TAG_Int"` for 3, `"UNKNOWN"` past 10.
pub fn tag_name(type_id: u8) -> &'static str {
    match type_id {
        0 => "TAG_End",
        1 => "TAG_Byte",
        2 => "TAG_Short",
        3 => "TAG_Int",
        4 => "TAG_Long",
        5 => "TAG_Float",
        6 => "TAG_Double",
        7 => "TAG_Byte_Array",
        8 => "TAG_String",
        9 => "TAG_List",
        10 => "TAG_Compound",
        _ => "UNKNOWN",
    }
}

/// A tag's value. Byte arrays are `u8`, as storage uses them; Java's `byte[]` holds the same bits signed.
#[derive(Clone, Debug, PartialEq)]
pub enum Tag {
    /// `EndTag`: ends a compound on disk. As a value it appears only as an element of a list of End, or as what a
    /// file that starts with a zero byte holds.
    End,
    Byte(i8),
    Short(i16),
    Int(i32),
    Long(i64),
    Float(f32),
    Double(f64),
    ByteArray(Vec<u8>),
    String(String),
    List(ListTag),
    Compound(CompoundTag),
}

impl Tag {
    /// `getId()`.
    pub fn id(&self) -> u8 {
        self.as_ref().id()
    }

    /// The view of this tag that lists also give out.
    pub fn as_ref(&self) -> TagRef<'_> {
        match self {
            Tag::End => TagRef::End,
            Tag::Byte(v) => TagRef::Byte(*v),
            Tag::Short(v) => TagRef::Short(*v),
            Tag::Int(v) => TagRef::Int(*v),
            Tag::Long(v) => TagRef::Long(*v),
            Tag::Float(v) => TagRef::Float(*v),
            Tag::Double(v) => TagRef::Double(*v),
            Tag::ByteArray(v) => TagRef::ByteArray(v),
            Tag::String(v) => TagRef::String(v),
            Tag::List(v) => TagRef::List(v),
            Tag::Compound(v) => TagRef::Compound(v),
        }
    }

    pub fn as_compound(&self) -> Option<&CompoundTag> {
        match self {
            Tag::Compound(c) => Some(c),
            _ => None,
        }
    }

    pub fn as_compound_mut(&mut self) -> Option<&mut CompoundTag> {
        match self {
            Tag::Compound(c) => Some(c),
            _ => None,
        }
    }

    pub fn as_list(&self) -> Option<&ListTag> {
        match self {
            Tag::List(l) => Some(l),
            _ => None,
        }
    }

    pub fn as_list_mut(&mut self) -> Option<&mut ListTag> {
        match self {
            Tag::List(l) => Some(l),
            _ => None,
        }
    }
}

macro_rules! tag_from {
    ($($t:ty => $v:ident),* $(,)?) => {$(
        impl From<$t> for Tag {
            fn from(v: $t) -> Self {
                Tag::$v(v)
            }
        }
    )*};
}

tag_from! {
    i8 => Byte, i16 => Short, i32 => Int, i64 => Long, f32 => Float, f64 => Double,
    Vec<u8> => ByteArray, String => String, ListTag => List, CompoundTag => Compound,
}

impl From<&str> for Tag {
    fn from(v: &str) -> Self {
        Tag::String(v.to_owned())
    }
}

/// A borrowed tag: what [`ListTag::get`] gives out, since a list stores its elements unboxed.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum TagRef<'a> {
    End,
    Byte(i8),
    Short(i16),
    Int(i32),
    Long(i64),
    Float(f32),
    Double(f64),
    ByteArray(&'a [u8]),
    String(&'a str),
    List(&'a ListTag),
    Compound(&'a CompoundTag),
}

impl TagRef<'_> {
    /// `getId()`.
    pub fn id(&self) -> u8 {
        match self {
            TagRef::End => id::END,
            TagRef::Byte(_) => id::BYTE,
            TagRef::Short(_) => id::SHORT,
            TagRef::Int(_) => id::INT,
            TagRef::Long(_) => id::LONG,
            TagRef::Float(_) => id::FLOAT,
            TagRef::Double(_) => id::DOUBLE,
            TagRef::ByteArray(_) => id::BYTE_ARRAY,
            TagRef::String(_) => id::STRING,
            TagRef::List(_) => id::LIST,
            TagRef::Compound(_) => id::COMPOUND,
        }
    }

    /// An owned copy.
    pub fn to_tag(&self) -> Tag {
        match *self {
            TagRef::End => Tag::End,
            TagRef::Byte(v) => Tag::Byte(v),
            TagRef::Short(v) => Tag::Short(v),
            TagRef::Int(v) => Tag::Int(v),
            TagRef::Long(v) => Tag::Long(v),
            TagRef::Float(v) => Tag::Float(v),
            TagRef::Double(v) => Tag::Double(v),
            TagRef::ByteArray(v) => Tag::ByteArray(v.to_vec()),
            TagRef::String(v) => Tag::String(v.to_owned()),
            TagRef::List(v) => Tag::List(v.clone()),
            TagRef::Compound(v) => Tag::Compound(v.clone()),
        }
    }
}

impl<'a> From<&'a Tag> for TagRef<'a> {
    fn from(t: &'a Tag) -> Self {
        t.as_ref()
    }
}

impl<'a> From<&'a CompoundTag> for TagRef<'a> {
    fn from(c: &'a CompoundTag) -> Self {
        TagRef::Compound(c)
    }
}

impl<'a> From<&'a ListTag> for TagRef<'a> {
    fn from(l: &'a ListTag) -> Self {
        TagRef::List(l)
    }
}

/// `ListTag`: elements of one type, stored unboxed by that type.
///
/// Java's list holds `Tag` objects of any type and writes the first one's id; mixing types writes a file nothing can
/// read. Here the type is the variant, so a list is always one type. [`ListTag::Empty`] keeps the element type an
/// empty list was read with, which Java keeps too (`getElementType`) but never writes: an empty list is always
/// written as a list of bytes, type 1.
#[derive(Clone, Debug, PartialEq)]
pub enum ListTag {
    /// No elements; the element type read from the file, or 0 for a new list (Java's `type` field).
    Empty(u8),
    /// Elements of type End: they have no payload, so only their number is kept.
    End(usize),
    Byte(Vec<i8>),
    Short(Vec<i16>),
    Int(Vec<i32>),
    Long(Vec<i64>),
    Float(Vec<f32>),
    Double(Vec<f64>),
    ByteArray(Vec<Vec<u8>>),
    String(Vec<String>),
    List(Vec<ListTag>),
    Compound(Vec<CompoundTag>),
}

impl Default for ListTag {
    fn default() -> Self {
        Self::new()
    }
}

/// The empty list `CompoundTag.getList` gives for a missing key.
pub(crate) static EMPTY_LIST: ListTag = ListTag::new();

macro_rules! list_access {
    ($($variant:ident, $elem:ty, $id:expr, $slice:ident, $try_slice:ident;)*) => {
        impl ListTag {
            $(
                #[doc = concat!("The elements, if this is a list of ", stringify!($variant), "; empty otherwise.")]
                pub fn $slice(&self) -> &[$elem] {
                    match self {
                        ListTag::$variant(v) => v,
                        _ => &[],
                    }
                }

                #[doc = concat!("The elements of a list of ", stringify!($variant), ". A non-empty list of another")]
                /// type is an error, where Java's cast would throw `ClassCastException`.
                pub fn $try_slice(&self) -> Result<&[$elem]> {
                    match self {
                        ListTag::$variant(v) => Ok(v),
                        _ if self.is_empty() => Ok(&[]),
                        _ => Err(NbtError::WrongType {
                            expected: crate::tag::tag_name($id),
                            found: crate::tag::tag_name(self.element_type()),
                        }),
                    }
                }
            )*
        }
    };
    (@get $($variant:ident, $elem:ty, $id:expr, $get:ident, $try_get:ident;)*) => {
        impl ListTag {
            $(
                #[doc = concat!("Element `i` as ", stringify!($variant), ", or the type's zero if it is missing or")]
                /// of another type.
                pub fn $get(&self, i: usize) -> $elem {
                    match self {
                        ListTag::$variant(v) => v.get(i).copied().unwrap_or_default(),
                        _ => Default::default(),
                    }
                }

                #[doc = concat!("Element `i` as ", stringify!($variant), "; an error where Java's `get(i)` and cast")]
                /// would throw.
                pub fn $try_get(&self, i: usize) -> Result<$elem> {
                    if i >= self.len() {
                        return Err(NbtError::Index { index: i, len: self.len() });
                    }
                    match self {
                        ListTag::$variant(v) => Ok(v[i]),
                        _ => Err(NbtError::WrongType {
                            expected: crate::tag::tag_name($id),
                            found: crate::tag::tag_name(self.element_type()),
                        }),
                    }
                }
            )*
        }
    };
}

list_access! {
    Byte, i8, id::BYTE, bytes, try_bytes;
    Short, i16, id::SHORT, shorts, try_shorts;
    Int, i32, id::INT, ints, try_ints;
    Long, i64, id::LONG, longs, try_longs;
    Float, f32, id::FLOAT, floats, try_floats;
    Double, f64, id::DOUBLE, doubles, try_doubles;
    ByteArray, Vec<u8>, id::BYTE_ARRAY, byte_arrays, try_byte_arrays;
    String, String, id::STRING, strings, try_strings;
    List, ListTag, id::LIST, lists, try_lists;
    Compound, CompoundTag, id::COMPOUND, compounds, try_compounds;
}

list_access! { @get
    Byte, i8, id::BYTE, get_byte, try_get_byte;
    Short, i16, id::SHORT, get_short, try_get_short;
    Int, i32, id::INT, get_int, try_get_int;
    Long, i64, id::LONG, get_long, try_get_long;
    Float, f32, id::FLOAT, get_float, try_get_float;
    Double, f64, id::DOUBLE, get_double, try_get_double;
}

macro_rules! list_from {
    ($($t:ty => $v:ident),* $(,)?) => {$(
        impl From<Vec<$t>> for ListTag {
            fn from(v: Vec<$t>) -> Self {
                ListTag::$v(v)
            }
        }
    )*};
}

list_from! {
    i8 => Byte, i16 => Short, i32 => Int, i64 => Long, f32 => Float, f64 => Double,
    Vec<u8> => ByteArray, String => String, ListTag => List, CompoundTag => Compound,
}

impl ListTag {
    /// `new ListTag()`: empty, element type 0.
    pub const fn new() -> Self {
        ListTag::Empty(0)
    }

    /// `size()`.
    pub fn len(&self) -> usize {
        match self {
            ListTag::Empty(_) => 0,
            ListTag::End(n) => *n,
            ListTag::Byte(v) => v.len(),
            ListTag::Short(v) => v.len(),
            ListTag::Int(v) => v.len(),
            ListTag::Long(v) => v.len(),
            ListTag::Float(v) => v.len(),
            ListTag::Double(v) => v.len(),
            ListTag::ByteArray(v) => v.len(),
            ListTag::String(v) => v.len(),
            ListTag::List(v) => v.len(),
            ListTag::Compound(v) => v.len(),
        }
    }

    pub fn is_empty(&self) -> bool {
        self.len() == 0
    }

    /// The type of the elements' variant, whether or not there are any.
    fn variant_type(&self) -> u8 {
        match self {
            ListTag::Empty(t) => *t,
            ListTag::End(_) => id::END,
            ListTag::Byte(_) => id::BYTE,
            ListTag::Short(_) => id::SHORT,
            ListTag::Int(_) => id::INT,
            ListTag::Long(_) => id::LONG,
            ListTag::Float(_) => id::FLOAT,
            ListTag::Double(_) => id::DOUBLE,
            ListTag::ByteArray(_) => id::BYTE_ARRAY,
            ListTag::String(_) => id::STRING,
            ListTag::List(_) => id::LIST,
            ListTag::Compound(_) => id::COMPOUND,
        }
    }

    /// `getElementType()`: the elements' type id; for an empty list, the type it was read with (0 if new).
    pub fn element_type(&self) -> u8 {
        self.variant_type()
    }

    /// The type id written to disk: the elements' type, or 1 for an empty list (`ListTag.write`).
    pub fn written_type(&self) -> u8 {
        if self.is_empty() { id::BYTE } else { self.variant_type() }
    }

    /// `get(i)`.
    pub fn get(&self, i: usize) -> Option<TagRef<'_>> {
        Some(match self {
            ListTag::Empty(_) => return None,
            ListTag::End(n) => return (i < *n).then_some(TagRef::End),
            ListTag::Byte(v) => TagRef::Byte(*v.get(i)?),
            ListTag::Short(v) => TagRef::Short(*v.get(i)?),
            ListTag::Int(v) => TagRef::Int(*v.get(i)?),
            ListTag::Long(v) => TagRef::Long(*v.get(i)?),
            ListTag::Float(v) => TagRef::Float(*v.get(i)?),
            ListTag::Double(v) => TagRef::Double(*v.get(i)?),
            ListTag::ByteArray(v) => TagRef::ByteArray(v.get(i)?),
            ListTag::String(v) => TagRef::String(v.get(i)?),
            ListTag::List(v) => TagRef::List(v.get(i)?),
            ListTag::Compound(v) => TagRef::Compound(v.get(i)?),
        })
    }

    /// The elements in order.
    pub fn iter(&self) -> impl ExactSizeIterator<Item = TagRef<'_>> + '_ {
        (0..self.len()).map(move |i| self.get(i).unwrap_or(TagRef::End))
    }

    /// The element `i` of a list of compounds, mutably.
    pub fn compound_mut(&mut self, i: usize) -> Option<&mut CompoundTag> {
        match self {
            ListTag::Compound(v) => v.get_mut(i),
            _ => None,
        }
    }

    /// The compounds of a list of compounds, mutably; an empty list becomes a list of compounds.
    pub fn compounds_mut(&mut self) -> Option<&mut Vec<CompoundTag>> {
        if let ListTag::Empty(_) = self {
            *self = ListTag::Compound(Vec::new());
        }
        match self {
            ListTag::Compound(v) => Some(v),
            _ => None,
        }
    }

    /// `add(tag)`, or the tag back if it is of another type than the elements already here.
    pub fn try_push(&mut self, tag: impl Into<Tag>) -> std::result::Result<(), Tag> {
        let tag = tag.into();
        if self.is_empty() {
            *self = match tag {
                Tag::End => ListTag::End(0),
                Tag::Byte(_) => ListTag::Byte(Vec::new()),
                Tag::Short(_) => ListTag::Short(Vec::new()),
                Tag::Int(_) => ListTag::Int(Vec::new()),
                Tag::Long(_) => ListTag::Long(Vec::new()),
                Tag::Float(_) => ListTag::Float(Vec::new()),
                Tag::Double(_) => ListTag::Double(Vec::new()),
                Tag::ByteArray(_) => ListTag::ByteArray(Vec::new()),
                Tag::String(_) => ListTag::String(Vec::new()),
                Tag::List(_) => ListTag::List(Vec::new()),
                Tag::Compound(_) => ListTag::Compound(Vec::new()),
            };
        }
        match (self, tag) {
            (ListTag::End(n), Tag::End) => *n += 1,
            (ListTag::Byte(v), Tag::Byte(x)) => v.push(x),
            (ListTag::Short(v), Tag::Short(x)) => v.push(x),
            (ListTag::Int(v), Tag::Int(x)) => v.push(x),
            (ListTag::Long(v), Tag::Long(x)) => v.push(x),
            (ListTag::Float(v), Tag::Float(x)) => v.push(x),
            (ListTag::Double(v), Tag::Double(x)) => v.push(x),
            (ListTag::ByteArray(v), Tag::ByteArray(x)) => v.push(x),
            (ListTag::String(v), Tag::String(x)) => v.push(x),
            (ListTag::List(v), Tag::List(x)) => v.push(x),
            (ListTag::Compound(v), Tag::Compound(x)) => v.push(x),
            (_, tag) => return Err(tag),
        }
        Ok(())
    }

    /// `add(tag)`. Panics if the tag's type differs from the elements': that list could not be written.
    pub fn push(&mut self, tag: impl Into<Tag>) {
        if let Err(tag) = self.try_push(tag) {
            panic!("a list of {} cannot hold a {}", tag_name(self.element_type()), tag_name(tag.id()));
        }
    }
}

impl FromIterator<CompoundTag> for ListTag {
    fn from_iter<I: IntoIterator<Item = CompoundTag>>(iter: I) -> Self {
        ListTag::Compound(iter.into_iter().collect())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn small_enough() {
        assert!(std::mem::size_of::<Tag>() <= 32, "Tag is {} bytes", std::mem::size_of::<Tag>());
    }

    #[test]
    fn lists_keep_one_type() {
        let mut l = ListTag::new();
        assert_eq!(l.element_type(), 0);
        l.push(1.5f64);
        l.push(2.5f64);
        assert_eq!(l.doubles(), [1.5, 2.5]);
        assert_eq!(l.get_double(1), 2.5);
        assert_eq!(l.get_double(5), 0.0);
        assert!(l.try_get_double(5).is_err());
        assert!(l.try_get_float(0).is_err());
        assert_eq!(l.try_push(3i32), Err(Tag::Int(3)));
        assert_eq!(l.written_type(), id::DOUBLE);
        assert_eq!(ListTag::Empty(10).written_type(), id::BYTE);
        assert_eq!(ListTag::Empty(10).element_type(), 10);
        assert_eq!(ListTag::Empty(10).try_compounds().unwrap().len(), 0);
    }
}
