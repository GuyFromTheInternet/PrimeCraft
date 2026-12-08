//! The stats files against the Java game's: checksums, files written from the same counts, files read (good ones,
//! ones whose checksum fails, and ones broken in each way argo's parser and `PlayerStats.parse` can fail), and the
//! real `PlayerStats` and `StatsSyncher` writing, moving and reading files in a folder.
//!
//! Regenerate the data with (see tools/java-ref/StatsRef.java):
//!
//! ```sh
//! JAVA="C:/Program Files/Java/jdk-25/bin/java.exe"
//! CP="D:/Downoloads/MinecraftMod/minecraft/bin;D:/Downoloads/MinecraftMod/jars/minecraft.jar"
//! "$JAVA" -Duser.language=en -Duser.country=US -cp "$CP" tools/java-ref/StatsRef.java files target/statsref \
//!     | gzip -9n > crates/client/tests/data/stats_files.txt.gz.new
//! ```
//!
//! then rename the `.new` file over the old one.

use pc_client::stats::{PlayerStats, SaltedMd5, StatMap};
use pc_world::stats::{PlayerStat, Stat, stats};
use std::io::Read;
use std::path::{Path, PathBuf};
use std::time::{Duration, Instant};

fn read_gz(name: &str) -> String {
    let path = Path::new(env!("CARGO_MANIFEST_DIR")).join("tests/data").join(name);
    let file = std::fs::File::open(&path).unwrap_or_else(|e| panic!("{}: {e}", path.display()));
    let mut text = String::new();
    flate2::read::GzDecoder::new(file).read_to_string(&mut text).expect("gzip");
    text
}

fn unhex(text: &str) -> Vec<u8> {
    (0..text.len() / 2).map(|i| u8::from_str_radix(&text[i * 2..i * 2 + 2], 16).unwrap()).collect()
}

fn unhex_text(text: &str) -> String {
    String::from_utf8(unhex(text)).unwrap()
}

fn stat(id: i32) -> &'static Stat {
    stats().get_stat(id).unwrap_or_else(|| panic!("no stat {id}"))
}

/// The lines of the data file with this key, each without it.
fn lines<'a>(data: &'a str, key: &str) -> Vec<&'a str> {
    data.lines().filter_map(|l| l.strip_prefix(key)?.strip_prefix(' ')).collect()
}

fn line<'a>(data: &'a str, key: &str) -> &'a str {
    lines(data, key).first().copied().unwrap_or_else(|| panic!("no {key} line"))
}

/// A map as StatsRef prints a parse's result: "map id=count ..." by id.
fn by_id(map: &StatMap) -> String {
    let mut entries: Vec<(i32, i32)> = map.iter().map(|(s, v)| (s.id, v)).collect();
    entries.sort();
    let mut out = String::from("map");
    for (id, v) in entries {
        out.push_str(&format!(" {id}={v}"));
    }
    out
}

/// A fresh folder for one test.
fn folder(name: &str) -> PathBuf {
    let dir = Path::new(env!("CARGO_TARGET_TMPDIR")).join("stats_files").join(name);
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(&dir).unwrap();
    dir
}

/// Waits for the stats thread to finish what it is doing.
fn settle(stats: &PlayerStats) {
    let start = Instant::now();
    while stats.is_busy() && start.elapsed() < Duration::from_secs(5) {
        std::thread::sleep(Duration::from_millis(10));
    }
}

#[test]
fn checksums_match_java() {
    let data = read_gz("stats_files.txt.gz");
    let mut n = 0;
    for l in lines(&data, "md5") {
        let t: Vec<&str> = l.split(' ').collect();
        let (salt, text) = (unhex_text(t[0]), unhex_text(t[1]));
        assert_eq!(SaltedMd5::new(Some(&salt)).hash(&text), t[2], "salt {salt:?}, text {text:?}");
        n += 1;
    }
    assert!(n > 400);
}

#[test]
fn files_written_match_java() {
    let data = read_gz("stats_files.txt.gz");
    let mut n = 0;
    for l in lines(&data, "json") {
        let t: Vec<&str> = l.split(' ').collect();
        let name = (t[0] != "-").then(|| unhex_text(t[0]));
        let session = (t[1] != "-").then(|| unhex_text(t[1]));
        let mut map = StatMap::new();
        if t[2] != "-" {
            for entry in t[2].split(',') {
                let (id, v) = entry.split_once(':').unwrap();
                map.put(stat(id.parse().unwrap()), v.parse().unwrap());
            }
        }
        let java = unhex_text(t[3]);
        assert_eq!(PlayerStats::to_json(name.as_deref(), session.as_deref(), &map), java, "{name:?} {session:?}");
        // Java's own reader takes what Java wrote, and so this one. b1.7.3 wrote the name without escaping it: a
        // quote in it made a file that reads as a syntax error, so as no stats.
        if session.as_deref() == Some("local") {
            let quoted = name.as_deref().is_some_and(|n| n.contains('"'));
            let expected = if quoted { StatMap::new() } else { map };
            assert_eq!(PlayerStats::parse(&java).unwrap(), Some(expected), "{name:?}");
        }
        n += 1;
    }
    assert_eq!(n, 8);
}

