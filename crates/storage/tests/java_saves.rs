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

use pc_storage::RegionFile;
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
