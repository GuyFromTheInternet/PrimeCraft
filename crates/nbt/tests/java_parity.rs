//! Parity with the Java game's NBT classes and the harness's Snbt, against tests/data/nbt_ref.txt.gz: the output of
//! tools/java-ref/NbtRef.java on JDK 25 (its header says how to make it again). Every case Java ran is run here the
//! same way, from the same seeds, and must come out the same.

use flate2::Crc;
use flate2::read::GzDecoder;
use pc_core::java::JavaRandom;
use pc_nbt::java_hash_map::spread_hash;
use pc_nbt::{CompoundTag, ListTag, NbtError, snbt};
use std::collections::HashMap;
use std::io::Read;
use std::sync::OnceLock;

fn reference() -> &'static str {
    static DATA: OnceLock<String> = OnceLock::new();
    DATA.get_or_init(|| {
        let path = concat!(env!("CARGO_MANIFEST_DIR"), "/tests/data/nbt_ref.txt.gz");
        let gz = std::fs::read(path).expect("reference data");
        let mut text = String::new();
        GzDecoder::new(&gz[..]).read_to_string(&mut text).expect("gzip");
        text
    })
}

/// The lines of a section, split into fields, without the key.
fn section(key: &str) -> Vec<Vec<&'static str>> {
    let rows: Vec<Vec<&str>> = reference()
        .lines()
        .filter_map(|l| {
            let mut f = l.split(' ');
            (f.next() == Some(key)).then(|| f.collect())
        })
        .collect();
    assert!(!rows.is_empty(), "no {key} lines in the reference data");
    rows
}

/// NbtRef's `esc`: printable ASCII but backslash stays, every other UTF-16 unit is `\uXXXX`; empty is `\e`.
fn esc(s: &str) -> String {
    let mut out = String::new();
    for c in s.encode_utf16() {
        if c > 32 && c < 127 && c != u16::from(b'\\') {
            out.push(c as u8 as char);
        } else {
            out.push_str(&format!("\\u{c:04x}"));
        }
    }
    if out.is_empty() { "\\e".into() } else { out }
}

fn unesc(s: &str) -> String {
    if s == "\\e" {
        return String::new();
    }
    let mut units = Vec::new();
    let b = s.as_bytes();
    let mut i = 0;
    while i < b.len() {
        if b[i] == b'\\' && b.get(i + 1) == Some(&b'u') {
            units.push(u16::from_str_radix(&s[i + 2..i + 6], 16).unwrap());
            i += 6;
        } else {
            units.push(u16::from(b[i]));
            i += 1;
        }
    }
    String::from_utf16(&units).expect("no lone surrogates in the inputs")
}

fn hex(b: &[u8]) -> String {
    if b.is_empty() {
        return "-".into();
    }
    b.iter().map(|x| format!("{x:02x}")).collect()
}

fn unhex(s: &str) -> Vec<u8> {
    if s == "-" {
        return Vec::new();
    }
    (0..s.len() / 2).map(|i| u8::from_str_radix(&s[2 * i..2 * i + 2], 16).unwrap()).collect()
}

fn crc(b: &[u8]) -> u32 {
    let mut c = Crc::new();
    c.update(b);
    c.sum()
}

/// Checks a Rust error against the Java exception's class and escaped message.
fn check_error(class: &str, msg: &str, e: &NbtError, ctx: &str) {
    let ok = match (class, e) {
        ("EOFException", NbtError::Eof) => msg == "\\null",
        ("EOFException" | "ZipException" | "UTFDataFormatException", NbtError::Compression(m) | NbtError::Utf(m)) => {
            esc(m) == msg
        }
        ("IOException", NbtError::RootNotCompound) => esc(&e.to_string()) == msg,
        // Tag.newTag returned null for the type; Java's message names a local variable.
        ("NullPointerException", NbtError::UnknownTagType(_)) => true,
        ("NegativeArraySizeException", NbtError::NegativeLength(n)) => n.to_string() == msg,
        ("UTFDataFormatException", NbtError::StringTooLong { .. }) => esc(&e.to_string()) == msg,
        _ => false,
    };
    assert!(ok, "{ctx}: Java threw {class} {msg}, Rust gave {e:?}");
}