#[test]
fn files_read_match_java() {
    let data = read_gz("stats_files.txt.gz");
    let mut wrong = Vec::new();
    let mut n = 0;
    for l in lines(&data, "parse") {
        let (input, java) = l.split_once(' ').unwrap();
        let input = unhex_text(input);
        let rust = match PlayerStats::parse(&input) {
            Ok(None) => "null".to_owned(),
            Ok(Some(map)) => by_id(&map),
            Err(e) => format!("throws {e}"),
        };
        let same = if java.starts_with("throws") { rust.starts_with("throws") } else { rust == java };
        if !same {
            wrong.push(format!("{input:?}\n    java: {java}\n    rust: {rust}"));
        }
        n += 1;
    }
    assert!(wrong.is_empty(), "{} of {n} files read differently:\n{}", wrong.len(), wrong.join("\n"));
    assert!(n > 90, "{n} files");
}

/// Java's totals line: "id=count ..." by id, for the stats it has.
fn totals(stats: &PlayerStats) -> String {
    let mut entries: Vec<(i32, i32)> = stats.totals().iter().map(|(s, _)| (s.id, stats.get_value(s))).collect();
    entries.sort();
    entries.iter().map(|(id, v)| format!("{id}={v}")).collect::<Vec<_>>().join(" ")
}

/// Java's achievements line: has-achievement and has-parent for each, in the map's order.
fn achievements(stats_: &PlayerStats) -> String {
    stats()
        .achievements()
        .map(|a| format!("{}{}", stats_.has_achievement(a) as u8, stats_.has_parent(a) as u8))
        .collect::<Vec<_>>()
        .join(" ")
}

fn listing(dir: &Path) -> String {
    let mut names: Vec<String> =
        std::fs::read_dir(dir).unwrap().map(|e| e.unwrap().file_name().to_string_lossy().to_lowercase()).collect();
    names.sort();
    names.join(" ")
}

#[test]
fn the_files_round_trip_with_java() {
    let data = read_gz("stats_files.txt.gz");

    // Java's first start awarded and saved. Its file reads here and writes back byte for byte.
    let first = unhex(line(&data, "first-unsent"));
    let text: String = String::from_utf8(first.clone()).unwrap().replace(['\r', '\n'], "");
    let map = PlayerStats::parse(&text).unwrap().expect("the checksum holds");
    assert_eq!(PlayerStats::to_json(Some("Steve"), Some("local"), &map).into_bytes(), first);

    // The second start, from the same files where Java found them: the unsent file and a stats file in the working
    // folder, under their capitalised names.
    let work = folder("second");
    std::fs::write(work.join("stats_Steve_unsent.dat"), &first).unwrap();
    std::fs::write(work.join("stats_Steve.dat"), unhex(line(&data, "second-received"))).unwrap();
    let mut player = PlayerStats::new("Steve", &work);
    settle(&player);
    player.tick();
    // Java's listing is from Windows, which keeps the old names: the lower-case names find the same files. Elsewhere
    // they were renamed.
    assert_eq!(listing(&work.join("stats")), line(&data, "second-listing").to_lowercase());
    assert_eq!(listing(&work), line(&data, "second-work"));
    assert_eq!(totals(&player), line(&data, "second-totals"));
    assert_eq!(achievements(&player), line(&data, "second-totals-achievements"));

    // It awards more and saves: the same counts as Java's file (whose order was Java's hash order), the file before
    // kept as the old one.
    player.award(stat(2010), 5);
    player.award(stat(2000), 100);
    player.save_now();
    let dir = work.join("stats");
    let saved = std::fs::read(dir.join("stats_steve_unsent.dat")).unwrap();
    let java_saved = unhex(line(&data, "second-unsent"));
    let parse = |bytes: &[u8]| {
        let text = String::from_utf8(bytes.to_vec()).unwrap().replace(['\r', '\n'], "");
        PlayerStats::parse(&text).unwrap().expect("the checksum holds")
    };
    assert_eq!(parse(&saved), parse(&java_saved));
    assert_eq!(saved.len(), java_saved.len());
    assert_eq!(std::fs::read(dir.join("stats_steve_unsent.old")).unwrap(), unhex(line(&data, "second-old")));
    assert_eq!(totals(&player), line(&data, "second-after"));
    assert_eq!(achievements(&player), line(&data, "second-after-achievements"));
}

