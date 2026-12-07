//! `pc-nbt`: Named Binary Tag (Java: `com.mojang.nbt`), the format of `level.dat`, player files, chunks in region
//! files, and the harness's NBT edits (SNBT, from `client.harness.Snbt`).
//!
//! The bytes are b1.7.3's exactly, so saves move between the Java game and this one both ways. The API is Rust's: one
//! [`Tag`] enum, not a class per tag type, and lists that store their elements by type.
//!
//! - [`CompoundTag`] keeps Java's `HashMap` order, so a compound built here is written as Java writes it.
//! - [`io`] reads and writes named tags, plain, gzipped (files) and zlibbed (region chunks).
//! - [`snbt`] is the harness's text form.
//!
//! Work package WP01 (docs/WORK_PACKAGES.md).

pub mod compound;
mod compress;
pub mod error;
pub mod io;
mod java_map;
mod mutf8;
mod names;
pub mod snbt;
pub mod tag;

pub use compound::CompoundTag;
pub use error::{NbtError, Result};
pub use io::{
    MAX_DEPTH, read, read_compressed, read_named_tag, read_zlib, write, write_compressed, write_named_tag, write_to,
    write_zlib,
};
pub use java_map::Key;
pub use tag::{ListTag, Tag, TagRef, id, tag_name};

/// Java's `HashMap` ordering, exposed for tests that compare it with the JVM's.
#[doc(hidden)]
pub mod java_hash_map {
    pub use crate::java_map::{JavaHashMap, compare_keys, spread_hash};
}