/// Checks `pc_nbt::read` of `bytes` against a `read` or `mutate` outcome. Returns whether Java read it.
fn check_read(bytes: &[u8], outcome: &[&str], ctx: &str) -> bool {
    let rust = pc_nbt::read(bytes);
    match outcome {
        ["ok", "lone", ..] => {
            // A lone surrogate is U+FFFD here (docs/reports/WP01.md), so only success is compared.
            assert!(rust.is_ok(), "{ctx}: Java read it, Rust gave {:?}", rust.err());
        }
        ["ok", len, sum, h] => {
            let (name, tag) = rust.unwrap_or_else(|e| panic!("{ctx}: Java read it, Rust gave {e:?}"));
            let w = pc_nbt::write(&name, &tag).unwrap();
            assert_eq!(w.len().to_string(), *len, "{ctx}: length written back");
            assert_eq!(crc(&w).to_string(), *sum, "{ctx}: bytes written back");
            if *h != "-" {
                assert_eq!(hex(&w), *h, "{ctx}");
            }
        }
        // Java runs out of memory on a list of 2^31 - 1 End tags; Rust keeps their count. Either way, no panic.
        ["err", "OutOfMemoryError", ..] => return false,
        ["err", class, msg] => check_error(class, msg, &rust.expect_err(ctx), ctx),
        _ => panic!("{ctx}: bad outcome {outcome:?}"),
    }
    outcome[0] == "ok"
}

// ------------------------------------------------------------------------------------------------- order

const ALNUM: &[u8] = b"ABCDEFGHIJKLMNOPQRSTUVWXYZabcdefghijklmnopqrstuvwxyz0123456789_";
const UNI: [&str; 9] = ["a", "\u{44f}", "\u{4e2d}", "\u{1F600}", "\0", "\u{e9}", "Z", "\u{ffff}", "7"];

/// NbtRef's `key(r, gen)`.
fn key(r: &mut JavaRandom, generator: i32) -> String {
    match generator {
        0 => {
            let len = 1 + r.next_int_bounded(12);
            (0..len).map(|_| ALNUM[r.next_int_bounded(ALNUM.len() as i32) as usize] as char).collect()
        }
        1 => {
            let len = 1 + r.next_int_bounded(3);
            (0..len).map(|_| (b'a' + r.next_int_bounded(6) as u8) as char).collect()
        }
        2 => {
            if r.next_boolean() {
                return key(r, 0);
            }
            let n = 2 + r.next_int_bounded(5);
            (0..n).map(|_| if r.next_boolean() { "Aa" } else { "BB" }).collect()
        }
        3 => {
            let len = 1 + r.next_int_bounded(6);
            (0..len).map(|_| UNI[r.next_int_bounded(UNI.len() as i32) as usize]).collect()
        }
        _ => loop {
            let k = key(r, 0);
            if spread_hash(&k) & 63 == 0 {
                return k;
            }
        },
    }
}

fn index_of(pool: &[String], k: &str) -> i32 {
    pool.iter().position(|p| p == k).map_or(-1, |i| i as i32)
}

fn order_hash(t: &CompoundTag, pool: &[String]) -> i32 {
    t.iter().fold(0i32, |h, (k, _)| h.wrapping_mul(31).wrapping_add(index_of(pool, k)))
}

#[test]
fn compound_order_matches_java_hash_map() {
    let key_rows = section("order-keys");
    let keys: HashMap<&str, &[&str]> = key_rows.iter().map(|f| (f[0], &f[1..])).collect();
    let rows = section("order");
    let mut checkpoints = 0;
    for f in &rows {
        let seed: i64 = f[0].parse().unwrap();
        let generator: i32 = f[1].parse().unwrap();
        let (pool_bound, ops_bound, remove_pct): (i32, i32, i32) =
            (f[2].parse().unwrap(), f[3].parse().unwrap(), f[4].parse().unwrap());
        let mut r = JavaRandom::new(seed);
        let pool_size = 1 + r.next_int_bounded(if generator == 4 { pool_bound.min(400) } else { pool_bound });
        let pool: Vec<String> = (0..pool_size).map(|_| key(&mut r, generator)).collect();
        let mut t = CompoundTag::new();
        let ops = 1 + r.next_int_bounded(ops_bound);
        let mut checks = Vec::new();
        for op in 0..ops {
            let k = r.next_int_bounded(pool_size) as usize;
            if r.next_int_bounded(100) < remove_pct {
                t.remove(&pool[k]);
            } else {
                t.put_int(pool[k].clone(), op);
            }
            if op % 97 == 96 {
                checks.push(order_hash(&t, &pool).to_string());
            }
        }
        assert_eq!(checks, f[5..], "order seed {seed}: checkpoints");
        checkpoints += checks.len();
        let order: Vec<String> = t.iter().map(|(k, _)| index_of(&pool, k).to_string()).collect();
        assert_eq!(order, keys[f[0]], "order seed {seed}: final order");
    }
    assert_eq!(rows.len(), 120);
    assert!(checkpoints > 500, "{checkpoints} checkpoints");
}

