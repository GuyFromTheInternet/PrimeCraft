//! `RegionFile` against b1.7.3's, from tests/data/region_ref.txt: the output of tools/java-ref/RegionRef.java, which
//! ran the Java game's own class on JDK 25 (its header says how to make it again). The same writes from the same seeds
//! must leave the same file, byte for byte, apart from the timestamps; odd files must open, and chunks read, as there.

use flate2::Crc;
use pc_core::java::JavaRandom;
use pc_storage::{RegionError, RegionFile};
use std::path::{Path, PathBuf};

fn reference() -> Vec<Vec<&'static str>> {
    include_str!("data/region_ref.txt").lines().map(|l| l.split(' ').collect()).collect()
}

fn rows(key: &str) -> Vec<Vec<&'static str>> {
    reference().into_iter().filter(|f| f[0] == key).map(|f| f[1..].to_vec()).collect()
}

fn crc(b: &[u8]) -> u32 {
    let mut c = Crc::new();
    c.update(b);
    c.sum()
}

fn scratch(name: &str) -> PathBuf {
    let dir = Path::new(env!("CARGO_TARGET_TMPDIR")).join("region_parity");
    std::fs::create_dir_all(&dir).unwrap();
    let path = dir.join(name);
    let _ = std::fs::remove_file(&path);
    path
}

/// The region error as RegionRef prints the Java exception.
fn java_error(e: &RegionError) -> String {
    match e {
        RegionError::SectorIndex { .. } => format!("IndexOutOfBoundsException {}", e.to_string().replace(' ', "_")),
        other => format!("{other:?}"),
    }
}

// ------------------------------------------------------------------------------------------------- alloc

/// RegionRef's `size(r)`.
fn size(r: &mut JavaRandom) -> i32 {
    let kind = r.next_int_bounded(25);
    if kind < 8 {
        r.next_int_bounded(4096 * 3)
    } else if kind < 13 {
        4096 * (1 + r.next_int_bounded(4)) - 5 + (r.next_int_bounded(3) - 1)
    } else if kind < 19 {
        r.next_int_bounded(100_000)
    } else if kind < 20 {
        4096 * 254 + r.next_int_bounded(4096 * 3)
    } else {
        r.next_int_bounded(600)
    }
}

/// RegionRef's `check`: the file's length, CRCs of the offset table and of the sectors, which chunks have a time, and
/// the bytes added since the last check.
fn check(what: &str, c: i32, op: i32, path: &Path, rf: &mut RegionFile) -> Vec<String> {
    let b = std::fs::read(path).unwrap();
    let times: Vec<u8> =
        (0..1024).map(|i| u8::from(b[4096 + i * 4..4096 + i * 4 + 4].iter().any(|&x| x != 0))).collect();
    [
        what.to_string(),
        c.to_string(),
        op.to_string(),
        b.len().to_string(),
        crc(&b[..4096]).to_string(),
        crc(&b[8192..]).to_string(),
        crc(&times).to_string(),
        rf.take_added_bytes().to_string(),
    ]
    .to_vec()
}

#[allow(clippy::too_many_arguments)]
fn writes(
    c: i32,
    ops: std::ops::Range<i32>,
    r: &mut JavaRandom,
    range: i32,
    path: &Path,
    rf: &mut RegionFile,
) -> Vec<Vec<String>> {
    let mut out = Vec::new();
    for op in ops {
        let x = r.next_int_bounded(range);
        let z = r.next_int_bounded(range);
        let n = size(r);
        let data: Vec<u8> = (0..n).map(|i| (op.wrapping_mul(31).wrapping_add(i * 7).wrapping_add(c)) as u8).collect();
        rf.write_chunk_at(x, z, &data, 1_700_000_000).unwrap();
        if op % 25 == 24 {
            out.push(check("alloc", c, op, path, rf));
        }
    }
    out
}

