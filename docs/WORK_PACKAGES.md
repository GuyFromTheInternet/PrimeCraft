# Work packages

The port is split into work packages (WP). Each one is a unit an agent can take, finish and merge on its own.
`docs/port-map.tsv` assigns every Java file to one (the `wp` column). This file says what each package delivers, what
it may touch, what it needs first, and how to tell it is done.

## Rules for every package

- **Read the reports first.** `docs/reports/WPnn.md` exists for every merged package. It lists the interfaces, the
  callers still to be wired up, and the caveats. Read the reports of the packages you build on before starting.
- **Owned modules.** Touch only the modules your package owns. Where you need something from a package that is not
  merged yet, ask for it in your final report rather than building it in its place.
- **Changes outside your modules.** If you must change shared code (a trait in pc-world, a `Cargo.toml`), keep the
  change small and additive, and list it in your report.
- **Done** means all of these:
  - every row of the package in the port map is ported and marked;
  - the parity tests named below pass;
  - `cargo test --workspace` passes;
  - `cargo clippy --workspace --all-targets -- -D warnings` is clean;
  - `cargo fmt --check` is clean;
  - the game still starts (`cargo run -- --offscreen <png> --seconds 1` draws a frame);
  - if the package draws anything, its frames have been compared with the Java game's frames of the same scene
    (CLAUDE.md, "Comparing with the Java game"), with the reference textures on, and the differences explained.
- **Report** when finished:
  - what was ported and what was left;
  - every deviation from b1.7.3, and why;
  - interfaces other packages will use;
  - changes made outside the package;
  - open questions.

## Order

```text
wave 1 (now):     WP01 nbt+files   WP02 world core   WP03 terrain gen   WP04 gpu   WP20 audio
wave 2 (after WP02):          WP07 entities   WP08 light   WP10 storage (+WP01)   WP14 terrain render (+WP04)
                              WP15 sky (needs only WP04: started at WP04's merge)
                              WP23 Java's Math.sin and cos (needs nothing: started at WP15's merge)
                              WP24 b1.7.3's light for exact runs (needs WP08: started at its merge)
wave 3 (after WP07):          WP05 blocks   WP06 items   WP09 population (+WP03, WP05 for plants)
                              WP12 protocol   WP16 lights+shadows (+WP14)   WP17 entity render   WP18 weather+particles
wave 4:                       WP11 server   WP13 client play (needs WP07, WP12: started at WP12's merge)
                              WP19 screens+HUD   WP19b menus+settings (both at WP17's merge)   WP22 stats
wave 5:                       WP21 harness, then parity sweeps over the whole game
```

A package can start as soon as everything it depends on is merged.

