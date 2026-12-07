//! The readers and the SNBT parser on arbitrary and mutated input: they must return, never panic, and what they
//! accept must write and read back to the same bytes.

use pc_core::java::JavaRandom;
use pc_nbt::{CompoundTag, ListTag, snbt};

/// Valid NBT to mutate: every tag type, empty and nested lists, a list of End tags, long and non-ASCII strings.
fn seeds() -> Vec<Vec<u8>> {
    let mut all = CompoundTag::new();
    all.put_byte("b", -1);
    all.put_short("s", 300);
    all.put_int("i", -70000);
    all.put_long("l", 1 << 40);
    all.put_float("f", 0.5);
    all.put_double("d", -2.25);
    all.put_byte_array("ba", vec![1u8, 2, 3]);
    all.put_string("str", "\u{44f}\0\u{1F600}");
    all.put("empty", ListTag::new());
    all.put("ends", ListTag::End(2));
    all.put("nested", ListTag::List(vec![ListTag::Int(vec![1, 2]), ListTag::new(), ListTag::String(vec!["x".into()])]));
    let mut inner = CompoundTag::new();
    inner.put_short("id", 1);
    inner.put("Pos", ListTag::Double(vec![1.0, 2.0, 3.0]));
    all.put("items", ListTag::Compound(vec![inner.clone(), CompoundTag::new()]));
    all.put_compound("inner", inner);
    let mut wide = CompoundTag::new();
    for i in 0..40 {
        wide.put_int(format!("key{i}"), i);
    }
    let mut seeds = vec![pc_nbt::write("", &all).unwrap(), pc_nbt::write("root", &wide).unwrap()];
    seeds.push(pc_nbt::write("", &CompoundTag::new()).unwrap());
    seeds
}

fn mutate(input: &[u8], r: &mut JavaRandom) -> Vec<u8> {
    let mut b = input.to_vec();
    for _ in 0..1 + r.next_int_bounded(8) {
        if b.is_empty() {
            b.push(r.next_int_bounded(256) as u8);
            continue;
        }
        let at = r.next_int_bounded(b.len() as i32) as usize;
        match r.next_int_bounded(6) {
            0 => b[at] = r.next_int_bounded(256) as u8,
            1 => b.truncate(at),
            2 => b.insert(at, r.next_int_bounded(256) as u8),
            3 => {
                b.remove(at);
            }
            // A length or count field: the high bytes of a big-endian int.
            4 => b[at] = [0x00, 0x7f, 0x80, 0xff][r.next_int_bounded(4) as usize],
            _ => {
                let from = r.next_int_bounded(b.len() as i32) as usize;
                let len = r.next_int_bounded(16) as usize;
                let chunk: Vec<u8> = b[from..(from + len).min(b.len())].to_vec();
                b.splice(at..at, chunk);
            }
        }
    }
    b
}

fn random_bytes(r: &mut JavaRandom) -> Vec<u8> {
    let len = r.next_int_bounded(200) as usize;
    let mut b: Vec<u8> = (0..len).map(|_| r.next_int_bounded(256) as u8).collect();
    // Mostly past the root check, so the tag readers see them.
    if !b.is_empty() && r.next_int_bounded(4) != 0 {
        b[0] = 10;
    }
    b
}

/// Reads `bytes`; if they read, writes them, reads that, and checks the second write is the same.
fn read_and_round_trip(bytes: &[u8]) -> bool {
    let Ok((name, tag)) = pc_nbt::read(bytes) else {
        return false;
    };
    // A string of raw NULs can grow past 65535 bytes when written; Java fails on it the same way.
    let Ok(once) = pc_nbt::write(&name, &tag) else {
        return true;
    };
    // Compared as bytes: a NaN is not equal to itself.
    let (name2, tag2) = pc_nbt::read(&once).expect("what was written reads");
    assert_eq!(pc_nbt::write(&name2, &tag2).unwrap(), once, "writing is a fixed point");
    true
}