#[test]
fn sector_allocation_matches_java() {
    let expected: Vec<Vec<String>> = reference()
        .into_iter()
        .filter(|f| f[0].starts_with("alloc"))
        .map(|f| f.into_iter().map(str::to_string).collect())
        .collect();
    let mut got = Vec::new();
    for c in 0..6 {
        let path = scratch(&format!("alloc{c}.mcr"));
        let mut r = JavaRandom::new(1000 + i64::from(c));
        let range = match c % 3 {
            0 => 4,
            1 => 32,
            _ => 10,
        };
        let mut rf = RegionFile::open(&path).unwrap();
        got.extend(writes(c, 0..200, &mut r, range, &path, &mut rf));
        rf.close();
        let mut rf = RegionFile::open(&path).unwrap();
        got.push(check("alloc-reopen", c, 200, &path, &mut rf));
        got.extend(writes(c, 200..300, &mut r, range, &path, &mut rf));
        let mut found = Vec::new();
        for z in 0..32 {
            for x in 0..32 {
                found.push(if rf.read_chunk(x, z).unwrap().is_some() { b'1' } else { b'0' });
            }
        }
        got.push(vec!["alloc-found".into(), c.to_string(), crc(&found).to_string()]);
        rf.close();
        std::fs::remove_file(&path).unwrap();
    }
    assert_eq!(got.len(), expected.len());
    for (g, e) in got.iter().zip(&expected) {
        assert_eq!(g, e);
    }
}

// ------------------------------------------------------------------------------------------------- open

fn put_int(b: &mut [u8], at: usize, v: i32) {
    b[at..at + 4].copy_from_slice(&v.to_be_bytes());
}

/// RegionRef's odd files, by name.
fn odd_file(name: &str) -> Option<Vec<u8>> {
    Some(match name {
        "empty" => return None,
        "short" => vec![0x5a; 100],
        "one-sector" => vec![0x11; 4096],
        "unaligned-small" => vec![0x22; 5000],
        "unaligned" => {
            let mut b = vec![0; 3 * 4096 + 100];
            put_int(&mut b, 400, 2 << 8 | 1);
            put_int(&mut b, 4, 2 << 8 | 1);
            b
        }
        "offsets" => {
            let mut b = vec![0; 4 * 4096];
            put_int(&mut b, 20, 2 << 8 | 1);
            put_int(&mut b, 24, 3 << 8 | 2);
            put_int(&mut b, 28, 1 << 8 | 1);
            put_int(&mut b, 32, 0x0000_0300);
            put_int(&mut b, 36, 3 << 8 | 1);
            b
        }
        "negative" => {
            let mut b = vec![0; 3 * 4096];
            put_int(&mut b, 0, 0xffff_ff01_u32 as i32);
            b
        }
        "far" => {
            let mut b = vec![0; 3 * 4096];
            put_int(&mut b, 0, 0x7fff_ff01);
            b
        }
        _ => panic!("unknown case {name}"),
    })
}

#[test]
fn odd_files_open_as_in_java() {
    let cases = rows("open");
    assert_eq!(cases.len(), 8);
    for f in &cases {
        let path = scratch(&format!("open-{}.mcr", f[0]));
        if let Some(bytes) = odd_file(f[0]) {
            std::fs::write(&path, bytes).unwrap();
        }
        let got = match RegionFile::open(&path) {
            Ok(mut rf) => {
                let free: String = rf.sector_free().iter().map(|&f| if f { '1' } else { '0' }).collect();
                let added = rf.take_added_bytes();
                rf.close();
                let after = std::fs::read(&path).unwrap();
                format!("ok {} {} {free} {added}", after.len(), crc(&after))
            }
            Err(e) => {
                let after = std::fs::read(&path).unwrap();
                format!("err {} {} {}", java_error(&e), after.len(), crc(&after))
            }
        };
        assert_eq!(got, f[1..].join(" "), "open {}", f[0]);
        std::fs::remove_file(&path).unwrap();
    }
}

// ------------------------------------------------------------------------------------------------- read

fn unhex(s: &str) -> Vec<u8> {
    (0..s.len() / 2).map(|i| u8::from_str_radix(&s[2 * i..2 * i + 2], 16).unwrap()).collect()
}

/// RegionRef's `chunk`: an offset entry, and a chunk at `sector`.
fn chunk(file: &mut [u8], index: usize, sector: usize, sectors: i32, length: i32, version: u8, data: &[u8]) {
    put_int(file, index * 4, (sector as i32) << 8 | sectors);
    put_int(file, sector * 4096, length);
    file[sector * 4096 + 4] = version;
    let n = data.len().min(file.len() - sector * 4096 - 5);
    file[sector * 4096 + 5..sector * 4096 + 5 + n].copy_from_slice(&data[..n]);
}

