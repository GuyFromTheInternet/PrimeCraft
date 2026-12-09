# Architecture

PrimeCraft in Rust is the same game as the Java PrimeCraft: Minecraft Beta 1.7.3 with PrimeCraft's renderer, light,
sky, weather, Konsent structure, Russian and test harness. The engine underneath is new.

- **The same game.** The same seed gives the same world, block for block. Blocks, items, mobs, physics, damage,
  crafting, redstone and the interface behave as they do in the Java PrimeCraft, and the numbers match. Saves move
  between the two both ways.
- **A new engine.** A server and a client in separate crates, with singleplayer running the server in-process. Work
  spread over cores where b1.7.3 did everything on one thread. wgpu in place of OpenGL. No garbage collector.

The Java PrimeCraft is the reference for every behaviour: `D:\Downoloads\MinecraftMod\minecraft\src` (client, with
PrimeCraft's changes) and `D:\Downoloads\MinecraftMod\minecraft_server\src` (the untouched b1.7.3 server).
`docs/port-map.tsv` says where each of its 722 Java files goes, and `docs/PORTING.md` says how to port one.

## Crates

```text
pc-core        Java-exact numbers and randomness, Mth, directions, positions, AABB/Vec3
 ├─ pc-nbt       NBT: level.dat, players, chunks, SNBT
 ├─ pc-world     the game's rules, shared by both sides: blocks, items, entities, chunks, level core, biomes,
 │   │           dimensions, noise, light, pathfinding, inventories, stats, language
 │   ├─ pc-worldgen  generation, bit-exact to b1.7.3, plus the Konsent (server only)
 │   ├─ pc-storage   McRegion saves, level.dat, players, maps; IO off the tick thread
 │   └─ pc-protocol  packets and links: in-memory for singleplayer, TCP for multiplayer
 │       ├─ pc-server   the authoritative game: levels, chunk pipeline, ticking, tracking, sessions
 │       └─ pc-client   the frame loop, input, screens, the client's level, the local player, particles
 ├─ pc-platform  the window, keyboard and mouse (winit)
 ├─ pc-assets    the asset folder: shaders, language files, sky data, textures, placeholders
 ├─ pc-render    everything drawn, on wgpu (depends on pc-world and pc-assets)
 └─ pc-audio     sound: the files of the sound folder, or silence
pc-harness     the test harness: scripted client and server, assertions, screenshots

apps/primecraft          the game: pc-client plus an integrated pc-server
apps/primecraft-server   the dedicated server
```

Rules for the graph:

- **No upward edges.** A crate depends only on crates above it in the list in `Cargo.toml`.
- **pc-client never depends on pc-server.** The executable passes the client a `ServerLauncher` that starts one. This
  keeps the two sides honest: the client can know only what the protocol tells it.
- **pc-server never depends on pc-render, pc-platform, pc-assets or pc-audio.** A dedicated server has no GPU,
  window or sound.
- **pc-world knows nothing of drawing, files or threads.** Its code takes a level and returns results. Where Java
  mixed drawing into game classes (`Tile.getTexture`, `Entity.getShadowRadius`), the data the renderer needs stays in
  pc-world as plain data, and the drawing goes to pc-render.

## Server and client

The server owns the truth. Clients see only what it sends them.

- **Singleplayer** runs `pc_server::MinecraftServer` on its own thread in the game's process
  (`pc_server::start_integrated`). The client joins it through an in-memory `Link`: packets cross as Rust values over
  channels, with no encoding, and chunk data crosses as shared, immutable snapshots.
- **Multiplayer** runs the same server alone (`primecraft-server`), and the same packets cross over TCP (WP12).
- **The protocol is PrimeCraft's own** (`pc-protocol`), not b1.7.3's protocol 14. b1.7.3's 53 packets are the
  reference for what state has to cross and when, not for how it is encoded. A Java b1.7.3 client cannot join.

b1.7.3 ran singleplayer on the client thread, with no server. Here singleplayer is multiplayer in one process, like
Minecraft since 1.3. **Wherever b1.7.3 singleplayer and multiplayer behaved differently, singleplayer here behaves as
b1.7.3 singleplayer did.** That covers the pause menu pausing the world, no spawn protection, no movement checks,
sleeping, the player's own inventory, the effects screen's control of time and weather, and the rest. The integrated
server knows it is one and does what singleplayer did. Each work package lists the differences it found in its area.

The client predicts only what b1.7.3's multiplayer client predicted: its own player's movement, which it sends to the
server, as b1.7.3 did. Everything else it draws comes from the server, interpolated between ticks the way b1.7.3's
multiplayer client interpolates.

**The game's folder** holds the worlds (`saves/`), the stats (`stats/`), the options and the player's pack. It is
`run/` in the folder the game is started from: `cargo run` in the project folder keeps everything in the project's
`run/`, which git ignores (`pc_client::game_dir`). The user wanted the game's files inside the project, not in a
per-user folder such as Java's `.minecraft` under `APPDATA`; they also never mix with the Java game's.
`--game-dir` chooses another folder, as the harness's `setWorkingDirectory` did. The client gives the integrated
server its world folder, `run/saves/<world>`. An `--offscreen` run keeps no files unless `--game-dir` is given, so
smoke runs never share a world or fill the player's folder.

## Threads

**The game's process**

- **Main thread:** the winit event loop. Each frame it reads input, runs the client's ticks that are due (20 a
  second, as b1.7.3's `Timer` measures them), and draws at the partial tick (`pc_client::Client::frame`).
- **Integrated server:** the tick loop, 20 ticks a second.
- **Worker pools (rayon):** terrain noise, section meshing, initial light, chunk compression.
- **Storage IO thread:** reads and writes region files.
- **Sound:** the "Sound" thread decodes and feeds music and records (b1.7.3's streaming thread), and the device's
  callback mixes. The resource download thread fetches the sounds the sound folder lacks, at start (b1.7.3's
  `BackgroundDownloader`).

**The dedicated server:** the tick loop, a console thread, network threads and the same worker pools.

**The tick loop** (`pc_server::server`) sleeps until the next tick is due, on a monotonic clock, instead of b1.7.3's
waking every millisecond on the wall clock. When it falls more than 2 s behind, it skips ahead, as b1.7.3 did. Time
and keep-alive packets go out every 20 ticks.

**Region threading** (RESEARCH.md S1, Folia's model) is not built yet. Code is written so that it can be added:
- no global mutable state;
- per-level random, entity ids from atomics;
- every list a level owns lives in the level.

## The world

- **Chunks** are 16 × 128 × 16, as in b1.7.3, stored as eight 16³ sections. Empty sections take no memory. Blocks,
  data, sky light and block light keep b1.7.3's byte and nibble layouts inside each section. Saving converts to and
  from b1.7.3's chunk NBT without loss.
- **Loaded chunks** are found through `ChunkMap`, an open-addressing map on packed positions with a last-hit cache.
  It fixes the hash collision that cost the Java game 30–47 % of its game-thread time (RESEARCH.md §2, E1).
- **Light** comes from a breadth-first engine in the style of Starlight (WP08, E2). It gives the same light as b1.7.3
  wherever b1.7.3's light was correct, and correct light where b1.7.3 left it stale. Exact runs keep b1.7.3's own
  light, stale places and all, from a port of b1.7.3's drain (WP24), so that their world hashes match the Java game's.
- **Scheduled ticks** run from a wheel, in the order b1.7.3's `TreeSet` gives (E3).
- **Random ticks** use a fast path that picks the same blocks with the same random numbers (E4).
- **The chunk pipeline** (E6):
  - terrain, initial light, loading and compression run on workers;
  - population runs on the level's owner, in b1.7.3's order;
  - the tick thread never waits for disk or generation.
- **Saving** runs off the tick thread: the level hands over snapshots (E7).
- **Entities** live in an arena per level, addressed by `EntityId`. An entity is taken out of the arena to tick with
  the level borrowed mutably, then put back. Entities refer to each other by id, never by reference.

`reference/opt/RESEARCH.md` in the Java project (local only) has the measurements and research behind each of these.
§6 lists the E and S items.

## Rendering

pc-render draws with wgpu: Vulkan on Windows and Linux, DirectX 12 as a fallback, Metal on macOS. The Java renderer
needed OpenGL 4.6, so it never ran on a Mac; this one can.

- **The look is the Java PrimeCraft's.** Its GLSL (`minecraft/src/shaders`) is the reference for each WGSL shader in
  `assets/shaders`, uniform for uniform. Compare a WGSL port against the GLSL it came from, never against memory of
  Minecraft.
- **Pipelines replace the state machine.** `RenderSystem`'s switches and matrix stacks do not carry over. Each kind
  of draw has its own pipeline, made once and cached by the state it needs. What changes per draw goes in uniforms or
  push data.
- **wgpu's conventions, not OpenGL's.** The ported code keeps OpenGL's calls (`translate`, `rotate`, `ortho`,
  `perspective`, multiplying on the right), but the math is plain glam and the results are wgpu's:
  - projections take depth from 0 at the near plane to 1 at the far one, so the shaders pass positions on as they are;
  - pixel positions count from the top left;
  - the shadow map's v runs down it, as its rows do;
  - rotations are worked out in f64 and rounded to f32 once.

  So pictures match the Java game's to rounding, not to the bit: a pixel here and there is a level off where the GPU
  rounds a little differently, and the composite's dither, counted from the top left, falls on other pixels.
- **No geometry shaders.** WGSL has none. Lines that `core_lines.gsh` expanded become instanced quads expanded in the
  vertex shader.
- **Shader sources** go through pc-assets' preprocessor (`#include`, `#ifdef`, `#define`), so one file makes several
  programs. Values that vary are WGSL `override` constants. Compile errors name the original file and line.
- **The surface is not sRGB.** Colours are written as they are, as the GL renderer wrote them, so a frame looks the
  same.
- **Terrain:**
  - meshed on workers from read-only snapshots of the chunks around a section;
  - uploaded with `queue.write_buffer` into a buffer arena;
  - drawn with as few calls as the device allows (multi-draw-indirect where supported).
- **Headless:** `OffscreenTarget` draws without a window, for the harness, screenshots and tests.
- **Frame order** follows the Java renderer:
  1. shadow maps;
  2. the scene into the scene target: sky, terrain, entities, particles, weather, the hand;
  3. bloom;
  4. composite to the surface;
  5. the interface on top.

## Assets

`assets/` holds what PrimeCraft ships:
- WGSL shaders;
- language files;
- the night sky's data, which is PrimeCraft's own, made from CC-licensed catalogues and photographs (credited in
  `assets/sky/CREDITS.txt` once WP15 copies it in);
- `resources/`: the files the Java game read from its class path, laid out as it had them: the textures, the font's
  character lists, the splashes and the achievement map. b1.7.3's come from `minecraft/jars/deobfuscated.jar`,
  PrimeCraft's (the split textures, the Cyrillic font page) from `minecraft/bin`, so both games draw with the same
  pixels;
- `sounds/`: the sounds, records and music, laid out as the Java game's `resources` folder (`sound/`, `newsound/`,
  `streaming/`, `music/`, `newmusic/`), byte for byte the files b1.7.3's launcher put there.

Files are found like this:

- **Textures** are named by their path in the Java game's resources:
  - `textures/blocks/stone` for PrimeCraft's split textures;
  - `mob/pig` and `font/default` for b1.7.3's own.

  Each texture is looked for in turn (`pc_assets::Assets::texture`):
  1. the selected texture pack, a zip in the game folder's `texturepacks/`;
  2. `resources/` in the asset folder;
  3. a placeholder generated from the name, so a missing texture never stops the game.
- **The font** is the font texture if there is one. Otherwise it is a built-in placeholder with the same metrics
  (WP19).
- **Sounds** are the files in `sounds/`, or in the folder `PRIMECRAFT_SOUNDS` names (WP20). A game in a window starts
  the resource download thread (`pc_audio::BackgroundDownloader`), as b1.7.3 did. It reads Mojang's `pre-1.6` asset
  index, the listing of the resource bucket b1.7.3 fetched from, which is gone. It downloads what the folder lacks,
  effects first, and the game plays each file as it arrives. Without a network, the game uses the files already in the
  folder.

## Optimisation

The aim is a game that runs far better than the Java one on the same machine, with nothing a player can tell apart
except the speed.

- **Measure first.** Claims of a speed-up come with numbers from the harness benches or `tracing` spans. Build with
  `cargo build --profile profiling` for full symbols at release speed.
- **No allocation in hot loops:** per block, per entity, per vertex. Reuse buffers. Keep hot data in flat arrays.
- **Parallel where order does not matter:** terrain noise, meshing, compression, initial light. **Serial where it
  does:** population, entity ticks, block updates, all of which b1.7.3 ordered and players can see.
- **Rewrite what b1.7.3 did badly, keep what it did.** The light engine, chunk maps, tick scheduling, the entity
  tracker, networking and saving are new. What they produce is b1.7.3's.

## Decisions still open

These are the user's to make. Until they do, the game does what b1.7.3 did (numbers from RESEARCH.md §7).

- **D3:** Alternate Current redstone (a different, deterministic update order).
- **D4:** per-player mob caps on the server.
- **D5:** chunk unloading in singleplayer.
- **D6:** server view and simulation distances, and chunk send rates.

D7 (the protocol) is decided: PrimeCraft's own.
