# WP11b report: explosions, natural spawning and nether portals

Branch `t3/wp11b-explosion-spawn-portal`, based on main at `b27733e` (WP18 merged). Every commit builds and passes
the tests.

Three b1.7.3 classes are ported statement by statement into pc-world, with parity tests against the JVM:

- **Explosions** are real. `Level::explode` casts the rays, hurts and pushes the entities, sets the fire, plays the
  bang, makes the smoke and drops and removes the blocks, in Java's order and with Java's draws. The client's
  `Explode` packet now runs the same code.
- **Natural spawning** (`MobSpawner`): the packs that appear round the players each tick, spider jockeys, sheep
  colours, and the monster that wakes a sleeping player.
- **Nether portals** (`PortalForcer`): finding the nearest portal within 128 blocks, or building one.

All three walk Java's `HashSet`s, so the order of a JDK `HashSet`/`HashMap` is ported too (`JavaHashSet`), trees and
removal included, and tested against `java.util.HashSet` directly.

## What was ported

**`pc_world::level::explosion`** (`Explosion.java`, with `Level.explode` and `Level.getSeenPercent`):
- `Explosion::new(source, x, y, z, r)`: its random is `randoms::next(0x45)`, as src's `util.Randoms.next(0x45L)`.
- `Explosion::explode(level, source)`: the 1,352 rays with float steps, the resistance of each block to the source,
  `toBlow` as a `JavaHashSet<BlockPos>`, the entities within `2r` (hurt by `((p² + p) / 2 × 8 × 2r + 1)`, pushed by
  the seen share), then the fire: every third empty blown place over a solid block, walked last to first.
