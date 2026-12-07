//! `pc-nbt`: Named Binary Tag (Java: `com.mojang.nbt`), the format of `level.dat`, player files, chunks in region
//! files, and the harness's NBT edits (SNBT, from `client.harness.Snbt`).
//!
//! The bytes are b1.7.3's exactly, so saves move between the Java game and this one both ways. The API is Rust's: one
//! `Tag` enum, not a class per tag type.
//!
//! Work package WP01 (docs/WORK_PACKAGES.md).