// ------------------------------------------------------------------------------------------------- nbt

/// NbtRef's `build(which)`, put for put.
fn build(which: i32) -> CompoundTag {
    let mut c = CompoundTag::new();
    match which {
        0 => {}
        1 => {
            c.put_byte("byte", -128);
            c.put_short("short", i16::MIN);
            c.put_int("int", i32::MIN);
            c.put_long("long", i64::MIN);
            c.put_float("float", -0.0);
            c.put_double("double", f64::from_bits(1));
            c.put_string("string", "");
            c.put_byte_array("bytes", vec![0u8, 1, 127, 0x80, 0xff]);
            c.put_boolean("bool", true);
            c.put_compound("empty", CompoundTag::new());
            c.put("list", ListTag::new());
        }
        2 => {
            c.put_float("nan", f32::from_bits(0x7fc0_0001));
            c.put_float("inf", f32::NEG_INFINITY);
            c.put_float("min", f32::from_bits(1));
            c.put_float("max", f32::MAX);
            c.put_double("dnan", f64::from_bits(0x7ff8_0000_0000_0123));
            c.put_double("dinf", f64::INFINITY);
            c.put_double("e7", 1.0e7);
            c.put_double("e7m", 9_999_999.999_999_998);
            c.put_double("e-3", 0.001);
            c.put_double("e-3m", 9.999_999_999_999_998e-4);
            c.put_float("f7", 1.0e7);
            c.put_float("f-3", 0.001);
            c.put_double("third", 1.0 / 3.0);
            c.put_float("tenth", 0.1);
            c.put_double("d2e-323", 2.0 * f64::from_bits(1));
            c.put_float("f3e-45", 3.0 * f32::from_bits(1));
            c.put_double("big", 1.0e23);
            c.put_double("neg", -123_456.789);
        }
        3 => {
            c.put_string("nul", "a\0b");
            c.put_string("ru", "\u{41f}\u{440}\u{438}\u{432}\u{435}\u{442}, \u{43c}\u{438}\u{440}");
            c.put_string("emoji", "\u{1F600}!");
            c.put_string("quote", "say \"hi\" \\ back");
            c.put_string("\u{43a}\u{43b}\u{44e}\u{447}", "key in Russian");
            c.put_string("with space", "x");
            c.put_string("a.b-c+d_e", "bare key");
            c.put_string("", "empty key");
            c.put_string("max", "a".repeat(65535));
            c.put_string("max3", "\u{20ac}".repeat(21845));
        }
        4 => {
            c.put("ends", ListTag::End(3));
            c.put("bytes", ListTag::Byte(vec![1, -1]));
            c.put("shorts", ListTag::Short(vec![300]));
            c.put("ints", ListTag::Int(vec![1, 2, 3]));
            c.put("longs", ListTag::Long(vec![1 << 40]));
            c.put("floats", ListTag::Float(vec![0.5, -2.0]));
            c.put("doubles", ListTag::Double(vec![1.0, 2.5, -0.0]));
            c.put("arrays", ListTag::ByteArray(vec![vec![], vec![9]]));
            c.put("strings", ListTag::String(vec!["x".into(), String::new()]));
            let deep = ListTag::List(vec![ListTag::String(vec!["deep".into()])]);
            c.put("lists", ListTag::List(vec![ListTag::new(), ListTag::Int(vec![7]), deep]));
            let mut inner = CompoundTag::new();
            inner.put_short("id", 3);
            inner.put_byte("Count", 64);
            c.put("compounds", ListTag::Compound(vec![inner, CompoundTag::new()]));
        }
        5 => {
            // Java builds from the outside in; each compound gets "depth" and then its child, so building from the
            // inside out makes the same puts in the same order.
            let mut child: Option<CompoundTag> = None;
            for i in (0..40).rev() {
                let mut next = CompoundTag::new();
                next.put_int("depth", i);
                if let Some(ch) = child.take() {
                    next.put_compound(format!("c{}", (i + 1) % 3), ch);
                }
                child = Some(next);
            }
            c.put_compound("c0", child.unwrap());
        }
        6 => {
            c.put_string("id", "Item");
            c.put("Pos", ListTag::Double(vec![12.5, 64.0, -3.25]));
            c.put("Motion", ListTag::Double(vec![f64::from_bits(1), 0.0, -f64::from_bits(1)]));
            c.put("Rotation", ListTag::Float(vec![90.0, 0.0]));
            c.put_float("FallDistance", 0.0);
            c.put_short("Fire", -1);
            c.put_short("Air", 300);
            c.put_boolean("OnGround", true);
            c.put_short("Health", 5);
            c.put_short("Age", 1234);
            let mut item = CompoundTag::new();
            item.put_short("id", 4);
            item.put_byte("Count", 1);
            item.put_short("Damage", 0);
            c.put_compound("Item", item);
        }
        7 => {
            for i in 0..30 {
                c.put_int(format!("k{i}"), i);
            }
            c.put_string("k3", "again");
            c.remove("k7");
            c.remove("missing");
            c.put_long("k7", 7);
        }
        _ => unreachable!(),
    }
    c
}

