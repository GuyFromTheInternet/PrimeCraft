//! Block behaviour against the Java game, command by command and tick by tick: water and lava, redstone, pistons,
//! fire, plants, rails, TNT, the dispenser, doors and switches, the furnace, and every block entity saved, loaded and
//! saved again.
//!
//! The scenes are the scripts in `tools/java-ref/blockscenes/`, run by `tools/java-ref/BlockRef.java` on the Java
//! game's classes (its header says how to regenerate `tests/data/block_scenes.txt.gz`, and what each line holds). This
//! replays each command on pc-world ([`block_scene::Scene`]) and compares what it did: the blocks in the scene's box
//! that changed, the entities after each tick, the sounds and level events, and the block entities' saved NBT.
//!
//! Once a scene differs, the rest of it is not compared: one cause, one report.

#[path = "common/block_scene.rs"]
mod block_scene;
mod common;

use block_scene::{Scene, Tok};
use common::read_gz;

#[test]
fn blocks_match_java() {
    let text = read_gz("block_scenes.txt.gz");
    let lines: Vec<&str> = text.lines().collect();
    let mut scene: Option<Scene> = None;
    let mut name = String::new();
    let mut tick = 0;
    let mut diverged = false;
    let mut checked = 0usize;
    let mut scenes = Vec::new();
    let mut failures = Vec::new();
    let mut i = 0;
    while i < lines.len() {
        let command = lines[i];
        assert!(!command.starts_with('='), "line {}: a result with no command", i + 1);
        let mut j = i + 1;
        while j < lines.len() && lines[j].starts_with('=') {
            j += 1;
        }
        let java = &lines[i + 1..j];
        let w: Vec<&str> = command.split(' ').collect();
        if w[0] == "scene" {
            name = w[1].to_owned();
            scenes.push(name.clone());
            tick = 0;
            diverged = false;
        }
        if w[0] == "tick" {
            tick += 1;
        }
        let s = scene.get_or_insert_with(Scene::new);
        let rust = s.exec(&w, java);
        if !diverged {
            checked += java.len().max(1);
            if let Some(diff) = compare(java, &rust) {
                failures.push(format!("scene {name}, line {} `{command}` (tick {tick}):\n{diff}", i + 1));
                diverged = true;
            }
        }
        i = j;
    }
    assert!(scenes.len() >= 10, "the scenes: {scenes:?}");
    // The blocks the players broke, as the stats they were awarded (from tools/java-ref/AwardsRef.java).
    let (java, rust) = (common::java_awards("BlockRef scenes tools/java-ref/blockscenes"), block_scene::take_awards());
    if java != rust {
        failures.push(format!("the stats awarded in the scenes:\n    java: {java}\n    rust: {rust}"));
    }
    if !failures.is_empty() {
        panic!("{} of {} scenes differ from Java:\n{}", failures.len(), scenes.len(), failures.join("\n"));
    }
    eprintln!("blocks: {} scenes, {checked} results match Java", scenes.len());
}

/// Where Rust's results differ from Java's lines, if they do.
fn compare(java: &[&str], rust: &[Vec<Tok>]) -> Option<String> {
    let same = java.len() == rust.len()
        && java.iter().zip(rust).all(|(j, r)| {
            let t: Vec<&str> = j.split(' ').collect();
            t.len() == r.len() && t.iter().zip(r).all(|(a, b)| b.matches(a))
        });
    if same {
        return None;
    }
    let show = |line: &str| {
        if line.chars().count() > 160 {
            format!("{}...", line.chars().take(160).collect::<String>())
        } else {
            line.to_owned()
        }
    };
    let rust: Vec<String> =
        rust.iter().map(|r| r.iter().map(|t| t.to_string()).collect::<Vec<_>>().join(" ")).collect();
    let mut text = String::new();
    let first = java.iter().zip(&rust).position(|(j, r)| j != r).unwrap_or(java.len().min(rust.len()));
    for k in first.saturating_sub(2)..(first + 6).min(java.len().max(rust.len())) {
        text += &format!(
            "    [{k}] java: {}\n         rust: {}\n",
            java.get(k).map_or("-".to_owned(), |l| show(l)),
            rust.get(k).map_or("-".to_owned(), |l| show(l))
        );
    }
    Some(format!("  {} java lines, {} rust lines\n{text}", java.len(), rust.len()))
}
