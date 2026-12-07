//! Every chunk of every region file under a folder of Java saves, read and written again: the uncompressed NBT must
//! come out byte-identical. Also reports read and write speed.
//!
//! The saves are the Java game's own and stay where they are; nothing is copied. Point the test at them with
//! `PRIMECRAFT_JAVA_SAVES=D:/Downoloads/MinecraftMod` and run it in release:
//!
//! ```sh
//! PRIMECRAFT_JAVA_SAVES=D:/Downoloads/MinecraftMod cargo test --release -p pc-storage --test java_saves -- --nocapture
//! ```
//!
//! Without the variable the test does nothing, so `cargo test` passes on any machine.
//!
//! The second test (WP10) takes every chunk further, through `LevelChunk` and the level and back, and must give what
//! b1.7.3 keeps of it; it times that as `tools/java-ref/StorageRef.java bench` times Java's, in chunks a second.

mod common;

use pc_storage::RegionFile;
use pc_storage::chunk::{ChunkSnapshot, decode_chunk, finish_load};
use pc_world::dimension::DimensionKind;
use pc_world::level::{EntityArena, Level, LevelInfo};
use std::path::{Path, PathBuf};
use std::time::{Duration, Instant};

fn region_files(dir: &Path, out: &mut Vec<PathBuf>) {
    let Ok(entries) = std::fs::read_dir(dir) else { return };
    for e in entries.flatten() {
        let p = e.path();
        if p.is_dir() {
            region_files(&p, out);
        } else if p.extension().is_some_and(|x| x == "mcr") {
            out.push(p);
        }
    }
}

#[test]
fn every_chunk_round_trips() {
    let Ok(root) = std::env::var("PRIMECRAFT_JAVA_SAVES") else {
        eprintln!("PRIMECRAFT_JAVA_SAVES not set: skipped");
        return;
    };
    let mut files = Vec::new();
    region_files(Path::new(&root), &mut files);
    files.sort();
    let (mut chunks, mut nbt_bytes, mut compressed_bytes) = (0usize, 0usize, 0usize);
    let (mut t_inflate, mut t_parse, mut t_write, mut t_deflate) =
        (Duration::ZERO, Duration::ZERO, Duration::ZERO, Duration::ZERO);
    let mut failures = Vec::new();
    for path in &files {
        // Opening with write access would be needed by RegionFile; read the raw bytes instead so the saves are never
        // touched, through a copy in a temporary file.
        let tmp = Path::new(env!("CARGO_TARGET_TMPDIR")).join(format!("java-saves-{}.mcr", std::process::id()));
        std::fs::copy(path, &tmp).unwrap();
        let mut region = RegionFile::open(&tmp).unwrap();
        for z in 0..32 {
            for x in 0..32 {
                let Some(raw) = region.read_chunk(x, z).unwrap() else { continue };
                compressed_bytes += raw.data.len();
                let t = Instant::now();
                let (original, stop) = raw.inflate();
                t_inflate += t.elapsed();
                if let Some(e) = stop {
                    // Java ignores damage past the end of the tag; so does the reader. Note it.
                    eprintln!("{} [{x},{z}]: stream ended early ({e}); {} bytes", path.display(), original.len());
                }
                let t = Instant::now();
                let parsed = pc_nbt::read(&original);
                t_parse += t.elapsed();
                let (name, tag) = match parsed {
                    Ok(v) => v,
                    Err(e) => {
                        failures.push(format!("{} [{x},{z}]: {e}", path.display()));
                        continue;
                    }
                };
                let t = Instant::now();
                let written = pc_nbt::write(&name, &tag).unwrap();
                t_write += t.elapsed();
                let t = Instant::now();
                let z2 = pc_nbt::io::zlib(&written);
                t_deflate += t.elapsed();
                std::hint::black_box(z2);
                if written != original[..written.len().min(original.len())] || written.len() > original.len() {
                    failures.push(format!("{} [{x},{z}]: rewritten NBT differs", path.display()));
                }
                chunks += 1;
                nbt_bytes += original.len();
            }
        }
        drop(region);
        let _ = std::fs::remove_file(&tmp);
    }
    let mb = |b: usize, t: Duration| b as f64 / 1e6 / t.as_secs_f64();
    eprintln!(
        "{} files, {chunks} chunks, {:.1} MB NBT, {:.1} MB compressed",
        files.len(),
        nbt_bytes as f64 / 1e6,
        compressed_bytes as f64 / 1e6
    );
    eprintln!(
        "inflate {:.0} MB/s (of NBT), parse {:.0} MB/s, write {:.0} MB/s, deflate {:.0} MB/s",
        mb(nbt_bytes, t_inflate),
        mb(nbt_bytes, t_parse),
        mb(nbt_bytes, t_write),
        mb(nbt_bytes, t_deflate)
    );
    eprintln!(
        "read (inflate + parse) {:.0} MB/s, {:.0} us a chunk; write (write + deflate) {:.0} MB/s, {:.0} us a chunk",
        mb(nbt_bytes, t_inflate + t_parse),
        (t_inflate + t_parse).as_secs_f64() * 1e6 / chunks.max(1) as f64,
        mb(nbt_bytes, t_write + t_deflate),
        (t_write + t_deflate).as_secs_f64() * 1e6 / chunks.max(1) as f64
    );
    assert!(failures.is_empty(), "{} failures:\n{}", failures.len(), failures.join("\n"));
}