#[test]
fn built_compounds_write_as_java_writes_them() {
    let rows = section("nbt");
    let snbt_rows = section("nbt-snbt");
    for (f, s) in rows.iter().zip(&snbt_rows) {
        let i: i32 = f[0].parse().unwrap();
        let c = build(i);
        assert_eq!(hex(&pc_nbt::write("", &c).unwrap()), f[1], "nbt {i}");
        assert_eq!(esc(&snbt::write(&c)), s[1], "nbt-snbt {i}");
        // What was written reads back to the same compound and the same bytes.
        let bytes = pc_nbt::write("", &c).unwrap();
        let (name, back) = pc_nbt::read(&bytes).unwrap();
        assert_eq!(hex(&pc_nbt::write(&name, &back).unwrap()), f[1], "nbt {i} again");
    }
    assert_eq!(rows.len(), 8);

    let named = section("nbt-named");
    assert_eq!(hex(&pc_nbt::write("Root name", &build(6)).unwrap()), named[0][0]);

    let too_long = section("nbt-toolong");
    let mut c = CompoundTag::new();
    c.put_string("s", "\u{44f}".repeat(32768));
    let e = pc_nbt::write("", &c).unwrap_err();
    check_error(too_long[0][0], too_long[0][1], &e, "nbt-toolong");
}

// ------------------------------------------------------------------------------------------------- read

#[test]
fn reads_and_fails_as_java_does() {
    let rows = section("read");
    for f in &rows {
        check_read(&unhex(f[1]), &f[2..], &format!("read {} ({})", f[0], f[1]));
    }
    assert_eq!(rows.len(), 54);
}

/// NbtRef's `mutate`.
fn mutate(input: &[u8], r: &mut JavaRandom) -> Vec<u8> {
    let mut b = input.to_vec();
    let n = 1 + r.next_int_bounded(4);
    for _ in 0..n {
        let kind = r.next_int_bounded(4);
        if b.is_empty() {
            break;
        }
        let at = r.next_int_bounded(b.len() as i32) as usize;
        match kind {
            0 => b[at] = r.next_int_bounded(256) as u8,
            1 => b.truncate(at),
            2 => b.insert(at, r.next_int_bounded(256) as u8),
            _ => {
                b.remove(at);
            }
        }
    }
    b
}