/// RegionRef's hand-made file of odd chunks.
fn read_file(z: &[u8], g: &[u8]) -> Vec<u8> {
    let mut f = vec![0u8; 22 * 4096];
    chunk(&mut f, 0, 2, 1, z.len() as i32 + 1, 2, z);
    chunk(&mut f, 1, 3, 1, g.len() as i32 + 1, 1, g);
    chunk(&mut f, 2, 4, 1, z.len() as i32 + 1, 3, z);
    chunk(&mut f, 3, 5, 1, 4097, 2, z);
    chunk(&mut f, 4, 6, 1, 0, 2, z);
    chunk(&mut f, 5, 7, 1, 1, 2, z);
    put_int(&mut f, 6 * 4, 40 << 8 | 1);
    put_int(&mut f, 7 * 4, 0xffff_ff00_u32 as i32);
    chunk(&mut f, 8, 8, 1, z.len() as i32 + 200, 2, z);
    let mut bad = z.to_vec();
    bad[5] ^= 0x40;
    chunk(&mut f, 9, 9, 1, bad.len() as i32 + 1, 2, &bad);
    chunk(&mut f, 10, 10, 1, i32::MIN, 2, z);
    chunk(&mut f, 11, 11, 1, -5, 2, z);
    let mut bad_header = g.to_vec();
    bad_header[0] = 0x1e;
    chunk(&mut f, 12, 12, 1, bad_header.len() as i32 + 1, 1, &bad_header);
    chunk(&mut f, 13, 13, 1, 1, 1, g);
    chunk(&mut f, 14, 14, 1, 6, 1, g);
    let mut bad_trailer = g.to_vec();
    let n = bad_trailer.len();
    bad_trailer[n - 3] ^= 1;
    chunk(&mut f, 15, 15, 1, bad_trailer.len() as i32 + 1, 1, &bad_trailer);
    chunk(&mut f, 16, 16, 1, z.len() as i32 / 2, 2, z);
    chunk(&mut f, 17, 17, 2, 4096 * 2, 2, z);
    chunk(&mut f, 18, 21, 1, 4096, 2, z);
    chunk(&mut f, 19, 20, 1, z.len() as i32 + 1, 0, z);
    put_int(&mut f, 20 * 4, 19 << 8);
    put_int(&mut f, 19 * 4096, z.len() as i32 + 1);
    f[19 * 4096 + 4] = 2;
    f
}

#[test]
fn chunks_read_as_in_java() {
    let data = &rows("read-data")[0];
    let (z, g) = (unhex(data[0]), unhex(data[1]));
    let file = read_file(&z, &g);
    let expected_file = &rows("read-file")[0];
    assert_eq!(vec![file.len().to_string(), crc(&file).to_string()], *expected_file, "the same file as Java's");
    let path = scratch("read.mcr");
    std::fs::write(&path, &file).unwrap();
    let mut rf = RegionFile::open(&path).unwrap();
    let cases = rows("read");
    assert_eq!(cases.len(), 21);
    for f in &cases {
        let i: i32 = f[0].parse().unwrap();
        let got = match rf.read_chunk(i, 0) {
            Ok(None) => "null".to_string(),
            Ok(Some(raw)) => match raw.inflate() {
                (bytes, None) => format!("stream {} {} -", bytes.len(), crc(&bytes)),
                (_, Some(e)) => {
                    let msg = e.to_string();
                    let class = if msg.starts_with("Unexpected end") { "EOFException" } else { "ZipException" };
                    format!("stream - - {class} {}", msg.replace(' ', "_"))
                }
            },
            // Java: new byte[length - 1] throws; for Integer.MIN_VALUE, length - 1 wraps and the JVM refuses the size.
            Err(RegionError::BadLength(i32::MIN)) => {
                "err OutOfMemoryError Requested_array_size_exceeds_VM_limit".to_string()
            }
            Err(RegionError::BadLength(n)) => format!("err NegativeArraySizeException {}", n - 1),
            Err(e) => panic!("read {i}: {e:?}"),
        };
        assert_eq!(got, f[1..].join(" "), "read {i}");
    }
    rf.close();
    std::fs::remove_file(&path).unwrap();
}
