//! The NBT seam: the few `CompoundTag` calls that item stacks and block entities make, until WP01's `pc_nbt` lands.
//!
//! WP01: implement [`CompoundTagAccess`] for `pc_nbt`'s compound tag (or replace the trait with it) when it lands.
//! [`MemoryTag`] stands in meanwhile, for tests. Like Java's `CompoundTag`, a getter answers 0 or `""` for a key that
//! is missing.

use std::collections::BTreeMap;

/// What item stacks and block entities read and write in a compound tag.
pub trait CompoundTagAccess {
    fn put_byte(&mut self, key: &str, value: i8);
    fn put_short(&mut self, key: &str, value: i16);
    fn put_int(&mut self, key: &str, value: i32);
    fn put_string(&mut self, key: &str, value: &str);
    fn get_byte(&self, key: &str) -> i8;
    fn get_short(&self, key: &str) -> i16;
    fn get_int(&self, key: &str) -> i32;
    fn get_string(&self, key: &str) -> String;
    fn contains(&self, key: &str) -> bool;
}

/// One value of a [`MemoryTag`].
#[derive(Clone, Debug, PartialEq)]
pub enum MemoryValue {
    Byte(i8),
    Short(i16),
    Int(i32),
    String(String),
}

/// A compound tag in memory. WP01: replaced by `pc_nbt`'s.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct MemoryTag {
    pub values: BTreeMap<String, MemoryValue>,
}

impl MemoryTag {
    pub fn new() -> Self {
        Self::default()
    }
}

impl CompoundTagAccess for MemoryTag {
    fn put_byte(&mut self, key: &str, value: i8) {
        self.values.insert(key.to_owned(), MemoryValue::Byte(value));
    }

    fn put_short(&mut self, key: &str, value: i16) {
        self.values.insert(key.to_owned(), MemoryValue::Short(value));
    }

    fn put_int(&mut self, key: &str, value: i32) {
        self.values.insert(key.to_owned(), MemoryValue::Int(value));
    }

    fn put_string(&mut self, key: &str, value: &str) {
        self.values.insert(key.to_owned(), MemoryValue::String(value.to_owned()));
    }

    fn get_byte(&self, key: &str) -> i8 {
        match self.values.get(key) {
            Some(MemoryValue::Byte(v)) => *v,
            _ => 0,
        }
    }

    fn get_short(&self, key: &str) -> i16 {
        match self.values.get(key) {
            Some(MemoryValue::Short(v)) => *v,
            _ => 0,
        }
    }

    fn get_int(&self, key: &str) -> i32 {
        match self.values.get(key) {
            Some(MemoryValue::Int(v)) => *v,
            _ => 0,
        }
    }

    fn get_string(&self, key: &str) -> String {
        match self.values.get(key) {
            Some(MemoryValue::String(v)) => v.clone(),
            _ => String::new(),
        }
    }

    fn contains(&self, key: &str) -> bool {
        self.values.contains_key(key)
    }
}