#[test]
fn mutated_input_reads_and_fails_as_java_does() {
    let mut base = build(6);
    base.put("Inventory", ListTag::Compound(vec![build(4), build(1)]));
    let bytes = pc_nbt::write("", &base).unwrap();
    assert_eq!(hex(&bytes), section("mutate-base")[0][0]);
    let rows = section("mutate");
    let mut read = 0;
    for f in &rows {
        let seed: i64 = f[0].parse().unwrap();
        let m = mutate(&bytes, &mut JavaRandom::new(seed));
        if check_read(&m, &f[1..], &format!("mutate {seed}")) {
            read += 1;
        }
    }
    assert_eq!(rows.len(), 4000);
    assert!(read > 500 && read < 3500, "{read} of the mutations read");
}

#[test]
fn gzip_reads_and_fails_as_java_does() {
    let rows = section("gzip");
    for f in &rows {
        let ctx = format!("gzip {}", f[0]);
        let rust = pc_nbt::read_compressed(&unhex(f[1]));
        match &f[2..] {
            ["ok", len, sum] => {
                let (name, tag) = rust.unwrap_or_else(|e| panic!("{ctx}: Java read it, Rust gave {e:?}"));
                let w = pc_nbt::write(&name, &tag).unwrap();
                assert_eq!((w.len().to_string(), crc(&w).to_string()), (len.to_string(), sum.to_string()), "{ctx}");
            }
            ["err", class, msg] => check_error(class, msg, &rust.expect_err(&ctx), &ctx),
            other => panic!("{ctx}: bad outcome {other:?}"),
        }
    }
    assert_eq!(rows.len(), 13);
}

// ------------------------------------------------------------------------------------------------- snbt

fn snbt_outcome(r: Result<String, snbt::SnbtError>) -> String {
    match r {
        Ok(s) => format!("ok {s}"),
        Err(e @ snbt::SnbtError::Harness(_)) => format!("err HarnessException {}", esc(&e.to_string())),
        Err(e @ snbt::SnbtError::NumberFormat(_)) => format!("err NumberFormatException {}", esc(&e.to_string())),
    }
}

#[test]
fn snbt_parses_and_prints_as_java_does() {
    let rows = section("snbt");
    let compound_rows = section("snbt-compound");
    for (f, c) in rows.iter().zip(&compound_rows) {
        let text = unesc(f[1]);
        let got = snbt_outcome(snbt::parse(&text).map(|t| {
            let mut named = Vec::new();
            pc_nbt::write_named_tag("", &t, &mut named).unwrap();
            format!("{} {}", esc(&snbt::write(&t)), hex(&named))
        }));
        assert_eq!(got, f[2..].join(" "), "snbt {} {}", f[0], f[1]);
        let got = snbt_outcome(snbt::parse_compound(&text).map(|t| esc(&snbt::write(&t))));
        assert_eq!(got, c[1..].join(" "), "snbt-compound {} {}", f[0], f[1]);
    }
    assert_eq!(rows.len(), 119);
}

/// NbtRef's MERGE_CASES.
const MERGE_CASES: [(&str, &str); 20] = [
    ("{Health:20s,Pos:[1.0d,2.0d,3.0d]}", "{Health:5,Pos:[4,5,6]}"),
    ("{a:1b}", "{a:2.7}"),
    ("{a:1.5f}", "{a:2L}"),
    ("{a:100L}", "{a:1e20}"),
    ("{a:1}", "{a:\"x\"}"),
    ("{a:\"x\"}", "{a:5}"),
    ("{a:{b:1s,c:2}}", "{a:{b:9,d:4}}"),
    ("{a:{b:1}}", "{a:5}"),
    ("{a:5}", "{a:{b:1}}"),
    ("{a:[1b,2b]}", "{a:[3,4,5]}"),
    ("{a:[]}", "{a:[3,4]}"),
    ("{a:[\"s\"]}", "{a:[3]}"),
    ("{a:[{x:1}]}", "{a:[{y:2}]}"),
    ("{a:[1.0f]}", "{a:[2,3]}"),
    ("{a:[1L]}", "{a:[]}"),
    ("{}", "{z:1,y:2,x:3,w:4,v:5,u:6,t:7,s:8,r:9,q:10,p:11,o:12,n:13,m:14,l:15,k:16,j:17}"),
    ("{a:1,b:2,c:3,d:4,e:5,f:6,g:7,h:8,i:9,j:10,k:11,l:12}", "{m:13,n:14,o:15,AaAa:1,BBBB:2,AaBB:3,BBAa:4}"),
    ("{Motion:[0.0d,0.0d,0.0d]}", "{Motion:[1,2.5,-3]}"),
    ("{a:1s}", "{a:2147483647}"),
    ("{a:1b}", "{a:-1e30}"),
];

