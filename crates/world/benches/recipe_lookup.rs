//! Benchmark of `Recipes.getItemFor` on a full 3 × 3 grid: nine cobblestone, which no recipe takes, so every recipe
//! is tried; and nine diamonds, which make a diamond block.
//!
//! ```sh
//! cargo bench -p pc-world --bench recipe_lookup
//! ```
//!
//! The Java game's numbers come from `tools/java-ref/ItemRef.java bench`, which times the same grids the same way:
//! 200 000 lookups a round, 5 rounds to warm up (the JIT compiles the lookup), then the best of 20 rounds.

use pc_world::inventory::CraftingContainer;
use pc_world::item::ItemStack;
use pc_world::item::crafting::recipes::Recipes;
use std::hint::black_box;
use std::time::Instant;

fn main() {
    let recipes = Recipes::get_instance();
    for (name, id) in [("no match", 4), ("nine diamonds", 264)] {
        let grid = CraftingContainer::of(3, 3, (0..9).map(|_| Some(ItemStack::new(id, 1, 0))));
        let n = 200_000;
        let mut sink = 0i64;
        let mut best = f64::MAX;
        for round in 0..25 {
            let t0 = Instant::now();
            for _ in 0..n {
                let r = recipes.get_item_for(black_box(&grid));
                sink += r.map_or(1, |r| r.id as i64);
            }
            let ns = t0.elapsed().as_nanos() as f64 / n as f64;
            if round >= 5 {
                best = best.min(ns);
            }
        }
        println!("{name}: {best:.1} ns per lookup (best of 20 rounds of {n}, sink {sink})");
    }
}
