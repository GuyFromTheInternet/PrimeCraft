//! Stats and achievements against the Java game: every stat with its id, class, flags, map id, format, item and name;
//! `allStats` and the screens' lists in order; the four arrays; every achievement with its place, parent, icon,
//! frame and description; and the value formats on 4,659 values, with the decimal point of a US machine and of a
//! Russian one.
//!
//! Regenerate the data with (see tools/java-ref/StatsRef.java):
//!
//! ```sh
//! JAVA="C:/Program Files/Java/jdk-25/bin/java.exe"
//! CP="D:/Downoloads/MinecraftMod/minecraft/bin;D:/Downoloads/MinecraftMod/jars/minecraft.jar"
//! US=(-Duser.language=en -Duser.country=US)
//! RU=(-Duser.language=ru -Duser.country=RU)
//! "$JAVA" "${US[@]}" -cp "$CP" tools/java-ref/StatsRef.java registry | gzip -9n > crates/world/tests/data/stats_registry.txt.gz.new
//! "$JAVA" "${US[@]}" -cp "$CP" tools/java-ref/StatsRef.java formats | gzip -9n > crates/world/tests/data/stats_formats_en.txt.gz.new
//! "$JAVA" "${RU[@]}" -cp "$CP" tools/java-ref/StatsRef.java formats | gzip -9n > crates/world/tests/data/stats_formats_ru.txt.gz.new
//! ```
//!
//! then rename each `.new` file over the old one. Java's text went through a language in which every key reads
//! `{key:%s}`; [`Keys`] is the same language here.

mod common;

use common::*;
use pc_world::stats::{Stat, StatKind, StatValueFormat, Translator, stats};

/// The language StatsRef swaps in: every key reads `{key:%s}`, and `String.format` fills the `%s`.
struct Keys {
    decimal: char,
}

impl Translator for Keys {
    fn get(&self, key: &str) -> String {
        format!("{{{key}:%s}}")
    }

    fn get_with(&self, key: &str, args: &[&str]) -> String {
        format!("{{{key}:{}}}", args[0])
    }

    fn decimal_separator(&self) -> char {
        self.decimal
    }
}

const US: Keys = Keys { decimal: '.' };

fn kind(stat: &Stat) -> &'static str {
    match stat.kind {
        StatKind::General => "general",
        StatKind::Item { .. } => "item",
        StatKind::Achievement(_) => "achievement",
    }
}

fn format_name(f: StatValueFormat) -> &'static str {
    match f {
        StatValueFormat::Plain => "plain",
        StatValueFormat::Time => "time",
        StatValueFormat::Distance => "distance",
    }
}

fn ids<'a>(list: impl Iterator<Item = &'a Stat>) -> Vec<V> {
    list.map(|st| s(st.id)).collect()
}

#[test]
fn registry_matches_java() {
    let all = stats();
    let data = read_gz("stats_registry.txt.gz");
    let mut m = Mismatches::default();
    let mut seen_stats = 0;
    let mut arrays: [Vec<(i32, i32)>; 4] = Default::default();
    let mut achievements = 0;
    for line in data.lines() {
        let t: Vec<&str> = line.split(['\t', ' ']).collect();
        match t[0] {
            "stat" => {
                let t: Vec<&str> = line.split('\t').collect();
                let id: i32 = t[1].parse().unwrap();
                seen_stats += 1;
                let Some(stat) = all.get_stat(id) else {
                    m.note(format!("stat {id}: java has it, rust not"));
                    continue;
                };
                let rust = [
                    s(stat.id),
                    s(kind(stat)),
                    b(stat.local_only),
                    s(stat.map_id.unwrap_or("null")),
                    s(format_name(stat.value_format)),
                    s(stat.get_item_id().map_or("-".to_owned(), |i| i.to_string())),
                    s(stat.get_name(&US)),
                    b(stat.is_achievement()),
                    b(all.all_stats().any(|st| st.id == id)),
                ];
                m.whole(format!("stat {id}"), &t[1..], &rust);
            }
            "all" => m.whole("allStats", &t[1..], &ids(all.all_stats())),
            "general" => m.whole("general", &t[1..], &ids(all.general())),
            "items" => m.whole("itemStats", &t[1..], &ids(all.item_stats())),
            "blocks" => m.whole("blockStats", &t[1..], &ids(all.block_stats())),
            "blockMined" | "itemCrafted" | "itemUsed" | "itemBroken" => {
                let which = ["blockMined", "itemCrafted", "itemUsed", "itemBroken"].iter().position(|&a| a == t[0]);
                arrays[which.unwrap()].push((t[1].parse().unwrap(), t[2].parse().unwrap()));
            }
            "achievement" => {
                let t: Vec<&str> = line.split('\t').collect();
                let i: usize = t[1].parse().unwrap();
                achievements += 1;
                let Some(stat) = all.achievements().nth(i) else {
                    m.note(format!("achievement {i}: java has it, rust not"));
                    continue;
                };
                let a = stat.as_achievement().expect("an achievement");
                let rust = [
                    s(i),
                    s(stat.id),
                    s(a.x),
                    s(a.y),
                    s(all.get_parent(stat).map_or("-".to_owned(), |p| p.id.to_string())),
                    b(a.has_other_frame()),
                    s(format!("{}:{}:{}", a.icon.id, a.icon.count, a.icon.get_aux_value())),
                    s(stat.get_name(&US)),
                    s(a.get_description(&US, "E")),
                ];
                m.whole(format!("achievement {i}"), &t[1..], &rust);
            }
            "bounds" => m.whole("bounds", &t[1..], &[s(all.min_x), s(all.min_y), s(all.max_x), s(all.max_y)]),
            other => panic!("line {other}"),
        }
    }
    let rust_arrays: [&dyn Fn(i32) -> Option<&'static Stat>; 4] =
        [&|i| all.block_mined(i), &|i| all.item_crafted(i), &|i| all.item_used(i), &|i| all.item_broken(i)];
    for (k, java) in arrays.iter().enumerate() {
        let rust: Vec<(i32, i32)> = (0..32000).filter_map(|i| rust_arrays[k](i).map(|st| (i, st.id))).collect();
        if *java != rust {
            m.note(format!("array {k}: java {} slots, rust {}; first difference {:?}", java.len(), rust.len(), {
                java.iter().zip(&rust).find(|(j, r)| j != r)
            }));
        }
    }
    if seen_stats != all.registered().len() {
        m.note(format!("java has {seen_stats} stats, rust {}", all.registered().len()));
    }
    assert_eq!(achievements, 16);
    assert!(seen_stats > 490 && arrays.iter().map(Vec::len).sum::<usize>() > 400);
    m.finish("stats registry");
}

#[test]
fn value_formats_match_java() {
    let mut m = Mismatches::default();
    let mut values = 0;
    for (file, decimal) in [("stats_formats_en.txt.gz", '.'), ("stats_formats_ru.txt.gz", ',')] {
        let tr = Keys { decimal };
        for line in read_gz(file).lines() {
            let t: Vec<&str> = line.split('\t').collect();
            assert_eq!(t[0], "fmt");
            let v: i32 = t[1].parse().unwrap();
            let rust = [
                s(v),
                s(StatValueFormat::Plain.format(v, &tr)),
                s(StatValueFormat::Time.format(v, &tr)),
                s(StatValueFormat::Distance.format(v, &tr)),
            ];
            m.whole(format!("{file} {v}"), &t[1..], &rust);
            values += 3;
        }
    }
    assert!(values > 27000, "{values} values");
    m.finish("value formats");
}