- `Explosion::add_particles(level, particles)`: the pitch, the sound, and for each blown block, last to first, the
  smoke (float `xt + nextFloat()`, as Java's int-plus-float), the drops at odds 0.3, the block removed and
  `was_exploded`.
- `Level::explode(source, x, y, z, r, fire) -> Explosion` runs both halves, then tells the listeners.
- `Level::get_seen_percent(center, bb)`.
- `explosion::handle_explosion(level, x, y, z, r, to_blow)`: the client's half (`ClientConnection.handleExplosion`).
  The packet's blocks go through a new `HashSet` first, as b1.7.3's `ExplodePacket.read` put them, so they are
  walked in that set's order.

**`pc_world::level::java_hash_set`** (`java.util.HashSet` over JDK 25's `HashMap`):
- `JavaHashSet<K: JavaHash>` with `new`, `len`, `is_empty`, `capacity`, `clear` (keeps the table), `contains`,
  `insert`, `remove` and `iter`.
- It ports the spread hash, resizing with split buckets, treeifying at nine in a table of 64 or more, red-black
  insertion with the root moved to the front, `split` and `untreeify`, and removal: `removeNode`, `removeTreeNode`
  and `balanceDeletion`.
- `JavaHash::java_hash_code()` is implemented for `BlockPos` (as `TilePos`), `ChunkPos` and `i32`. It is public and
  general, so the server can use it too (see "Open questions").

**`pc_world::level::mob_spawner`** (`MobSpawner.java`):
- `MobSpawner::tick(level, spawn_enemies, spawn_friendlies) -> i32`: the 17 × 17 chunks round each player in a
  `JavaHashSet<ChunkPos>`, the caps, the weighted pick from the chunk's biome, the three packs of four tries, the
  world-spawn and nearest-player checks, `can_spawn`, the jockey and the sheep colour.
- `spawn_near_sleepers(level) -> bool`: twenty tries per player, the path check, the stand-up place by the bed, and
  waking the player.
- `is_spawn_position_ok(category, level, x, y, z)`.
- b1.7.3 has no `postProcessSpawnMobs`: population spawns nothing, and nothing was ported for it.
- Java's `chunksToPoll` was a static field that every level shared, and `clear()` keeps a `HashSet`'s table. Here it
  belongs to the `MobSpawner` struct, so the server keeps one spawner for all its levels.

**`pc_world::level::portal_forcer`** (`PortalForcer.java`):
- `PortalForcer::new()`: its random is `randoms::next(0x50)`.
- `force(level, e)`, `find_portal`, `create_portal`.
- `PortalForcer::chunks_read(x, z)`: the chunks the search reads.
- Kept as in Java: the 257 × 257 search for the lowest portal block, the first build search with ground in front,
  the second search for the plane alone, the platform when there is no room, and the frame built four times without
  and then with neighbour updates.

### Left for WP11

- **The server's half of an explosion.**
  - Send `Explode` to the players within 64 blocks.
  - On a dedicated server, set `explosion_particles` to false.
- **Calling the spawner and the forcer** from the server's level and players. The calls are listed below.
- **`ServerPlayer`'s `stopSleepInBed` override**, which the sleeping spawn should reach.

## Interfaces WP11 calls

| Call | When |
|---|---|
| `level.explode(source, x, y, z, r, fire) -> Explosion` | Already called by TNT, creepers, fireballs and beds. |
| `level.explosion_particles = false` | On a dedicated server's levels (`ServerLevel.explode` passed `addParticles(false)`). Leave it true for the integrated server, so its level random draws what singleplayer drew. |
| `LevelListener::explode(x, y, z, r, to_blow)` | The server's listener sends `ClientboundPacket::Explode { x, y, z, radius, to_blow }` to the players within 64 blocks in the dimension. `to_blow` is already in Java's order. |
| `MobSpawner::new()` then `spawner.tick(level, spawn_enemies, spawn_friendlies)` | Each level tick, in `Level.tick`'s place: after the sleeping check, before the chunk source's tick. Make one `MobSpawner` for the whole server and share it between levels, as Java's static set was shared. |
| `mob_spawner::spawn_near_sleepers(level) -> bool` | When every player has slept long enough, if `spawnEnemies` and the difficulty is 1 or more. If it gives false, the level makes the morning. |
| `PortalForcer::new().force(level, entity_base)` | In `toggleDimension`, once the player stands at the scaled place in the new level. Use a new forcer each time, as Java did. |
| `PortalForcer::chunks_read(x, z)` | The chunks to have loaded before `force`. |
| `JavaHashSet<K>` with `JavaHash::java_hash_code` | For the server's own Java-ordered sets (chunks to unload, the tracker's ids). |

## Seams and their marks

- `crates/world/src/level/explosion.rs`, in `Level::explode`, is marked `// WP11:`. The server's listener sends the
  `Explode` packet there, and a dedicated server sets `explosion_particles` to false.
- `crates/world/src/level/mob_spawner.rs`, in `spawn_near_sleepers`, is marked `// WP11:`. `ServerPlayer` overrides
  `stopSleepInBed` to tell the players round it and move its client.
- Two notes in module docs, not marks:
  - The spawner's module doc says the server keeps the chunks round its players loaded.
  - The portal forcer's module doc says the chunks in `chunks_read` must be loaded.

## Changes outside the package

All of them are small and additive, except the `Level::explode` signature.

- **`crates/world/src/level/level.rs`**: new field `pub explosion_particles: bool`, true by default.
- **`crates/world/src/level/level_listener.rs`**: new default no-op hook
  `fn explode(&mut self, x, y, z, r, to_blow: &[BlockPos])`.
- **`crates/world/src/level/mod.rs`**: the four new modules and their re-exports (`Explosion`, `JavaHashSet`,
  `MobSpawner`, `PortalForcer`).
- **`crates/world/src/level/entities.rs`**: WP07's no-op `Level::explode(Option<EntityId>, ..)` stub is gone. The new
  `Level::explode` takes `Option<&mut dyn Entity>`: the source acts while out of the arena and is not hurt.
- **`crates/world/src/entity/monster/creeper.rs`**: the creeper passes itself as the source.
- **`crates/client/src/connection/mod.rs`** (pc-client, WP13's): WP13's own `fn explode` copy is gone. `P::Explode`
  calls `explosion::handle_explosion`. What the client does is unchanged, except that the blocks are now walked in a
  `HashSet`'s order, as b1.7.3's client walked them.
- **`crates/world/Cargo.toml`**: the `explode_spawn` bench entry.
- **Test infrastructure:**
  - `crates/world/tests/common/block_scene.rs`: the commands `explode`, `explodeby`, `mob`, `player`, `fireball`,
    `difficulty`, `particles`, `changes`, `entities`, `rand` and `portal`.
  - `tools/java-ref/BlockRef.java`:
    - The same commands.
    - `RefLevel.explode` is now real; the counter for `util.Randoms` is renamed `randomsCounter`.
    - Each missing chunk is made once, which the portal search needs: it reads millions of them.
  - `tools/java-ref/EntityRef.java`:
    - `RefLevel.explode` is now real.
    - New modes `spawner` and `benchexplode`.
    - The same missing-chunk cache. The `scene`, `fight` and `spawner` data come out byte for byte the same with it.
  - `tools/java-ref/blockscenes/tnt.txt`: a comment updated.
  - New: `tools/java-ref/blockscenes/explosions.txt`, `tools/java-ref/blockscenes/portals.txt` and
    `tools/java-ref/HashSetRef.java`.
- **Regenerated data:**
  - `block_scenes.txt.gz`: the TNT scene now explodes. Every older scene is byte-identical.
  - `entity_fight.txt.gz`: the creepers now go off.
  - `entity_scene.txt.gz` is unchanged.

## Deviations, and why

1. **The client's explosion makes no random.**
   - b1.7.3's client made an `Explosion`, whose field initializer took `Randoms.next(0x45)` in exact runs, and never
     drew from it.
   - Here the client and the integrated server share one process and one `randoms` counter. Taking that number would
     shift the seeds of the server's later explosions, which singleplayer b1.7.3 never did.
   - Outside exact runs nothing differs.
2. **`PortalForcer`'s second search stops its drop at y 0.**
   - Java's `while (isEmptyTile(x, y - 1, z)) y--` has no guard. On a column empty to the bottom it loops for ever,
     since every block below 0 reads as air.
   - With the guard, the place fails the ground test there, as in the first search.
   - Nothing else changes.
3. **Unloaded chunks read as air.**
   - b1.7.3's singleplayer `ChunkCache` loaded or generated a chunk the first time the spawner or the portal search
     read it.
   - This level reads a missing chunk as air: no mob spawns there, and no portal is found or built there.
   - The server must keep the reach loaded: the spawner's 8 chunks round each player plus about 20 blocks, and
     `chunks_read` for a portal.
4. **`JavaHashSet` tie-break.**
   - Two different keys with the same hash code in one tree bucket fall back on `System.identityHashCode` in Java,
     which changes from run to run.
   - Here the newer key goes left.
   - No set the game keeps meets this: block positions in an explosion's reach and chunk positions under 32,768 never
     share a hash code.
5. **The spawner's set is the struct's own, not a static.** Rust has no mutable statics here. The server shares one
   `MobSpawner` between its levels to keep Java's behaviour.

Kept on purpose (b1.7.3 quirks, documented in the modules):
- **Explosions leave no fire.** A blast with fire sets it and then clears it at once, because the fire goes only into
  blown places and the second half clears them all. `explode_fire` shows the fire set and cleared in its block
  changes.
- **The spawner's count is not a count of mobs.** It adds the pack size after every try.
- **A full pack ends the chunk** (`continue label130`).
- **`nextInt(1) - nextInt(1)` still draws.**
- **The first portal search stops at a direction that does not fit** (`continue label296`).
- **The frame is built four times.**

## Parity evidence

All the data comes from the JVM running `minecraft/bin` (JDK 25), and the tests never run Java. Each data file says
how to regenerate it.

- **`block_parity`**: 29 scenes, 20,745 results match. The new scenes are:
  - Explosions: TNT in stone (with every particle printed), in dirt under sand, by water, in a chain of TNT, with
    mobs, a player, items and a cart in reach, a creeper by a player, a wolf and a chicken, blasts with fire (every
    block change printed), and a fireball falling into the grass.
  - Each explosion scene compares the blocks, the drops, the entities' damage, motion and deaths, the sounds, and the
    level random after.
  - Portals: two portals, building on grass, building from the air, strips both ways (one takes the second search,
    one ends on the platform), and no room at all. Each compares every block built and the entity's final place,
    turn and motion.
- **`entity_parity`**: the 600-tick fight now has real creeper explosions, and matches.
- **`spawner_parity`**: 1,353 values match, over 381 mobs in six scenes:
  - four overworld seeds, by day and by night;
  - the nether (ghasts, pig zombies);
  - one and two players;
  - a spider jockey.
  - In three scenes a player is in bed and `spawnNearSleepers` runs four times: the results, the mob that wakes the
    player, and where the player stands up.
  - Each tick's count and the level random after each step are compared too.
- **`java_hash_set_parity`**: 48 iteration orders match `java.util.HashSet`, through 10,204 adds and removes:
  - `ChunkPos` squares round players, as the spawner fills them;
  - random `ChunkPos` sets with removals;
  - `Integer` keys crowded into four buckets, so trees are made, split, rebalanced on removal and untreeified;
  - balls of `TilePos`, as explosions blow them.

## Measurements

`cargo bench -p pc-world --bench explode_spawn -- 20` against `EntityRef.java benchexplode 20`, run in turn three
times each.
- The work: TNT's blast (r 4) at 81 places on the entity terrain's floor, and 100 night spawning ticks from no mobs.
- Rust is the release profile (fat LTO); Java is JDK 25, warmed up by as many rounds as are timed.
- Both games end with the same block sum (21,347,417) and the same sum of the mobs' places (9628.620000004768), so
  they did the same work.

| | Rust (3 runs) | Java (3 runs) | Medians |
|---|---|---|---|
| One explosion | 344, 471, 586 µs | 2,831, 1,996, 2,201 µs | 471 vs 2,201 µs: about 4.7× faster |
| One spawning tick | 340, 322, 511 µs | 1,140, 1,533, 1,339 µs | 340 vs 1,339 µs: about 3.9× faster |

The CPU was shared with other programs, so single runs vary by about a third. The ratios held in every pair of runs.

## Open questions

1. **Two `JavaHashSet`s.**
   - WP11 wrote its own `JavaHashSet` in `crates/server/src/java_hash_set.rs`.
   - This one keeps WP11's trait name (`JavaHash::java_hash_code`) and needs only `Copy + Eq`, so WP11's
     `UnloadKey` impl should compile against it unchanged.
   - Its `remove` ports `removeTreeNode` exactly. WP11's rebuilds the tree from the list instead, which can reorder a
     tree bucket.
   - WP11's panics on equal hashes; this one breaks the tie.
   - I suggest one set, this one, at the merge.
2. **`pc_world::chunk::tile_pos_map`** (WP05's) still has no tree buckets. It says so itself. If a chunk ever crowds
   a bucket, `JavaHashSet` has the tree code to reuse.
3. **Exact-run counters across processes** (deviation 1).
   - Whether the client should take an explosion number is a project-wide question about the shared `randoms`
     counter, not only this one.
4. **The dispenser's number.** `BlockRef` does not count the dispenser's `Randoms.next(0x44)`, so no scene mixes a
   dispenser with an explosion or a portal.

Branch `t3/wp11b-explosion-spawn-portal`, head `d008b37` (this report is committed on top of it).