#[test]
fn merge_matches_java() {
    let rows = section("merge");
    assert_eq!(rows.len(), MERGE_CASES.len());
    for (f, (target, patch)) in rows.iter().zip(MERGE_CASES) {
        let got = snbt_outcome((|| {
            let mut t = snbt::parse_compound(target)?;
            snbt::merge(&mut t, &snbt::parse_compound(patch)?);
            Ok(format!("{} {}", esc(&snbt::write(&t)), hex(&pc_nbt::write("", &t).unwrap())))
        })());
        assert_eq!(got, f[1..].join(" "), "merge {}", f[0]);
    }
}

const PATH_ROOT: &str =
    "{Items:[{id:3s,Count:5b,tag:{x:1}},{id:4s}],Pos:[1.0d,2.0d,3.0d],a:{b:{c:7}},s:\"str\",'odd key':1,e:[]}";

#[test]
fn path_and_matches_match_java() {
    let root = snbt::parse_compound(PATH_ROOT).unwrap();
    let rows = section("path");
    for f in &rows {
        let got = match snbt::path(&root, &unesc(f[1])) {
            Ok(None) => "null".to_string(),
            Ok(Some(t)) => format!("ok {}", esc(&snbt::write(t))),
            Err(e) => snbt_outcome(Err(e)),
        };
        assert_eq!(got, f[2..].join(" "), "path {} {}", f[0], f[1]);
    }
    assert_eq!(rows.len(), 30);

    let rows = section("matches");
    for f in &rows {
        let got = snbt_outcome(
            snbt::path(&root, &unesc(f[1])).and_then(|t| snbt::matches(t, &unesc(f[2]))).map(|b| b.to_string()),
        );
        assert_eq!(got, f[3..].join(" "), "matches {} {} {}", f[0], f[1], f[2]);
    }
    assert_eq!(rows.len(), 23);
}

// ------------------------------------------------------------------------------------------------- numbers

#[test]
fn float_and_double_to_string_match_java() {
    let rows = section("f2s");
    for f in &rows {
        let v = f32::from_bits(u32::from_str_radix(f[0], 16).unwrap());
        assert_eq!(snbt::float_to_string(v), f[1], "f2s {}", f[0]);
    }
    assert!(rows.len() > 6000);
    let rows = section("d2s");
    for f in &rows {
        let v = f64::from_bits(u64::from_str_radix(f[0], 16).unwrap());
        assert_eq!(snbt::double_to_string(v), f[1], "d2s {}", f[0]);
    }
    assert!(rows.len() > 7000);
}

#[test]
fn a_million_floats_and_doubles_match_java() {
    let f = &section("f2s-crc")[0];
    let d = &section("d2s-crc")[0];
    let mut r = JavaRandom::new(f[0].parse().unwrap());
    let n: usize = f[1].parse().unwrap();
    let (mut fc, mut dc) = (Crc::new(), Crc::new());
    for _ in 0..n {
        fc.update(snbt::float_to_string(f32::from_bits(r.next_int() as u32)).as_bytes());
        fc.update(snbt::float_to_string(r.next_int_bounded(1_000_000) as f32 / 1000.0).as_bytes());
        dc.update(snbt::double_to_string(f64::from_bits(r.next_long() as u64)).as_bytes());
        dc.update(snbt::double_to_string(f64::from(r.next_int_bounded(10_000_000)) / 10000.0).as_bytes());
    }
    assert_eq!(fc.sum().to_string(), f[2], "Float.toString");
    assert_eq!(dc.sum().to_string(), d[2], "Double.toString");
}

#[test]
fn decimal_parsing_matches_java() {
    let rows = section("parse");
    for f in &rows {
        let fl: f32 = f[0].parse().unwrap();
        let d: f64 = f[0].parse().unwrap();
        assert_eq!(format!("{:x}", fl.to_bits()), f[1], "parseFloat {}", f[0]);
        assert_eq!(format!("{:x}", d.to_bits()), f[2], "parseDouble {}", f[0]);
    }
    assert_eq!(rows.len(), 3000);
}
