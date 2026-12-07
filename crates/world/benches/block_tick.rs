//! Benchmark of block ticks: water spreading from sixteen sources over a wide floor, and sixteen long redstone lines
//! with repeaters and torches switched on and off, timed per game tick.
//!
//! ```sh
//! cargo bench -p pc-world --bench block_tick [-- <script> [runs]]
//! ```
//!
//! The scripts are `tools/java-ref/blockscenes/bench_water.txt` and `bench_redstone.txt` (both, without an argument).
//! The Java game's numbers come from `tools/java-ref/BlockRef.java bench <script> [runs]`, which runs the same script
//! the same way: one warm-up run (the JIT compiles the tick), then `runs` timed runs. A tick is the clock, the due
//! scheduled ticks, the entities and block entities, and the light settled, as in the parity test; only ticks are
//! timed, not building the scene. Both are exact runs, so both do the same work: each run ends with a hash of the
//! blocks, which must be Java's.

#[path = "../tests/common/block_scene.rs"]
mod block_scene;

use block_scene::{Scene, expand};
use std::time::Instant;

fn main() {
    let args: Vec<String> = std::env::args().skip(1).filter(|a| !a.starts_with("--")).collect();
    let dir = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../../tools/java-ref/blockscenes");
    let scripts: Vec<std::path::PathBuf> = match args.first() {
        Some(path) => vec![path.into()],
        None => vec![dir.join("bench_water.txt"), dir.join("bench_redstone.txt")],
    };
    let runs: usize = args.get(1).map_or(5, |r| r.parse().unwrap());
    for script in scripts {
        let text = std::fs::read_to_string(&script).unwrap_or_else(|e| panic!("{}: {e}", script.display()));
        let lines: Vec<&str> = text.lines().collect();
        let commands = expand(&lines);
        println!("{}", script.file_name().unwrap().to_string_lossy());
        for run in 0..=runs {
            let mut scene: Option<Scene> = None;
            let (mut ticks, mut nanos) = (0u64, 0u128);
            for command in &commands {
                let w: Vec<&str> = command.split(' ').collect();
                let s = scene.get_or_insert_with(|| {
                    let mut s = Scene::new();
                    s.print = false;
                    s
                });
                let t0 = Instant::now();
                s.exec(&w, &[]);
                if w[0] == "tick" {
                    nanos += t0.elapsed().as_nanos();
                    ticks += 1;
                }
            }
            println!(
                "{} run {run}: {ticks} ticks, {:.3} ms, {:.2} us/tick, blocks {:08x}",
                if run == 0 { "warm-up" } else { "timed" },
                nanos as f64 / 1e6,
                nanos as f64 / 1e3 / ticks as f64,
                scene.as_ref().map_or(0, |s| s.block_hash())
            );
        }
    }
}