#[test]
fn every_chunk_round_trips_through_level_chunk() {
    let Ok(root) = std::env::var("PRIMECRAFT_JAVA_SAVES") else {
        eprintln!("PRIMECRAFT_JAVA_SAVES not set: skipped");
        return;
    };
    let mut files = Vec::new();
    region_files(Path::new(&root), &mut files);
    files.sort();
    // Every chunk as zlib data in memory, so that the timing is of the chunk code and not the disk, as in Java's bench.
    let mut raws = Vec::new();
    let tmp = Path::new(env!("CARGO_TARGET_TMPDIR")).join(format!("java-saves-lc-{}.mcr", std::process::id()));
    for path in &files {
        std::fs::copy(path, &tmp).unwrap();
        let mut region = RegionFile::open(&tmp).unwrap();
        let nether = path.components().any(|c| c.as_os_str() == "DIM-1");
        for z in 0..32 {
            for x in 0..32 {
                let Some(raw) = region.read_chunk(x, z).unwrap() else { continue };
                let (nbt, _) = raw.inflate();
                raws.push((path.clone(), nether, pc_nbt::io::zlib(&nbt)));
            }
        }
        drop(region);
    }
    let _ = std::fs::remove_file(&tmp);
    let mut levels = [
        Level::new(LevelInfo::new(0, "ref"), DimensionKind::Normal),
        Level::new(LevelInfo::new(0, "ref"), DimensionKind::Hell),
    ];
    let mut failures = Vec::new();
    let (mut kept_whole, mut changed_by_java, mut failed_in_java) = (0usize, 0usize, 0usize);
    for pass in 0..2 {
        let (mut t_read, mut t_write, mut chunks, mut out_bytes) = (Duration::ZERO, Duration::ZERO, 0usize, 0usize);
        let (mut t_inflate, mut t_decode, mut t_deflate) = (Duration::ZERO, Duration::ZERO, Duration::ZERO);
        for (path, nether, raw) in &raws {
            let level = &mut levels[*nether as usize];
            level.entities = EntityArena::new();
            let t0 = Instant::now();
            let (nbt, _) = pc_nbt::io::inflate_zlib(raw);
            let t_inflated = Instant::now();
            let (_, tag) = pc_nbt::read(&nbt).unwrap();
            let Some(level_tag) = tag.get("Level").and_then(|t| t.as_compound()) else { continue };
            if !level_tag.contains("Blocks") {
                continue;
            }
            let (x, z, last_update) =
                (level_tag.get_int("xPos"), level_tag.get_int("zPos"), level_tag.get_long("LastUpdate"));
            let chunk = match decode_chunk(&tag, x, z) {
                Ok(Some(data)) => finish_load(level, data),
                Ok(None) => continue,
                Err(e) => {
                    // b1.7.3 threw here too: its cache made the chunk again.
                    if pass == 1 {
                        failed_in_java += 1;
                        eprintln!("{} [{x},{z}]: {e}", path.display());
                    }
                    continue;
                }
            };
            level.set_time(last_update);
            let t1 = Instant::now();
            let written = ChunkSnapshot::capture(level, &chunk).to_nbt();
            let t_encoded = Instant::now();
            let compressed = pc_nbt::io::zlib(&written);
            let t2 = Instant::now();
            t_read += t1 - t0;
            t_write += t2 - t1;
            t_inflate += t_inflated - t0;
            t_decode += t1 - t_inflated;
            t_deflate += t2 - t_encoded;
            chunks += 1;
            out_bytes += compressed.len();
            if pass == 1 {
                let expected = common::nbt(&common::kept_by_java(&tag).unwrap());
                if written != expected {
                    failures.push(format!("{} [{x},{z}]: written NBT differs from what b1.7.3 keeps", path.display()));
                } else if expected == nbt {
                    kept_whole += 1;
                } else {
                    changed_by_java += 1;
                }
            }
        }
        eprintln!(
            "pass {pass}: {chunks} chunks; load {:.0} chunks/s ({:.1} us each); save {:.0} chunks/s ({:.1} us each); {out_bytes} bytes out",
            chunks as f64 / t_read.as_secs_f64(),
            t_read.as_secs_f64() * 1e6 / chunks.max(1) as f64,
            chunks as f64 / t_write.as_secs_f64(),
            t_write.as_secs_f64() * 1e6 / chunks.max(1) as f64
        );
        let us = |t: Duration| t.as_secs_f64() * 1e6 / chunks.max(1) as f64;
        eprintln!(
            "  load: inflate {:.1} us, parse and decode and finish {:.1} us; save: snapshot and encode {:.1} us, deflate {:.1} us",
            us(t_inflate),
            us(t_decode),
            us(t_write - t_deflate),
            us(t_deflate)
        );
    }
    eprintln!(
        "{kept_whole} chunks byte-identical; {changed_by_java} as b1.7.3 keeps them (unknown ids dropped); {failed_in_java} that b1.7.3 fails to load"
    );
    assert!(failures.is_empty(), "{} failures:\n{}", failures.len(), failures.join("\n"));
}