#[test]
fn a_first_start_saves_what_java_saved() {
    let data = read_gz("stats_files.txt.gz");
    let work = folder("first");
    let mut player = PlayerStats::new("Steve", &work);
    settle(&player);
    let all = stats();
    for (stat, count) in [
        (stat(1000), 1),
        (stat(1001), 1),
        (stat(2000), 1234),
        (stat(2000), 66),
        (stat(5242880), 1),
        (stat(5242881), 1),
        (all.block_mined(17).unwrap(), 3),
        (all.item_crafted(5).unwrap(), 4),
        (all.item_used(270).unwrap(), 9),
        (all.item_broken(270).unwrap(), 1),
        (stat(2021), 7),
    ] {
        player.award(stat, count);
    }
    player.save_now();
    assert_eq!(listing(&work.join("stats")), line(&data, "first-listing"));
    let saved = std::fs::read(work.join("stats").join("stats_steve_unsent.dat")).unwrap();
    let java = unhex(line(&data, "first-unsent"));
    let parse = |bytes: &[u8]| {
        let text = String::from_utf8(bytes.to_vec()).unwrap().replace(['\r', '\n'], "");
        PlayerStats::parse(&text).unwrap().expect("the checksum holds")
    };
    assert_eq!(parse(&saved), parse(&java));
    assert_eq!(saved.len(), java.len());
    assert_eq!(totals(&player), line(&data, "first-totals"));
    assert_eq!(achievements(&player), line(&data, "first-totals-achievements"));
}

#[test]
fn the_background_saves_every_100_ticks_once_something_counts() {
    let work = folder("ticks");
    let mut player = PlayerStats::new("Alex", &work);
    settle(&player);
    let file = work.join("stats").join("stats_alex_unsent.dat");
    for _ in 0..200 {
        player.tick();
    }
    assert!(!file.exists(), "nothing was counted, so nothing is saved");
    player.award(stat(2010), 1);
    // The delay from the start's read has run out: the next tick saves.
    player.tick();
    settle(&player);
    assert!(file.exists());
    player.award(stat(2010), 1);
    for _ in 0..99 {
        player.tick();
    }
    settle(&player);
    let read = |_: &PlayerStats| {
        let text = std::fs::read_to_string(&file).unwrap().replace(['\r', '\n'], "");
        PlayerStats::parse(&text).unwrap().unwrap()
    };
    assert_eq!(read(&player).get(stat(2010)), Some(1), "not yet: 100 ticks between saves");
    player.tick();
    settle(&player);
    assert_eq!(read(&player).get(stat(2010)), Some(2));
}

#[test]
fn files_in_the_working_folder_move_into_stats() {
    let work = folder("relocate");
    std::fs::write(work.join("stats_someone.dat"), "x").unwrap();
    std::fs::write(work.join("stats_other.txt"), "x").unwrap();
    let _player = PlayerStats::new("Nobody", &work);
    assert_eq!(listing(&work), "stats stats_other.txt");
    assert_eq!(listing(&work.join("stats")), "stats_someone.dat");
}

#[test]
fn achievements_need_their_parent_and_pop_up_once() {
    let work = folder("achievements");
    let mut player = PlayerStats::new("Steve", &work);
    settle(&player);
    let mine_wood = PlayerStat::MineWood.stat().unwrap();
    // Taking Inventory first.
    assert_eq!(player.award_from_server(mine_wood.id, 1), None);
    assert!(!player.has_achievement(mine_wood));
    // The client counts Taking Inventory itself, and it pops up once.
    let open = PlayerStat::OpenInventory;
    assert_eq!(player.award_from_player(open, 1).map(|s| s.id), Some(5242880));
    assert_eq!(player.award_from_player(open, 1), None);
    assert_eq!(player.get_value(open.stat().unwrap()), 2);
    // Now Getting Wood, from the server.
    assert_eq!(player.award_from_server(mine_wood.id, 1).map(|s| s.id), Some(mine_wood.id));
    assert!(player.has_achievement(mine_wood));
    // Each stat is counted by one side only.
    assert_eq!(player.award_from_player(PlayerStat::MineWood, 1), None);
    assert_eq!(player.award_from_server(PlayerStat::Jump.stat().unwrap().id, 1), None);
    player.award_from_player(PlayerStat::Jump, 3);
    player.award_from_player(PlayerStat::Drop, 3);
    player.award_from_server(PlayerStat::Drop.stat().unwrap().id, 2);
    player.award_from_server(999, 2);
    assert_eq!(player.get_value(PlayerStat::Jump.stat().unwrap()), 3);
    assert_eq!(player.get_value(PlayerStat::Drop.stat().unwrap()), 2);
    assert_eq!(player.get_value(mine_wood), 1);
}