**Joins at merge time.** Packages written in parallel leave marked seams (`// WP03:`, `// WP01:`). The parent closes
each one when the second package merges. Open now:
- **WP09 + WP11, WP11b + WP11, WP11 + WP13** (close at WP11's merge): population and the tree grower on the server's
  levels; `Level::explode`, the mob spawner and the portal forcer called where Java's server called them
  (docs/reports/WP11b.md, "Interfaces WP11 calls"), with one Java-ordered set, WP11b's `pc_world::level::JavaHashSet`,
  in place of the server's copy; what the client expects of the server (docs/reports/WP13.md, "WP11"). WP11's
  "singleplayer plays" commit is on main already (9d851b8): the integrated server sends the world.
- **WP19 + WP11** (close at WP11's merge): the effects screen's 18 world effects arrive as `ServerboundPacket::Effect`
  and its items as `GiveItem`, at the `// WP11:` mark in `player_packet_listener.rs` (docs/reports/WP19.md, "WP11").
  Java's `give` dropped what did not fit in the inventory; `GiveItem` only adds.
- **WP19b + WP11** (close at WP11's merge): when the integrated server's save meets another game's session lock
  (`LevelConflict`), the client leaves the level and opens LevelConflictScreen, as `Minecraft.run` did
  (`Minecraft.java` lines 511 and 591). The screen is ported (`gui::level_conflict_screen`); nothing carries the
  conflict to it yet.

Closed at WP19's and WP19b's merges:
- **WP19 + WP19b:** WP19b's menus sit on WP19's framework, and WP19's screens read WP19b's `I18n` and `Options`. The
  pause screen's Options button opens WP19b's options screen (`gui::OPTIONS_SCREEN`), and leaving a world, the
  disconnected screen and a failed connection open WP19b's title screen (`Play::open_title_screen`). At WP19's
  framework merge WP13's `PlayOptions` gave way to WP19b's `Options`, and WP19's sliders set them through
  `Play::slider_options()` (`OptionSliders`, with the game's language for their labels).
- **WP19b + WP22:** `I18n` and `Language` are WP22's `Translator`, so the statistics and achievements read in the
  game's language, with its decimal separator (a comma in Russian).

Closed at WP11b's merge:
- **WP11b + WP22:** WP22's award data (`stats_awards.txt.gz`) was made before WP11b's scenes, in which players are
  hurt and killed by explosions and the fight's creepers really explode. It is regenerated from the merged reference
  programs (`tools/java-ref/AwardsRef.java`); the JVM's new counts are exactly what the port already counted.

Closed at WP17's merge:
- **WP13 + WP17 + WP18:** the client draws its frame through `GameRenderer::render_level`, Java's `renderLevel`: the
  terrain, the entities, the particles, the water, the cracks and outline, the rain and snow, the clouds and the hand.
  WP13's interim `Drawing::draw` is gone. `Play::tick` takes a `TickFrame` (the client's `Drawing`; tests pass
  `NoFrame`), which ticks the hand, the snow, the rain, the atmosphere and the thunder where Java's
  `gameRenderer.tick` ran. The particles tick at WP13's `// WP18:` marks.
- **WP05 + WP17:** `block_entity::view_of` reads WP05's sign, spawner and piston piece. A section notes only the block
  entities that have a renderer, as Java's `hasRenderer` did.
- **WP06 + WP17:** the held map reads WP06's `MapSavedData` as `map_<aux>` through `MapItem::with_saved_data`, and files
  nothing for a map the client has not been sent.
- **WP16 + WP17:** `GameRenderer::begin_frame` updates WP16's world light and light volume, and draws the sun's shadow
  map before the sky, as Java's `renderLevel` did. Entities and block entities cast shadows, faded in. Falling blocks
  are lit by the light volume. Drawing the shadow map only when something changed was measured and not kept: in play
  the sun moves every frame (docs/reports/WP17.md).
- **WP16 + WP17 + WP18:** the frame runs in Java's order, with all three packages' parts in `game_renderer.rs` and
  `level_renderer.rs`.

Closed at WP13's follow-up round (WP13 merged first, so that the game reached main sooner):
- **WP05 + WP13:** the client's `SignUpdate` fills `SignBlockEntity::messages`; `BlockEntityData` makes the block entity
  if needed and loads the server's tag (a spawner's mob comes this way).
- **WP06 + WP13:** the client stands its own containers in for the server's (a `SimpleContainer` for a chest, its own
  furnace and dispenser block entities, a workbench's `CraftingMenu`); the slot, data and ack packets reach the open
  menu; clicks go through `MultiPlayerGameMode::handle_inventory_mouse_click`; a map's `ItemData` is filed under
  `map_<aux>`. `client_play` holds 5,179 values over 76 ticks to b1.7.3's own client handlers.

Closed at WP22's merge:
- **WP13 + WP22:** the client keeps `PlayerStats` (`Play::stats`), counts what b1.7.3's client counted, takes the
  server's `IncreaseStat`, and queues unlocked achievements for WP19's popup. The server's half (`IncreaseStat`, deaths)
  is WP11's, at its `// WP11:` mark in `session.rs`.

Closed at WP09's merge:
- **WP06 + WP09:** `item_parity`'s level grows saplings through WP09's hook (`pc_worldgen::feature::grow_tree`, a
  dev-dependency of pc-world's tests), so bone meal on a sapling is held to Java's tree; nothing is left to other
  packages there.
- WP09 + WP11 moved to WP11's merge (above): the server's levels populate through `LevelGenerator` and install the
  tree hook.

Closed at WP18's merge:
- **WP05 + WP18:** the cobweb holds the chips that fly into it, and flowing water carries floating leaves; both are
  held to the JVM by `particle_parity`.
- **WP16 + WP18:** the particles, the rain and the snow are lit by the world's light; the pictures match the Java
  frames' brightness (docs/reports/WP18.md, "At the merge with main").

Closed at WP06's merge:
- **WP05 + WP06:**
  - The chest, furnace and dispenser block entities are `Container`s (`block_entity::container::impl_container!`),
    and the menus reach them through `inventory::container::block_entity_container`. The furnace gives the menu its
    three values through `get_data` and `set_data`.
  - The furnace cooks with WP06's `FurnaceRecipes`; the stand-in table is gone.
  - The chest opens itself, or Java's nest of `CompoundContainer`s named "Large chest", with
    `Player::open_container`. The dispenser, the furnace and the workbench open with `open_trap`, `open_furnace` and
    `start_crafting`.
  - Bone meal grows crops (`CropBlock::grow_crops_to_max`) and saplings (`SaplingBlock::grow_tree`), and a disc goes
    into the jukebox (`RecordPlayerBlock::set_recording`).
  - `item_parity` holds nine more item uses to Java's results, and runs the furnace and dispenser menus on the real
    block entities, as Java's reference did.

Closed at WP05's merge:
- **WP02 + WP05:** `registry_parity` now checks every block's drops against the JVM's registry dump: with each data,
  under four seeded randoms, the count and the kind (`getResourceCount`, `getResource`), and the data of what drops
  (`getSpawnResourcesAuxValue`). WP02 had left them switched off for WP05.
- The bed's seam for the sleep packet is WP11's now (`// WP11:` in `block/bed.rs`): `ServerPlayer` sends it.

Closed at WP07's merge:
- **WP07 + WP23:** the boat (`tick`, `positionRider`) and `Player.drop` call `pc_core::java::{sin, cos}`, and
  `entity_parity`'s `java_math_matches` checks them against the JVM bit for bit.
- **WP07 + WP10:** `pc_storage::entities` loads a chunk's entities with `entity_io::load_static` and saves them with
  `Entity.save`. The stand-in `StoredEntity` is gone. The storage's round trips, and Java's dump of its test world
  with each entity's saved tag, still match.
- Java's `Mob` is abstract, so `EntityIO` makes no "Mob" (id 48) and skips its tags (`entity_io::can_make`). WP07
  had made one.

Closed at WP14's merge: grass, foliage and water colours, the last part of WP02 + WP03. They are in
`pc_world::level::colormap`, where the level and the meshing read them, and `pc_render::colormap::load` fills them.

Moved at WP15's merge:
- **WP02 + WP15** became WP13's: the client's level implements the sky's `SkyLevel` (WP13's section).

Closed at WP23's merge: `Mth`'s sine table and `Dimension.getTimeOfDay` now call `pc_core::java::{sin, cos}`, so
they are the JVM's for every input and on every platform.

Closed at WP08's merge:
- **WP08 + WP10:** a chunk read with its light comes in `LightState::Joined`, so the engine does not light it again
  (`decode_level`; the test `the_light_engine_does_not_relight_saved_chunks`). Joining it to its neighbours still
  settles stale light that b1.7.3 saved by a border: in the Java game's 3 × 3 test world about 870 of 590,000 values
  change, and about 3,900 round the Nether's lava.

Closed at WP02's merge:
- **WP02 + WP03:**
  - `Level` holds the `Dimension` and so its `BiomeSource`. `Level::new` takes a `DimensionKind` and makes the
    dimension for the level's seed, as Java's `dimension.init(level)` did. `get_biome_source()` returns it.
  - `Level` implements `pc_world::dimension::SpawnLevel`. `setInitialSpawn` uses it (WP11).
  - A level source's chunk is `LevelChunk::from_blocks(x, z, &blocks)` on its `ChunkBlocks`, then
    `level.recalc_heightmap_detached(&mut chunk)`, then inserting it: Java's order.
  - Chunks don't keep the `BiomeBlock`, as b1.7.3's didn't. Biomes are asked of the biome source, which gives the
    same answer every time; a package may cache them where it measures a need (WP14 per meshing job).
- **WP01 + WP02:**
  - Block entities and item stacks read and write pc-nbt's `CompoundTag`. The stand-in `pc_world::tag` is gone.
  - `LevelData` stays in pc-storage. The level keeps its running part as `pc_world::level::LevelInfo`, and WP10
    converts between them on load and save.

**Crates the port map moved** (at WP04's merge, so that no crate reaches up the graph):
- `LightColor` is in pc-world (`pc_world::light::light_color`), because `Level`, `Entity` and `LiquidTile` pack light
  with it. WP02 ported the part the level uses; WP14 adds the rest to the same file.
- `Wind` is in pc-render (`pc_render::weather::wind`), because `Atmosphere`, `GameRenderer` and `SnowFall` use it.
- `ParticleSprites` is in pc-render (`pc_render::particle::particle_sprites`), because `Textures` and the fishing
  line's renderer use it.
- `Font` is in pc-render (`pc_render::font`) and is WP17's, because name tags, signs, maps and item counts draw text a
  wave before the screens do.

## Status

| WP | name | status |
|---|---|---|
| WP00 | shell | done |
| WP01 | NBT, region files, level.dat | done |
| WP02 | world core | done |
| WP03 | noise, biomes, dimensions, terrain | done |
| WP04 | GPU layer, textures, core shaders | done |
| WP05 | block behaviour, block entities | done |
| WP06 | items, crafting, inventories | done |
| WP07 | entities, pathfinding | done |
| WP08 | light engine | done |
| WP09 | population, features, Konsent | done |
| WP10 | storage | done |
| WP11 | server | in progress (started at WP13's merge; singleplayer on main at 9d851b8; explosions, spawning and portals split off as WP11b) |
| WP11b | explosions, mob spawning, portals | done (its calls are WP11's) |
| WP12 | protocol | done |
| WP13 | client play | done |
| WP14 | terrain rendering | done |
| WP15 | sky and atmosphere | done |
| WP16 | world light and shadows | done |
| WP17 | entity, item and hand rendering | done (with the client's whole frame) |
| WP18 | weather and particles | done (its joins with WP17 went to WP17's round) |
| WP19 | screens and HUD | done (menus, settings, languages and packs split off as WP19b) |
| WP19b | menus, settings, languages, packs | done (the game starts at the title screen) |
| WP20 | audio | done |
| WP21 | harness | wave 5 |
| WP22 | stats and achievements | done (its three screens come with WP19) |
| WP23 | Java's Math.sin and Math.cos | done |
| WP24 | b1.7.3's light for exact runs | done |

---

## WP01: NBT, region files, level.dat

**Owns:** `crates/nbt`, and in `crates/storage`: `region/`, `level_data.rs`, and `lib.rs`'s declarations of them.

**Delivers**
- **pc-nbt**, for `com.mojang.nbt`:
  - a `Tag` enum with typed accessors;
  - reading and writing named tags;
  - gzip (files) and zlib (chunks), as `NbtIo` does;
  - SNBT as the Java harness's `Snbt` parses and prints it.
- **pc-storage `region`:**
  - `RegionFile`: the McRegion `.mcr` format, sector allocation and timestamps as b1.7.3 writes them;
  - `RegionFiles`: the open-file cache.
- **pc-storage `level_data`:** `LevelData` to and from `level.dat`, every field b1.7.3 keeps.

**Acceptance**
- Round trips are byte-exact on real b1.7.3 files:
  - read and write `level.dat`;
  - read and write a region file's chunks (the uncompressed NBT is byte-identical);
  - test files come from a world the Java game generates.
- SNBT output matches the Java harness's for a set of tags (reference via `tools/java-ref`).
- Malformed input gives errors, never panics. Fuzz the readers briefly with arbitrary bytes in a test.

---

## WP02: world core

The keystone: waves 2 and 3 build on its traits. Land the interfaces early and keep them stable.

**Owns:** `crates/world`, except `synth/`, `biome/` and `dimension/` (WP03). `ids.rs` grows here.

**Delivers**
- **`material`:** `Material` and its subclasses as data; `MaterialTint`.
- **`block`, the Block trait:**
  - `BlockProps`;
  - the registry of all 102 blocks, built in `Tile`'s static order;
  - for every block class, the construction-time properties: destroy time, explosion resistance, light emission,
    light block, sound type, material, texture names, description id, `sendTileData` and the rest;
  - the static and shape methods: render shape, `isCubeShaped`, `isSolidRender`, `getAABB`, `getShape` (returned,
    not stored: PORTING.md "Blocks and items"), texture by face and data, render layer, colour multipliers.
  - Behaviour methods (`tick`, `use`, `neighborChanged`, `onPlace`, redstone and the rest) are declared in the trait
    with the base `Tile` bodies. WP05 overrides them per block.
- **`item`:** the Item trait, `ItemProps`, the registry of every item with construction-time properties (ids, stack
  sizes, damage, icons, description ids), and `ItemStack` (`ItemInstance`) complete, with its NBT. Item behaviour is
  WP06's, with the same trait split as blocks.
- **`block_entity`:** the `BlockEntity` trait and base, with NBT and the id registry. Subclasses are WP05's.
- **`chunk`:**
  - `LevelChunk` on 16³ sections, with b1.7.3's layouts inside each section;
  - `DataLayer`, heightmaps, the skylight column data the light engine will need;
  - `ChunkSource` (trait), `EmptyLevelChunk`, and `ChunkMap` (RESEARCH.md E1).
- **`level`:**
  - `LevelSource` (read-only blocks);
  - the `Level` struct with b1.7.3's shared block and data access, `setTile` and friends with their update rules,
    heightmaps, AABB and collision queries over blocks;
  - the entity arena (`EntityId` → entity, the take-out tick of PORTING.md, with a placeholder entity trait that WP07
    fills);
  - time and weather fields, the level random, the `LevelListener` trait;
  - stubs for what WP07, WP08 and WP11 add, marked with their package.
- **Item ids** in `ids.rs`, next to the block ids.

**Acceptance**
- **JVM dump of every block:** id, class, every construction property, AABB, isCubeShaped, isSolidRender, light
  emission and block, explosion resistance, the texture per face for each data value 0–15, render shape. The Rust
  registry matches it field for field.
- **JVM dump of every item:** the same treatment.
- **Chunk tests:**
  - setting and getting blocks, data and light in every section;
  - the heightmap after edits matches b1.7.3's `LevelChunk` (reference via tools/java-ref on a hand-built chunk);
  - `ChunkMap` against a `HashMap` under random operations.
- **`Level` tests:** `setTile` / `setData` notification order recorded through the listener matches the Java for a
  scripted sequence.

---

## WP03: noise, biomes, dimensions, terrain

**Owns:** `crates/world/src/{synth,biome,dimension}/`, and `crates/worldgen`, except `feature/`, `structure/` and
the `postProcess` half of each level source (WP09).

**Delivers**
- **`synth`:** `ImprovedNoise`, `PerlinNoise`, `SimplexNoise`, `PerlinSimplexNoise`, bit-exact.
- **`biome`:**
  - `Biome` and its subclasses as data: colours, top and filler blocks, snow, rain;
  - mob lists that name entities by their save id (`"Zombie"`) until WP07;
  - `BiomeSource`, with its temperature, downfall and biome arrays bit-exact;
  - `FixedBiomeSource`.
- **`dimension`:**
  - `Dimension`: normal, hell, sky, flat;
  - its brightness ramp, time of day, sunrise colour, fog colour, cloud height and spawn rules, as data and pure
    functions;
  - choosing a level source goes to `pc_worldgen::level_source_for(dimension, seed)`.
- **pc-worldgen terrain**, the parts of chunk generation that need no neighbours:
  - for `RandomLevelSource`, `HellRandomLevelSource`, `SkyLevelSource` and `FlatLevelSource`: `prepareHeights`,
    `buildSurfaces` and the cave carvers (`LargeCaveFeature`, `LargeHellCaveFeature`);
  - output is a chunk's raw block array;
  - generation is thread-safe, so terrain runs on workers;
  - provide a function that fills many chunks in parallel.
- **Speed.** Measure chunks per second on one thread and on all of them, against the Java (RESEARCH.md §2 has its
  numbers).

**Acceptance**
- **Raw block arrays bit-exact against the JVM.** Use at least 4 seeds (0, a positive, a negative, and a text seed
  hashed by `string_hash`) × 32 chunks each, including far-out and negative coordinates. Cover every dimension's
  source.
- **Biome arrays** (temperature, downfall, biome) bit-exact for the same chunks.
- **Noise functions** bit-exact on sampled inputs.

---

## WP04: GPU layer, textures, core shaders

**Owns:** `crates/render/src/{gpu,texture,ptexture}/`, `crates/render/src/{tesselator,textures}.rs`,
`assets/shaders/{core*,include,post}`, and `crates/assets` where textures are concerned.

**Delivers**
- **The pipeline cache** that replaces `RenderSystem`:
  - pipelines keyed by the state a draw needs (blend, depth, cull, vertex layout, shader and flags);
  - frame uniforms from `FrameUniforms`, laid out to match the GLSL's block;
  - the scene target with depth;
  - bloom (`Bloom`, `post/bloom_*`) and the composite pass;
  - `FullscreenPass`;
  - `Mesh`, `QuadIndexBuffer`, `VertexLayout` with PrimeCraft's packed vertex format;
  - the matrix stack on glam;
  - a `Tesselator` replacement for immediate geometry (lines, interface, held items) that batches into buffers;
  - GPU timing (`FrameProfiler`) with timestamp queries where supported.
- **Textures:**
  - `Textures` (texture manager);
  - `Stitcher`, `TextureAtlas`, `AtlasSprite`, `Icon`, `FlippedIcon`, `IconRegister`, `SpriteMipmaps`;
  - the same atlas layout rules and mip generation, with the user's PNGs or placeholders;
  - emission maps (`_e.png`), as PrimeCraft reads them.
- **Procedural textures** (`ptexture`): water, lava, fire and portal computed as b1.7.3 computes them (same pixels
  for the same random); clock and compass composed over their item textures.
- **WGSL ports:**
  - `core.vsh/fsh` with `core_lines.gsh`'s line expansion moved to the vertex shader;
  - `include/*.glsl`;
  - `post/*`.
  - Every binding the GLSL has is present. Inputs from later packages (shadow maps, light volumes, the atmosphere)
    get neutral defaults until those packages land: fully lit, no fog. That way WP14–WP18 only fill them in.
- **A test scene:** placeholder-textured cubes through the core pipeline, offscreen.

**Acceptance**
- **Shader validation without a GPU.** A test validates every WGSL program with naga, in every `#ifdef` variant the
  game uses, so CI needs no GPU.
- **Procedural textures:** pixel-exact against the JVM for fixed seeds over a number of frames.
- **Atlas:** the same sprite placement as `Stitcher` for the same set of sizes (JVM reference).
- **A look at the test scene.** Offscreen screenshots of the test scene, looked at and described in the report. No
  validation errors in wgpu's log.

---

## WP05: block behaviour, block entities

**Needs:** WP02, WP07. **Owns:** behaviour methods in `pc_world::block::*`, and `pc_world::block_entity::*`.

Every `Tile` subclass's behaviour:
- ticks and random ticks;
- `use`, `attack`, `onPlace`, `onRemove`, `neighborChanged`, `setPlacedBy`;
- redstone power;
- liquids' flow;
- fire spread;
- pistons and their moving blocks;
- rails;
- doors, beds, crops, cactus, reeds;
- spawning items when broken (`spawnResources`, drop chances).

Also every block entity: chest, furnace, dispenser, sign, mob spawner, note block, record player, piston piece.

**Saplings** grow trees with pc-worldgen's features (WP09), which pc-world cannot call. Grow them through a hook the
server installs on the level, naming the tree by WP03's `TreeKind` after the same random draws. WP09 implements the
hook.

From WP02 (docs/reports/WP02.md):
- The `Block` trait's defaults are `Tile`'s bodies, so a block whose override is not ported yet runs Tile's. Each
  block module's `//!` line and its port-map notes say what WP05 adds.
- Also WP05's: the drops (`getResource`, `getResourceCount`, `getSpawnResourcesAuxValue`), leaf decay's scratch
  state, and the block entity subclasses. Until then `entity_tile_on_place` makes a placeholder, marked `// WP05:`.

From WP10 (docs/reports/WP10.md): `PlaceholderBlockEntity` keeps the tag it was loaded from and writes it back, so a
chest's items survive a save. Each subclass you port takes over its id. `crates/storage/tests/java_world.rs` loads and
saves every kind of block entity but the piston, byte for byte, and must still pass.

From WP07 (docs/reports/WP07.md):
- Entities reach blocks through the `Block` trait: `entity_inside`, `step_on` and `handle_entity_inside` are called
  where Java called them, with the entity as `&mut dyn Entity`. `handle_entity_inside` does nothing by default:
  flowing water's push is yours.
- An entity that is acting is out of the level's arena, so looking up its own id finds nothing (deviation 7).
- `get_destroy_progress` takes the level, since a player under water digs slower.

**Acceptance**
- **Scripted scenes compared tick by tick against the JVM:**
  - water and lava flow on a test layout;
  - redstone circuits (torch towers, repeaters, wire networks, quasi-connectivity);
  - pistons pushing and pulling sticky arrangements;
  - fire spread with a fixed random;
  - crop growth with a fixed random;
  - rail shapes.
- **References** use the Java `Level` on an in-memory chunk source in a `tools/java-ref` program. The Java game's
  `MemoryLevelStorage` and a flat source can stand a Level up without the client.

---

## WP06: items, crafting, inventories

**Needs:** WP02, WP07. **Owns:** behaviour methods in `pc_world::item::*`, `pc_world::item::crafting`,
`pc_world::inventory`, `pc_world::entity::player::inventory`, `pc_world::item::map_data`.

**Delivers**
- every item's behaviour: `use`, `useOn`, `hurtEnemy`, `mineBlock`, durability, food;
- `Recipes`, with every recipe in b1.7.3's order;
- `FurnaceRecipes`;
- containers and menus with slot logic (`AbstractContainerMenu.clicked`: every click type);
- the player's `Inventory`;
- maps (`MapItem`, `MapSavedData`) with b1.7.3's colours.

From WP10 (docs/reports/WP10.md): `MapSavedData` implements `pc_world::saved_data::SavedData`. `pc_storage`'s
`SavedDataStorage` keeps it in `data/map_<n>.dat`, and `get_next_id("map")` gives the number. The storage tests use a
raw stand-in until yours lands.

From WP07 (docs/reports/WP07.md): `pc_world::entity::player::inventory` has what a player needs: picking up,
dig and attack speeds, armour, dropping and saving. Its `Container` side is yours. The menus are marked `// WP06:` in
`player.rs` (`closeContainer`, `Player.remove`, a menu that is no longer valid) and in `minecart.rs` (a chest
minecart's `openContainer`).

**Acceptance**
- **Crafting:** every recipe, and every 3×3 grid of a sampled set, gives the same result as the JVM.
- **Container clicks:** a scripted click sequence on each menu gives the same slots as the JVM.
- **Maps:** map colours for a test level match.

---

## WP07: entities, pathfinding

**Needs:** WP02. **Owns:** `pc_world::entity`, `pc_world::pathfinder`.

**Delivers**
- `Entity` and the whole tree:
  - `Mob`, `PathfinderMob`, `FlyingMob`;
  - animals, monsters, `Player` (the shared part), items, boats, minecarts, TNT, falling blocks;
  - projectiles, paintings, lightning;
- `SynchedEntityData`;
- `EntityIO` (save ids and NBT), including the mapping that turns the biomes' mob lists (save ids with weights,
  WP03) into `Biome.getMobs(MobCategory)`;
- `MobCategory`;
- the pathfinder.

Movement and collision (`Entity.move`), water and lava physics, damage, knockback, AI and pathfinding are all
faithful, and every random call stays in order.

`SynchedEntityData` keeps its values and dirty flags in pc-world. Writing them into packets (`pack`, `unpack`,
`packAll`) is the protocol's (WP12), because pc-world cannot depend on pc-protocol.

From WP02 (docs/reports/WP02.md): replace `PlaceholderEntity` with the real tree, and add `spawn_item_entity`, riding,
sleeping and `getEntitiesOfClass` to the level.

**Acceptance**
- **Movement:** a scripted entity on test terrain matches the JVM's position, motion and flags tick by tick for each
  kind, with a fixed random:
  - walking into walls, stairs and slabs;
  - falling, swimming, minecart rails, boats.
- **AI:** pathfinder results match on test layouts.
- **NBT:** save and load round trips match Java's NBT.

---

## WP08: light engine

**Needs:** WP02. **Owns:** `pc_world::light`, the light parts of `pc_world::chunk`.

**Delivers**
- a breadth-first sky and block light engine (RESEARCH.md §5.3, E2):
  - light for new chunks, computed on workers;
  - incremental updates on block changes;
  - correct across chunk borders;
- `LightLayer`;
- the public API the level and the renderer read.

From WP02 (docs/reports/WP02.md):
- `update_light`, `update_lights` and the pending count are yours. The chunk code already makes Java's light
  requests, in Java's order.
- Keep Java's drop of a request whose middle column is in a chunk that is not loaded, or is empty. Without it, new
  chunks get different light.
- `light_request_hook` is a test seam on `update_light`. Keep it, or replace it with one of your own.

**Acceptance**
- **Converged light matches b1.7.3.** On generated chunks (WP03 terrain where merged, otherwise built scenes), the
  light after full propagation equals what b1.7.3's `LightUpdate` converges to, wherever b1.7.3 converges correctly.
  The report lists and explains every difference.
- **Speed:** measured against the Java's relighter on the big-dig scene of RESEARCH.md §2.

---

## WP09: population, features, Konsent

**Needs:** WP03, WP05 (plants' survival rules, the monster room's block entities). **Owns:** `pc_worldgen::feature`,
`pc_worldgen::structure`, the `postProcess` of each level source.

From WP03 (docs/reports/WP03.md):
- The level sources keep every noise generator as a public field, `forestNoise` included.
- They keep no `Random`, so `postProcess` makes its own `JavaRandom`, seeded as b1.7.3 seeds it.
- `Biome::get_tree_feature` returns a `TreeKind` after the same random draws; build the feature from it.

`BasicTree` calls `Math.sin` and `Math.cos` with random angles: use `pc_core::java::{sin, cos}` (WP23). Its
`Math.pow(v, 2.0)` is `v * v` (PORTING.md, "Maths functions").

b1.7.3 makes no animals when it populates a chunk: its `MobSpawner` has no `postProcessSpawnMobs`, which came in a
later version. Population makes no entities. The monster room's spawner and chest are block entities (WP05).

From WP05 (docs/reports/WP05.md, "For WP09"):
- **Saplings** grow through `pc_world::block::sapling::TreeGrower`, `fn(&mut Level, TreeKind, i32, i32, i32) ->
  bool`, kept on the level as `Level::tree_grower`.
  - `SaplingBlock::grow_tree` makes Java's draws first (an oak is a `BasicTree` when `nextInt(10) == 0`), then calls
    the hook.
  - The hook draws from `level.random`, as Java's `feature.place(level, level.random, x, y, z)` did. It returns
    whether the tree fit; when it did not, the sapling comes back.
  - Write the hook in pc-worldgen; the server (WP11) puts it on each level. A plain `fn` is enough unless a feature
    needs state, and it can become a boxed closure without changing the call site.
- **Plants:** the blocks' survival rules (`may_place`, `can_survive`) are ported. The features that place flowers,
  mushrooms, reeds, cactus and pumpkins call them, as Java's did.

**Acceptance**
- **Fully populated chunks are bit-exact against the JVM**, populated in the same order. This covers blocks, data,
  and the block entities population makes (the monster room's spawner and its chest's loot).
- **The Konsent** generates in the same places, block for block, in a test world.

---

## WP10: storage

**Needs:** WP01, WP02. **Owns:** the rest of `crates/storage`.

**Delivers**
- chunk NBT to and from `LevelChunk`, entities and tile entities included;
- `McRegionChunkStorage`, `McRegionLevelStorage(Source)`, `LevelSummary`;
- old-format conversion (`OldChunkStorage`, as b1.7.3 converts Alpha worlds);
- player files (`PlayerIO`), saved data (`SavedDataStorage`), `session.lock`;
- an IO thread that loads and saves without blocking the tick thread (E7).

From WP01 (docs/reports/WP01.md):
- **The region file cache.** `RegionFiles` closes every file when 256 are open, as Java's cache did. An LRU cache is
  better here and changes nothing on disk.
- **Region IO errors.** Log them and carry on, as b1.7.3 did. A damaged region file must never stop the server.

From WP02 (docs/reports/WP02.md):
- `fixTiles` (`ChunkTileFixer`) is yours.
- Convert `LevelData` into the level's `LevelInfo` on load, and back on save.

**Acceptance**
- **Compatibility both ways:**
  - a world saved by the Java game loads, and saving it again gives byte-identical uncompressed chunk NBT;
  - a world saved here loads in the Java game (checked with a `tools/java-ref` loader).

---

## WP11: server

**Needs:** WP05–WP10. **Owns:** `crates/server` (building on the shell).

**Delivers**
- `ServerLevel`'s tick: weather, time, spawning, block ticks (the tick wheel, E3), random ticks (E4), entities;
- the chunk cache with the async pipeline (E6) and unloading;
- `PlayerViewMap` (chunks to players) and the tracker (S3);
- `ServerGameMode` (digging and placing, validated);
- `ServerPlayer`, `ServerPlayers`, commands, `server.properties`, the op, ban and white lists, saving;
- `Explosion`, `MobSpawner`, `PortalForcer`;
- the singleplayer behaviours of ARCHITECTURE.md.

From WP02 (docs/reports/WP02.md):
- The whole-level tick is yours: weather, sky darkness, random ticks, spawning, saving. So is the chunk cache.
- The tick wheel replaces the stand-in `ScheduledTicks`, with the same order.
- `setInitialSpawn` goes through `SpawnLevel`.
- A level source's chunk is `LevelChunk::from_blocks`, then `level.recalc_heightmap_detached`, then inserting it.

From WP10 (docs/reports/WP10.md, "How the chunk cache (WP11) uses it"):
- **Loading:** `request_load`, then `take_loaded` each tick, and `finish_load` before inserting a chunk. In exact runs
  use the blocking `load`, which keeps b1.7.3's order: a background load arrives a tick later.
- **Saving:** `save` or `save_in_level` for each chunk `LevelChunk::should_save` picks (24 per autosave). Set
  `last_save_time`, clear `unsaved`, and call `flush` after a forced save. A `LevelConflict` from `save` is the
  exception Java threw.
- **Region files:** the cache still closes all at 256 files, as b1.7.3 did. Swap in an LRU only if a large server's
  profile asks for it.

From WP08 (docs/reports/WP08.md, "A new chunk's light"):
- **New chunks:** insert them `Unlit`, populate, then run `update_lights`. Lighting each chunk before populating
  changed one block in 98 chunks checked; this order changed none.
- **The Nether's source never calls `recalcHeightmap`:** its heightmaps stay 0. The order above
  (`LevelChunk::from_blocks`, then `recalc_heightmap_detached`) is the overworld's.
- **Workers:** `light_chunk` can light new chunks on workers, with the same result. Whether that pays is yours to
  measure.
- **Exact runs** drain light as b1.7.3 did, through WP24's path.

From WP24 (docs/reports/WP24.md, "Where the Java game drains light"), in exact runs:
- **The dedicated server,** each tick and for each level in order: `tick()`, then `while update_lights() {}`, then
  `tick_entities()`. At start, drain until false after each chunk of the spawn area.
- **The integrated server,** each tick: lightning, `tick_entities()`, `tick()`, then one `update_lights()`. At the
  start of a world, on respawning and on changing dimension, drain until false after each of `prepareLevel`'s
  17 × 17 spots.

From WP07 (docs/reports/WP07.md):
- `Level::explode` does nothing until `Explosion` is ported. Creepers, TNT and fireballs already call it.
- The mob spawner reads `Biome::get_mobs` and `MobCategory`, and makes mobs with `entity_io::new_entity`.
- Respawning at a bed: `get_bed_respawn_position` does not make the four chunks round the bed first, as Java's
  server did. Loading a sleeping player stands it up without freeing the bed (deviation 6).
- Entity ids come from a counter per level. `EntityArena::with_id_counter` shares one counter between the levels
  that Java's one static counter served.

From WP12 (docs/reports/WP12.md, "Interfaces for WP11 and WP13"):
- **Logging in:** b1.7.3's ban, IP ban and white lists and "The server is full!" go in a `LoginCheck`
  (`MinecraftServer::set_login_check`), which runs on the tick thread. "You logged in from another location" needs
  the player list: move the call there if that is simpler.
- **Packets:** `crates/server/src/session.rs` stands in for `PlayerPacketListener`: it takes up to 101 packets a tick
  and answers keep-alives. Its `match` on packets becomes yours.
- **The tracker** sends b1.7.3's values, to keep its numbers: positions as `floor(x*32)/32`, motion as
  `(int)(xd*8000)/8000` clamped to ±3.9, angles as their byte value turned back into degrees. The encoding sends values
  on those grids in as few bytes as b1.7.3 did, and anything else exactly.
- **Chunk pacing:** `Link::delayed_count` counts the chunk, block and sign packets not yet taken. b1.7.3's
  `ServerPlayer` sent a chunk only while fewer than 4 waited. Over the in-memory link that paces chunks to the client's
  frames: decide whether singleplayer keeps the rule.

From WP05 (docs/reports/WP05.md, "For WP11"):
- **Explosions:** `Level::explode` is still a stub. The block side is ready: `Block::get_explosion_resistance(source)`,
  `spawn_resources_odds(level, x, y, z, data, 0.3)` and `Block::was_exploded`, where TNT primes itself with a fuse of
  10–29 ticks.
- **Random ticks:** `Level.tickTiles` calls `blocks().block(id).tick(level, x, y, z)` for each picked block with
  `blocks().should_tick[id]`. Scheduled ticks already reach `Block::tick` through `Level::tick_pending_ticks`.
- **Block events:** `Level::tile_event` runs `trigger_event`. The server's level also broadcasts the block event
  packet, as `ServerLevel.tileEvent` did.
- **Block entities:** one that sets `base.changed` reaches the listeners as `tile_entity_changed`;
  `Level::tile_entity_changed_at` does the same for a caller not holding it.
- **Trees:** put WP09's `TreeGrower` on each level (`Level::tree_grower`). Without it saplings never grow.
- **Beds:** `ServerPlayer`'s `startSleepInBed` override tells the players round it with WP12's `UseBed`, at the
  `// WP11:` mark in `block/bed.rs`.
- **Block state shared by the levels:** Java kept the block state in static fields (the chest random, the torches'
  burn-out list, the pistons' and the dust's flags), so the overworld and the Nether shared it. Here each level has
  its own `BlockRuntime`. Share one between the server's levels, which tick in turn, so that the draws stay Java's
  (WP05's open question 1). The same holds for `Item.random`, which is `level.item_random` here (WP06's open
  question 1).

From WP06 (docs/reports/WP06.md, "For WP11"):
- **Saved data:** put pc-storage's `SavedDataStorage` into `level.saved_data` (a `Box<dyn SavedDataStore>`). The
  level holds a `MemorySavedData` until then. Share one store between the levels if b1.7.3's server did.
- **The spawn:** `Level::may_interact(player, x, y, z)` says yes. The server's level keeps other players off the
  spawn, as Java's did.
- **The server player's menus:** implement `Player::open_container`, `start_crafting`, `open_furnace` and
  `open_trap`, making the menus with `ContainerMenu::with_size(container, size)`, `CraftingMenu::new(x, y, z)`,
  `FurnaceMenu::new(furnace)` and `TrapMenu::new(trap)`, and set `container_menu`. Add the player as a
  `ContainerListener` with `add_slot_listener(listener, p, level)` after `interact` returns: a chest minecart opens
  its menu from its own `interact`, while it is out of the arena, and the first refresh would see it empty.
- **Clicks:** `with_open_menu(p, level, |menu, p, level| menu.clicked(slot, button, shift, p, level))`, then
  `broadcast_changes(p, level)`, with `set_synched(player_id, bool)` and `is_synched(player_id)`. The player's tick
  already closes a menu that fails `still_valid`.
- **Maps:** `MapItem::get_data(stack, level, player)` gives an `ItemData` packet's bytes.
  `MapItem::draw_surroundings` reads only the chunks the level has; Java's server loaded or made the rest.

**Acceptance**
- **Exact runs:** a scripted singleplayer session in exact mode gives the same world hash after N ticks as the Java
  game's harness running the same script.
- **Load:** the bot load test of RESEARCH.md §8 (100 bots) holds 20 TPS, with p99 tick time reported.

---

## WP11b: explosions, mob spawning, portals

Split off from WP11 at WP13's merge, so that two agents build the server side at once.

**Needs:** WP05, WP07. **Owns:** `pc_world::level::{explosion, mob_spawner, portal_forcer}`.

**Delivers**
- `Explosion`, both halves (`explode` and `finalizeExplosion`), behind `Level::explode`; the client's Explode packet
  runs it as b1.7.3's client did;
- `MobSpawner`: natural spawning each tick and the spawning while players sleep;
- `PortalForcer`: finding or building the portal on arrival.

WP11's `ServerLevel` and `ServerPlayers` call them where Java's server did.

**Acceptance:** explosions, spawning ticks and portal arrivals match JVM dumps, with seeded randoms.

---

## WP12: protocol

**Needs:** WP02, WP07. **Owns:** `crates/protocol`, `pc_server::net`.

**Delivers**
- the full packet set, covering everything b1.7.3's 53 packets carry;
- an encoding;
- the TCP link: framing, a login handshake (`PendingConnection`), writes flushed at the end of each tick,
  compression on workers;
- the in-memory link carrying the same packets unencoded.

From WP07 (docs/reports/WP07.md): `SynchedEntityData` writes b1.7.3's wire format itself (`pack_all_into`,
`pack_dirty`, `unpack`, `assign_values`): use it or not. An entity a packet names by numeric id comes from
`entity_io::new_by_id`. `Level::broadcast_entity_event` reaches the players through `LevelListener::entity_event`.

**Acceptance**
- every packet round-trips through the encoding (property tests);
- a dedicated server and a client connect over TCP on localhost and play;
- per-packet sizes reported against b1.7.3's.

---

## WP13: client play

**Needs:** WP07, WP12. **Owns:** `pc_client::{level, player, gamemode, connection}`, the play half of `pc_client::game`.

From WP08 (docs/reports/WP08.md): a chunk the server sends with its light comes in `LightState::Joined`. The client's
level runs `update_lights` for the edits it makes itself. One run after a huge edit took 25 ms: split it over frames if
that shows.

From WP24 (docs/reports/WP24.md): the client's level drains light once a frame, after the frame's ticks and before
drawing. In exact runs it hears `tile_changed` for each light value set, and `LevelRenderer::tile_changed` marks the
blocks round it dirty, as Java's did.

From WP14 (docs/reports/WP14.md, "Open questions") and WP16 (docs/reports/WP16.md, "Interfaces"), the client's frame
in `Drawing::draw`. `crates/render/examples/light_scene.rs` does it all:
- make the `LevelRenderer` before the atlas loads, and call `pc_render::colormap::load` after it;
- call `set_level` when the level changes and `set_options` when the options do;
- each frame:
  1. set the world light's `view` (`LightView`) from the options and the player;
  2. `prepare_frame`;
  3. `SkyFrame::begin`;
  4. `light_volume_mut().update(..)`;
  5. `SunShadow::render(.., !has_ceiling, x, y, z, a)`;
  6. `rs.upload_frame()`;
  7. `render_level`;
  8. `SkyFrame::finish`.

  WP17's `GameRenderer` moves steps 4 and 5 before the sky, as the Java had them;
- the level's listener forwards `tile_changed`, `set_tiles_dirty` and `falling_block_moved`, and keeps
  `section_light_changed`'s default, which marks the section's blocks dirty so that the light volume reads them again.

From WP07 (docs/reports/WP07.md): the client defines its own players (`LocalPlayer`, `RemotePlayer`) on the `Player`
trait, with the macros `crates/world/tests/entity_parity.rs` uses for its player.

From WP12 (docs/reports/WP12.md, "Interfaces for WP11 and WP13"):
- The client's `game.rs` handles `Welcome`, `KeepAlive`, `SetTime` and `Disconnect`, and logs the other packets at
  trace level. The others are yours: `ClientConnection`'s handlers.
- A link is the same over memory and TCP: `send`, `try_recv`, `drain`, `flush`, `close`, `close_after_flush`,
  `delayed_count`, `close_reason`, `is_open`, `is_closed`, `remote_address`. `primecraft --connect HOST[:PORT]` joins a
  dedicated server.
- A chunk arrives as `ChunkData(Arc<ChunkSnapshot>)`. `ChunkSnapshot::to_level_chunk` builds it with its heightmap
  (b1.7.3's client ran `recalcHeightmapOnly`) and its light `Joined`. Other boxes arrive as a `BlockRegion`
  (`BlockRegion::apply`). Entities' synched data come through `EntityData::from_packed`, items through
  `NetItem::to_stack`.
- Left open: the in-memory link has no cap on its backlog; `estimated_size` is high for small packets, so a link
  overflows at about 0.6 MiB of entity packets where b1.7.3 let about 2 MiB build up; the keep-alive's id could
  measure latency.

**Delivers**
- the client's level and chunk cache, filled from packets;
- `LocalPlayer` with `Input` and `KeyboardInput`;
- `RemotePlayer`, and interpolation of the entities the server sends;
- `MultiPlayerGameMode` (digging progress, placing);
- `MouseHandler`, camera turning;
- what every packet does on arrival (b1.7.3's `ClientConnection` handlers);
- the sound calls that belong to play (docs/reports/WP20.md, "Interfaces"):
  - `SoundEngine::update` each frame, with the local player's pose;
  - `play_music_tick` moved from `Client::tick` into the game mode's tick, skipped while paused;
  - level sounds through `in_hearing_range`;
  - records;
- the animated textures' world (docs/reports/WP04.md): fill `pc_render::ptexture::AnimationContext` each tick (time
  of day, fog, spawn, the player's x, z and yaw) and call `Textures::tick`, as `Minecraft.tick` did;
- the sky's inputs (docs/reports/WP15.md, "Interfaces"), replacing the `SkyLevelState` the client fills today with
  the server's time, clear weather and full sky light:
  - `pc_render::sky::SkyLevel` implemented for the client's level, with the Java's method names;
  - `SkyCamera` and `SkyView` from the player, where the client now stands a camera at the spawn point;
  - the fog under water and in lava, through `Atmosphere::liquid_color`, once there is a player.

**Acceptance**
- the local player's movement matches the JVM tick by tick on test terrain, for the same inputs;
- playing in singleplayer through the harness: walk, dig and place, with the server's world agreeing.

---

## WP14: terrain rendering

**Needs:** WP02, WP04, WP05 (shapes that depend on behaviour state). **Owns:** `pc_render::terrain`,
`pc_render::culling`, `pc_render::colormap`, the terrain half of `pc_render::level_renderer`,
`pc_world::level::region`, and `pc_world::light::light_color` beyond WP02's part.

**Delivers**
- `TileRenderer`, ported exactly: every block's quads, UVs, shading, smooth lighting and AO as PrimeCraft draws them;
- section meshing on workers from snapshots;
- the buffer arena;
- visibility and culling;
- chunk fade-in;
- biome colours;
- `LightColor` packing: the rest of `LightColor` (glow, corners, occlusion, averages, `max`, `blend`) in
  `pc_world::light::light_color`, next to WP02's `pack`. Replace any stand-in WP02 left, such as
  `block::liquid::light_color_max`.

From WP04 (docs/reports/WP04.md):
- **Block icons.** Register them on the block atlas (`Textures::atlas_mut(AtlasKind::Blocks).add_registrar(..)`),
  from the texture names the block registry holds. Until then the atlas holds only the missing sprite.
- **Sections** draw through `RenderSystem::draw_terrain`, an indirect multi-draw.
- **Colormaps.** `Textures::load_pixels` gives 64x64 placeholders, and the colormaps want 256x256: add a way to ask for
  the size (small and additive) rather than scaling. `load_pixels` hands out a shared copy, so ask again after a
  texture pack change.
- **Pictures.** The client has no level until WP13. Draw terrain through an example of your own, as WP04's test scene
  does (`crates/render/examples/test_scene.rs`), and compare it with the Java harness's frame of the same scene. The
  client's frame is WP15's: leave terrain out of it, behind the `// WP14:` mark WP15 leaves.
- An animation tick with mipmaps costs 0.65 ms on the main thread. If meshing needs that time, the levels can be made
  on a worker without changing a texel.

From WP02 (docs/reports/WP02.md):
- **Grass and foliage colours,** the last part of the WP02+WP03 join. `LevelSource::get_grass_color` and
  `get_foliage_color` answer white until now. They are a colormap lookup on the biome source's temperature and
  downfall. The client's level answers them too (the bits of a broken grass block take its tint), so put the lookup
  where both `Region` and the client's level reach it: for instance the colormaps' pixels as plain data in pc-world,
  which pc-render loads.
- `touchedSky` is yours.
- Shapes are returned, not kept in the block (deviation 1 in the report). For torches, ladders and the piston arm,
  Java's answer depended on what was asked last; the port answers the placed block's own shape.

**Acceptance**
- **Exact quads.** For every block id and data value in a test layout, the mesher's quads (positions, UVs, colours,
  light) equal the Java renderer's. Dump the Java `Tesselator` output with a `tools/java-ref` program.
- **Speed:** sections per second measured against the Java mesher.

---

## WP15: sky and atmosphere

**Needs:** WP04. **Owns:** `pc_render::sky`, `assets/shaders/sky`, `assets/sky`.

**Delivers**
- `Atmosphere`, `SkyRenderer`, `StarField`, `StarCatalogue`, `DeepSkyCatalogue`, `CloudRenderer`, `LightPollution`;
- every sky feature of the Java PrimeCraft (README): sunrise colours, moon phases, shooting stars, aurora, rainbow,
  zodiacal light, airglow, gegenschein, light domes, storm clouds;
- copy `minecraft/src/sky/*` (PrimeCraft's own data) into `assets/sky/` with its `CREDITS.txt`;
- replace the shell's placeholder sky (`pc_render::shell`, `pc_client::shell_sky`).

**The client's frame** is WP15's to move onto the render system (decided at WP04's merge):
- `RenderSystem`, then `SceneTarget` (`begin`, the sky, `copy_sky`, `finish`), with the frame uniforms filled each
  frame;
- leave a marked place (`// WP14:`) where terrain will draw;
- delete the shell's sky (`pc_render::shell`, `pc_client::shell_sky`, `assets/shaders/shell/`) once nothing uses it.

WP17's `GameRenderer` takes the frame over later.

**Inputs from packages not merged yet:**
- **The level.** In Java the atmosphere reads the level, the options and the camera through `mc`. pc-render cannot see
  pc-client, and the level (WP02) is not merged, so take what it reads as inputs: a narrow trait or struct that the
  client fills. The client knows only the level time today; the rest waits for WP13, behind a `// WP13:` mark.
- **The wind.** `Atmosphere.air` is a `Wind` (WP18's, `pc_render::weather::wind`). Leave a `// WP18:` mark, and expose
  the wind strength and angle that tick it.
- **The world's light.** `WorldLight.colorAt` (WP16) is used by `fogColor`, `liquidColor` and `writeFrame`. Take it
  through a seam with a neutral default.

**Acceptance**
- **Exact numbers:** sky, fog and sunrise colours, star positions and brightnesses, and moon phase match the JVM for
  sampled times, dimensions and biomes.
- **Pictures:** offscreen frames at noon, sunset, midnight and in rain, looked at and described in the report.

---

## WP16: world light and shadows

**Needs:** WP14. **Owns:** `pc_render::light`, `assets/shaders/shadow*`.

**Delivers**
- `WorldLight`, `LightSources`, `LightVolume`, `FallingLight`, `SunShadow` (the moment shadow maps with their compute
  passes);
- moving lights.

From WP04 (docs/reports/WP04.md): the shadow moments bind through `FrameInputs::set_shadow_moments`, and the light
volumes through `FrameInputs::set_light_volume`. `pipelines.rs` notes a bind group conflict for the shadow map.

From WP15 (docs/reports/WP15.md): implement `pc_render::sky::WorldLightColor` (`color_at(sky, block)`) for
`WorldLight`, in place of the `NeutralLight` the client passes today; `worldLight.update` goes at the `// WP16:` mark
in `crates/render/src/sky/frame.rs`. The sun's direction for `SunShadow` is the atmosphere's `sun_x`, `sun_y`, `sun_z`
and `sun_height`.

From WP08 (docs/reports/WP08.md): the light engine tells listeners once per section per run
(`LevelListener::section_light_changed`). By default that marks the section's blocks dirty, so its mesh is built
again. Decide with WP14's renderer whether a light change rebuilds the mesh or only updates the light it reads.

From WP14 (docs/reports/WP14.md): fill the `// WP16:` marks in `pc_render::level_renderer`: the world light on and
off around the layers, `lightVolume.blocksChanged` in `tile_changed`, and a `FallingCover` for `render_falling`.
`NeutralLight` stands in for the world light until then. The shadow pass draws terrain with `render_shadow_casters`.

**Acceptance**
- the numbers each computes on the CPU match the JVM for test scenes;
- shadow frames look right in offscreen screenshots.

---

## WP17: entity, item and hand rendering

**Needs:** WP04, WP07. **Owns:** `pc_render::{model, entity, block_entity}`, `pc_render::{game_renderer,
item_in_hand_renderer, map_drawer}`, the entity half of `pc_render::level_renderer`, `pc_render::light::item_lighting`,
`pc_render::font`.

**Delivers**
- `Font`, moved here from WP19 at WP04's merge: the same metrics and wrapping, drawn from the user's font texture or a
  readable built-in placeholder (never Mojang's). Name tags, signs, maps and item counts draw text with it;
- every model and entity renderer, with animation (`setupAnim`);
- block entity renderers;
- items on the ground and in the hand;
- `GameRenderer`: camera, view bobbing, FOV, hurt shake. It takes over the client's frame that WP15 set up;
- the map's drawing;
- item icons registered on the item atlas (docs/reports/WP04.md). The clock and compass animate from the
  `AnimationContext` the client fills (WP13).

From WP15 (docs/reports/WP15.md):
- `pc_render::sky::frame` does `GameRenderer`'s part of the frame for now: `setupClearColor`, `setupCamera`,
  `writeCamera`, `setupFog`, and the start and end of `renderLevel`. Move them into `GameRenderer`, adding bobbing,
  the hurt shake and the fog in liquids.
- Anaglyph's two eyes: the sky's parts already take the eye.
- The rainbow tesselates about 20,000 vertices each frame, as the Java does: 0.56 ms of CPU while it shows. Building
  it once would change no pixel. Measure and decide once the frame is yours.

From WP14 (docs/reports/WP14.md): the `// WP17:` marks in `level_renderer.rs` are yours: entities, block entities
(`TerrainRenderer::block_entities` lists them by position), the selection outline, cracks
(`tesselate_in_world_fixed`), and the entities' shadows. `BlockRenderer::render_tile` draws a block as an item, and
`render_falling` draws falling sand and gravel.

From WP07 (docs/reports/WP07.md): `Lightning::is_flashing`, `PrimedTnt::get_flash` and `Painting::motive` are there to
draw.

**Acceptance**
- model geometry and animation poses match the JVM for sampled times;
- offscreen frames of every mob.

---

## WP18: weather and particles

**Needs:** WP04, WP07. **Owns:** `pc_client::particle`, `pc_client::weather`, `pc_render::{particle, weather}`,
`assets/shaders/weather`.

**Delivers**
- `Wind`, `LocalWind`, `SnowFall`, rain;
- every particle and the `ParticleEngine`;
- block chips (`TileSurface`), falling leaves;
- PrimeCraft's wind physics;
- particle icons registered on the particle atlas (`ParticleSprites`, docs/reports/WP04.md).

**Where things sit.** `Wind` and `ParticleSprites` are in pc-render (`pc_render::weather::wind`,
`pc_render::particle::particle_sprites`), because pc-render code uses them; the atmosphere (WP15) holds the wind. Two
Java renderer methods make particles: `LevelRenderer.addParticle` (by name) and `GameRenderer.tickRain` (splashes).
pc-render cannot build pc-client's particles, so both move to the client's particle engine.

From WP15 (docs/reports/WP15.md): the atmosphere stores what Java passed to `air.tick(wind, angle)` in `air_wind` and
`air_angle`, at a `// WP18:` mark; give it its `Wind` there. Rain streaks are yours.

From WP14 (docs/reports/WP14.md): particles go at the `// WP18:` marks in `level_renderer.rs`. Entities and blocks
make them by name through `Level::add_particle`, which the level's listener passes on (`LevelListener::add_particle`).

**Acceptance**
- particle motion matches the JVM tick by tick for the same random and wind;
- wind fields match at sampled points.

---

## WP19: interface

**Split at WP17's merge** into WP19 (screens and HUD) and WP19b (menus, settings, languages and packs, below), so that
the game can be played sooner. WP19 keeps:
- the framework: `GuiComponent`, `Screen`, the buttons, `TextBox`, `ScrolledSelectionList`, the GUI scale,
  `GuiMessage`, the screen particles;
- the HUD (`Gui`, `ProgressRenderer`), with the debug screen;
- the in-game screens (chat, pause, death, bed, receiving the level, effects) and the container screens with the sign
  editor;
- WP22's three screens: `AchievementPopup`, `AchievementScreen`, `StatisticsScreen`;
- the GUI's half of the client's frame and input: `setScreen`, the screen over the level, the mouse grabbed and
  released, `pauseGame`, the keys that open screens.

The notes below are for both halves. Each takes the parts the split gives it.

**Needs:** WP04, WP06, WP13, WP17 (`Font`). **Owns:** `pc_client::{gui, options}`, `pc_world::locale`,
`pc_world::shared_constants`, `pc_assets::texture_pack`, `pc_client::{screenshot, crash_report}` (WP19b's parts as
listed under WP19b).

**Delivers**
- the HUD;
- every screen, with the same layout and text;
- `Options` reading and writing `options.txt` compatibly, and `KeyMapping`. Java writes floats there with
  `Float.toString`. WP01 ported that exactly as `pc_nbt::snbt::java_num`: move it to `pc_core::java` rather than
  write it again. Changing the sound or music volume calls
  `SoundEngine::update_options`;
- languages: copy `lang/*.lang` and `languages.txt` in, Russian included;
- the world list, rename, delete and the conversion screen, through `pc_storage::LevelStorageSource`
  (docs/reports/WP10.md);
- `EffectsScreen` holds the mist, aurora and wetness still, and sends shooting stars, through the atmosphere's forced
  values and `add_shooting_star` (docs/reports/WP15.md);
- texture packs. Java's `BufferedImage.getRGB` reads grayscale PNGs through a linear gray colour space, and pc-assets
  decodes them as sRGB gray. No PrimeCraft texture is gray, but a user's pack could be: match Java here
  (docs/reports/WP04.md);
- screenshots and crash reports.

From WP16 (docs/reports/WP16.md): the debug screen's light lines come from `gather_stats` on the light volume and
on the sun shadow.

From WP12 (docs/reports/WP12.md): the pause menu and the effects screen reach the integrated server through the
`Pause`, `Effect` and `GiveItem` packets.

From WP06 (docs/reports/WP06.md, "For WP19"):
- **Container screens** read the open menu: `menu.slots` gives each slot's `x` and `y`, `menu.slot_get(i, p, level)`
  the stack in it, `Slot::get_no_item_icon()` the empty armour slots' icons, and `p.player().inventory.carried` the
  stack under the mouse. Clicks go through `menu.clicked`.
- **The sign editor** opens at `Player::open_text_edit(level, x, y, z)`, which the local player implements.

**Acceptance**
- widget positions match the JVM's for each screen at several window sizes;
- `options.txt` round-trips with the Java game's;
- screenshots of every screen.

---

## WP19b: menus, settings, languages, packs

**Needs:** WP19's framework (merged to main at its "framework ready" commit), WP10, WP04, WP20, WP22. **Owns:**
`pc_world::locale::{language, i18n}`, `pc_world::shared_constants`, `pc_client::options::{options, key_mapping}`,
`pc_assets::texture_pack`, `pc_client::{screenshot, crash_report}`, and the menu screens in `pc_client::gui`: title,
world list with create, rename, delete and conflict, multiplayer connect, disconnected, error and out-of-memory,
options, video settings, controls, language and texture packs.

**Delivers**
- the languages, Russian included, with "locale ready" in its commit message, and `Options` with `KeyMapping` and
  options.txt, with "options ready": the parent merges both to main at once, for WP19's text and settings;
- options.txt, `texturepacks/` and `screenshots/` in the game's folder (`pc_client::game_dir`). With no folder (an
  `--offscreen` run without `--game-dir`), nothing is read or written and the defaults hold;
- the game starts at the title screen, as b1.7.3 did, unless the command line names a world or a server;
- `Translator` (WP22's) on the game's language;
- options changes reach their users: the GUI scale, the view distance and the video options, the sound volumes, the
  key mappings and the language.

**Acceptance**
- options.txt round-trips with the Java game's, byte for byte;
- every language key resolves as Java's does, in every language;
- texture packs read as Java's repository reads them;
- the screens' widget positions match the JVM's at several window sizes and GUI scales, with pictures beside the Java
  harness's.

---

## WP20: audio

**Owns:** `crates/audio`.

**Delivers**
- `SoundEngine` and `SoundRepository`: the same sound names, random variant choice, volumes, pitches, attenuation
  and music timing as b1.7.3;
- playback through a Rust audio crate, of the user's sound files found under the asset folder or a configured
  directory;
- silence, with no errors, when there are none.

**Acceptance**
- unit tests for name resolution, variant choice with a fixed random, and attenuation;
- no files means no errors and no audio thread busy-looping.

---

## WP21: harness

**Needs:** most of the game. **Owns:** `crates/harness`, plus a `primecraft-harness` app if useful.

**Delivers**
- every command of the Java harness, with the same arguments and replies;
- scripts, the socket protocol, screenshots, `report.txt`;
- exact runs drain light as the Java game does at the same points (WP24's report says where), so that light, and the
  spawning and growth that read it, match;
- the Java suites (`tools/harness/suites/*.txt`) run unchanged. The `atmosphere` command has the atmosphere's
  forced values, `settle` and `add_shooting_star` (docs/reports/WP15.md); `crates/render/examples/sky_scene.rs`
  shows the sky's inputs from flags.

From WP24 (docs/reports/WP24.md): A/B runs should drive both games through a schedule that is deterministic in Java:
`tickbench` with `light=frame` or `light=drain`, or `step` and `wait` where no tick queues more than 499 light boxes.

From WP16 (docs/reports/WP16.md): the shadow's light direction for the harness is `SunShadow::light_y` and `light_z`.

**Acceptance**
- the Java suites pass;
- A/B runs against the Java game's harness agree on world hashes in exact mode.

---

## WP22: stats and achievements

**Needs:** WP06, WP07. **Owns:** `pc_world::stats`, `pc_client::stats`, the stats and achievement screens.

**Delivers**
- every stat and achievement, with its id and requirements;
- `PlayerStats` with the stats file format kept;
- the statistics and achievement screens, and the achievement popup.

`ItemStack`'s stat awards (`crafted`, `mine_block`, `hurt_enemy`) are stubs marked `// WP22:` (docs/reports/WP02.md).

From WP07 (docs/reports/WP07.md): `Player::award_stat` does nothing by default, and `PlayerStat` names what the player
counts. The tool wear (`snap`) is marked `// WP22:` in `player.rs`.

From WP05 (docs/reports/WP05.md, "Seams"): `awardStat(Stats.blockMined[id])` is marked `// WP22:` where a player
breaks a block: `Tile.playerDestroy` in `block/mod.rs`, and the overrides in `ice.rs`, `leaf.rs` (twice) and
`top_snow.rs`.

From WP06 (docs/reports/WP06.md, "Seams"): the `itemUsed`, `itemCrafted` and `itemBroken` awards are marked `WP22:` in
`item/item_stack.rs` and `entity/player/player.rs`. The crafting and furnace result slots already award the
achievements they unlock, through ten achievement variants of `PlayerStat`.

WP22 can start before WP19 and WP17. Its three screens (`AchievementPopup`, `AchievementScreen`, `StatisticsScreen`)
need WP19's `Screen` and WP17's `Font`, so they are done after WP19's merge.

**Acceptance**
- ids and requirements match a JVM dump;
- stats files round-trip with the Java game's.

---

## WP23: Java's Math.sin and Math.cos

**Needs:** nothing. **Owns:** `crates/core/src/java_math.rs` (new), the re-export of its two functions from
`pc_core::java`, their parity test and its data, and `tools/java-ref/MathRef.java`.

HotSpot on x86-64 does not compute `Math.sin` and `Math.cos` with fdlibm, as `StrictMath` does. It uses stubs from
Intel's maths library (`src/hotspot/cpu/x86/stubGenerator_x86_64_sin.cpp` and `_cos.cpp` in OpenJDK). Over 2,000,000
inputs, Rust's `f64::sin` and `f64::cos` differ from them in 0.54% of cases, and fdlibm in 3.3% (PORTING.md, "Maths
functions"). The interpreter and the JIT use the same stubs and agree. Gameplay calls them with arbitrary angles: the
boat's motion and the player's thrown items (WP07), and big trees (WP09). A table cannot cover that.

**Delivers**
- `pc_core::java::sin` and `pc_core::java::cos`, bit-identical to JDK 25.0.1's `Math.sin` and `Math.cos` on x86-64
  for every double: NaN, infinities, signed zeros, subnormals, and huge arguments with their own reduction;
- ported statement by statement from the stubs of the JDK on this machine (25.0.1+8), in plain Rust that gives the
  same results on every platform;
- the licence: the stubs are GPL-2.0. The file keeps their copyright and licence notices, and README's "Legal"
  section names it.

**Acceptance**
- a parity test matches the JVM bit for bit over many millions of inputs, covering every range the stubs treat
  separately, without running Java;
- a benchmark against `f64::sin` and `f64::cos`.

---

## WP24: b1.7.3's light for exact runs

**Needs:** WP08. **Owns:** a new module in `pc_world::light` for b1.7.3's drain, the switch between it and the engine
in `Level::update_lights`, their tests, and additions to `tools/java-ref/LightRef.java`.

WP08's engine gives correct light where b1.7.3 left it stale (ARCHITECTURE.md): generated lava lights its cave,
borders join, boxes over 32,768 blocks are checked. That is the game's light. Exact runs compare world hashes with the
Java game (WP11, WP21), and stale light changes what they compare: monsters spawn in the dark by cave lava in b1.7.3,
crops and grass read light, and the light itself is saved. So exact runs need b1.7.3's own light.

**Delivers**
- b1.7.3's drain, ported statement by statement: `Level.updateLights` (up to 500 boxes a call, last in first out,
  with its recursion guard) and `LightUpdate.update` (the box, its 32,768-block limit, the rule for each place, and
  the requests it makes for neighbours). WP08 already ported the rule, the box and the queue: build on them;
- in exact runs, nothing else lights: no `light_chunk` for new chunks, no border joins, no tracking of raw sky writes.
  New chunks keep the light b1.7.3 gave them;
- `Level::update_lights` returns what Java's did (true while boxes are left), so callers can drain as Java's callers
  did: until empty on the server, once a frame on the Java client;
- where the Java game drains (its server, its client, its harness's `step` and `settle`), written down for WP11, WP13
  and WP21.

**Acceptance**
- the light parity stages of WP08 reproduce b1.7.3's own values, stale ones included (the dark lava: 18, 165 and 1859
  block values per stage), bit for bit;
- the big dig reproduces b1.7.3's light after each phase, its 74 places off the rule included;
- outside exact runs nothing changes: WP08's tests pass as they are.