#[test]
fn arbitrary_bytes() {
    let mut r = JavaRandom::new(1);
    for _ in 0..20_000 {
        let b = random_bytes(&mut r);
        read_and_round_trip(&b);
        let _ = pc_nbt::read_named_tag(&b);
        let _ = pc_nbt::read_compressed(&b);
        let _ = pc_nbt::read_zlib(&b);
    }
}

#[test]
fn mutated_nbt() {
    let seeds = seeds();
    let mut r = JavaRandom::new(2);
    let mut read = 0;
    for i in 0..30_000 {
        let m = mutate(&seeds[i % seeds.len()], &mut r);
        if read_and_round_trip(&m) {
            read += 1;
        }
    }
    assert!(read > 1000, "only {read} mutations read");
}

#[test]
fn mutated_gzip_and_zlib() {
    let seeds = seeds();
    let mut r = JavaRandom::new(3);
    for i in 0..6_000 {
        let plain = &seeds[i % seeds.len()];
        let gz = mutate(&pc_nbt::io::gzip(plain), &mut r);
        let z = mutate(&pc_nbt::io::zlib(plain), &mut r);
        if let Ok((name, tag)) = pc_nbt::read_compressed(&gz) {
            let back = pc_nbt::read_compressed(&pc_nbt::write_compressed(&name, &tag).unwrap()).unwrap();
            assert_eq!(pc_nbt::write(&back.0, &back.1).unwrap(), pc_nbt::write(&name, &tag).unwrap());
        }
        if let Ok((name, tag)) = pc_nbt::read_zlib(&z) {
            let back = pc_nbt::read_zlib(&pc_nbt::write_zlib(&name, &tag).unwrap()).unwrap();
            assert_eq!(pc_nbt::write(&back.0, &back.1).unwrap(), pc_nbt::write(&name, &tag).unwrap());
        }
    }
}

const SNBT_PIECES: &[&str] = &[
    "{",
    "}",
    "[",
    "]",
    ":",
    ",",
    ";",
    "\"",
    "'",
    "\\",
    " ",
    "\t",
    "\u{3000}",
    "a",
    "B",
    "B;",
    "b",
    "s",
    "L",
    "f",
    "d",
    "e",
    "E",
    "1",
    "0",
    "9",
    "-",
    "+",
    ".",
    "_",
    "x",
    "true",
    "falſe",
    "NaN",
    "Infinity",
    "1e400",
    "\u{661}",
    "\u{44f}",
    "\u{1F600}",
    "\0",
    "2147483648",
    "-129",
    "1.5",
    "key",
    "\"q\"",
];

fn random_snbt(r: &mut JavaRandom) -> String {
    let n = r.next_int_bounded(40);
    (0..n).map(|_| SNBT_PIECES[r.next_int_bounded(SNBT_PIECES.len() as i32) as usize]).collect()
}

#[test]
fn snbt_on_arbitrary_text() {
    let mut r = JavaRandom::new(4);
    let root = snbt::parse_compound("{Items:[{id:3s,tag:{x:1}}],Pos:[1.0d,2.0d],s:\"str\",e:[]}").unwrap();
    let mut parsed = 0;
    for _ in 0..30_000 {
        let text = random_snbt(&mut r);
        if let Ok(tag) = snbt::parse(&text) {
            parsed += 1;
            let written = snbt::write(&tag);
            let again =
                snbt::parse(&written).unwrap_or_else(|e| panic!("{text:?} wrote {written:?}, which fails: {e}"));
            // Infinity prints as a word, which reads back as a string; everything else reads back the same.
            if !written.contains("Infinity") {
                assert_eq!(again, tag, "{text:?} wrote {written:?}");
            }
        }
        let _ = snbt::parse_compound(&text);
        if let Ok(found) = snbt::path(&root, &text) {
            let _ = snbt::matches(found, &random_snbt(&mut r));
        }
        if let Ok(mut target) = snbt::parse_compound(&text) {
            let patch = target.clone();
            snbt::merge(&mut target, &patch);
            snbt::merge(&mut target, &root);
        }
    }
    assert!(parsed > 500, "only {parsed} texts parsed");
}
