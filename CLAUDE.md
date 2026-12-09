# PrimeCraft in Rust

This repository rewrites PrimeCraft in Rust. PrimeCraft is the user's mod of Minecraft Beta 1.7.3: an OpenGL 4.6
renderer, light and shadows, the real night sky, wind and particles, the Konsent structure, Russian, split textures
and a test harness. The Java version is the reference. The goal is the same game, rebuilt as a fast engine with a
clean server/client split.

Read these before changing anything:

- `docs/ARCHITECTURE.md`: the crates, the split, the threads, rendering, assets.
- `docs/PORTING.md`: how Java becomes Rust here (numbers, randomness, classes, names, parity tests).
- `docs/WORK_PACKAGES.md`: the packages, who owns what, and what "done" means.
- `docs/port-map.tsv`: every Java file, with the crate, module, Rust name, mode and package it goes to.

## Where things are

- **Java reference, client tree:** `D:\Downoloads\MinecraftMod\minecraft\src`. This is PrimeCraft's code, with GLSL
  in `shaders/` and language files in `lang/`.
- **Java reference, server tree:** `D:\Downoloads\MinecraftMod\minecraft_server\src`, the untouched b1.7.3 server.
- **The Java game's compiled classes:** `D:\Downoloads\MinecraftMod\minecraft\bin`. Run them with JDK 25 at
  `C:\Program Files\Java\jdk-25\bin\java.exe`. The `java` on the PATH is 17 and cannot load them.
- **Optimisation research:** `D:\Downoloads\MinecraftMod\reference\opt\RESEARCH.md`, cited in the docs as
  RESEARCH.md. The reference implementations it discusses are next to it.
- **The Java harness and its suites:** `D:\Downoloads\MinecraftMod\tools\harness`.

**The Java project is read-only.**
- Never edit, build or recompile anything under `D:\Downoloads\MinecraftMod`. RetroMCP's recompile rewrites
  `minecraft/bin`.
- Write reference programs in this repository's `tools/java-ref/` and run them against `minecraft/bin`.

## Commands

```sh
cargo build                                   # the game (debug, opt-level 1); --workspace builds everything
cargo run -- --help                           # the game's flags
cargo run -- --offscreen frame.png --seconds 1   # start, join the integrated server, draw one frame to a PNG
cargo run -p primecraft-server                # the dedicated server; type `stop` to stop it
cargo test --workspace
cargo clippy --workspace --all-targets -- -D warnings
cargo fmt --all
python tools/portmap/gen.py                   # regenerate docs/port-map.tsv after changing a rule (keeps status/notes)
```

The machine has an NVIDIA RTX 3070 Laptop GPU, and wgpu draws with Vulkan. Offscreen rendering works without a
window, so screenshots can be taken and looked at.

## Rules

1. **No Mojang assets in this repository.**
   - No textures, sounds or fonts from Minecraft go into this repository, its tests, its test data or its builds.
   - Nothing downloads them.
   - Missing textures are generated placeholders (`pc_assets::placeholder`), and missing sounds are silence.
   - Allowed: PrimeCraft's own data (the GLSL, and the sky data with its credits) and the language files.

   **To compare pictures with the Java game, use the original textures where they are.** Run with
   `PRIMECRAFT_REFERENCE_TEXTURES=D:/Downoloads/MinecraftMod`. The game then reads b1.7.3's and PrimeCraft's
   textures straight from the Java project (`minecraft/bin`, `minecraft/jars/deobfuscated.jar`;
   `pc_assets::reference`), so both games draw with the same pixels. This is temporary and local:
   - never copy those files into this repository;
   - never commit them, or screenshots made with them;
   - every test must pass without them;
   - it stays until the user has compared the port's pictures with the Java game themselves and says to remove it.
     No package removes it.
2. **Gameplay is faithful.** Same seed, same world. Same inputs and same random numbers, same results. Port statement
   by statement (PORTING.md), keep b1.7.3's quirks, and prove it with parity tests against the JVM. Redesign only what
   the port map marks `redesign` or `replace`, and then match the observable result.
3. **Stay in your package.** Touch only the modules your work package owns (WORK_PACKAGES.md). Keep any change to
   shared code small and additive, and report it.
4. **Keep the crate graph.** No upward dependencies. pc-client never depends on pc-server. pc-server never depends on
   rendering, windows, assets or audio. New third-party crates go in the workspace's `Cargo.toml` with a line saying
   why.
5. **Update the port map** as files are ported (`status` and `notes` columns).
6. **Before you finish:** `cargo test --workspace`, clippy with `-D warnings` and `cargo fmt --all` all pass, and the
   game still draws a frame offscreen.
7. **Git.**
   - Commit on your own branch, in steps that each build. Message style: `WP03: port PerlinNoise with parity test`.
   - Never `git push --force` or `--force-with-lease`.
   - Never rewrite `main`.
   - Push only when asked.
   - `gitsteak` handles authentication (see the user's global instructions). Never put tokens in commands.
8. **Performance claims come with measurements.**

## Comparing with the Java game

Check what the port draws against the Java PrimeCraft drawing the same scene, side by side.

1. **The Rust frame.** Render it offscreen with the reference textures:

   ```sh
   PRIMECRAFT_REFERENCE_TEXTURES=D:/Downoloads/MinecraftMod cargo run -- --offscreen target/compare/rust.png ...
   ```

2. **The Java frame.** Take it with the Java harness, with its files outside the Java project and on a port of your
   own (25600 plus your package's number):

   ```sh
   HARNESS_DIR="$PWD/target/java-harness" HARNESS_PORT=25604 HARNESS_JAVA="C:/Program Files/Java/jdk-25/bin/java.exe" \
     D:/Downoloads/MinecraftMod/tools/harness/harness.sh run target/compare/scene.txt -- --seed 42 --size 854x480
   ```

   - `D:\Downoloads\MinecraftMod\tools\harness\README.md` lists the commands: camera, time, blocks, entities,
     screenshots.
   - Never run `harness.sh build`: it recompiles the Java project.
3. **Compare.** Look at both images (the Read tool shows PNGs), or diff them with a script. Report what differs and
   why.

Keep these pictures under `target/` or a scratch folder, never in git.

**The same world on both sides.** In a normal run each game picks its spawn with the level's random, which b1.7.3
seeds from the clock, and trees and plants at chunk borders depend on the order the chunks were made. So two normal
runs of one seed differ in places. For the same world, run both games in exact mode, and take both pictures of the
world held still:
- **Rust:** add `--exact`, and `--time T` to hold the sky at the time of day T (the harness's `time set T`). After
  `--seconds`, an offscreen run holds its world still for the picture, as the harness's `freeze on` holds the Java one
  (`Client::hold_for_picture`): no more ticks, the animated textures and the clouds where a new game has them, and no
  particles. It logs where the player stands ("the picture: the player's feet at x y z, yaw ..., pitch ..."). An
  exact run makes its chunks on the server's tick thread, so give them time to arrive: about `--seconds 30` (at 15,
  some trees far off were still missing).
- **Java:** `minecraft/bin` is older than PrimeCraft's exact switch (`util.Randoms`, `-Dprimecraft.exact=true`).
  `tools/java-ref/compare/build-java.sh` builds the client from `minecraft/src` into this repository's
  `target/java-build`, and nothing under the Java project changes. The patches beside the script go into copies of the
  files they change: `particles-clear.patch` gives the harness its `particles clear`. Run the harness from that build:

  ```sh
  M=D:/Downoloads/MinecraftMod; P=D:/Downoloads/PrimeCraft
  tools/java-ref/compare/build-java.sh
  HARNESS_GAME_JAR="$P/target/java-build/classes;$M/minecraft/src;$M/minecraft/bin;$M/minecraft/jars/deobfuscated.jar" \
    HARNESS_JAVA_OPTS=-Dprimecraft.exact=true HARNESS_DIR="$P/target/java-harness" HARNESS_PORT=25604 \
    HARNESS_JAVA="C:/Program Files/Java/jdk-25/bin/java.exe" \
    $M/tools/harness/harness.sh run target/compare/scene.txt -- --seed 42 --terrain normal --size 854x480
  ```

  The paths in `HARNESS_GAME_JAR` must be Windows paths (`D:/...`). Java skips Git Bash's `/d/...` without a word and
  runs the old classes in `minecraft/bin`; `world info` then shows a spawn other than the Rust one.
- **The Java scene** holds its world as the Rust run holds its own, with the player where the Rust log put it:

  ```
  time set 6000
  tp -3.5 66 -58.5 0 0
  wait 60
  freeze on
  particles clear
  screenshot java
  ```

- **To see a value inside a shader,** write it into the colour, 24 bits a pixel. A changed copy of a Java shader under
  `target/java-build/classes/shaders/` comes first on the classpath and is used in place of the original; delete it
  afterwards. The Rust game reads `assets/shaders` when it starts. Take such pictures without the HUD, because its
  vignette darkens the whole frame: `screenshot NAME nohud` in Java, and in Rust a build whose `Options::hide_gui`
  starts true.

**Compare to one level, not to the bit.** The port draws with wgpu's conventions, not OpenGL's (ARCHITECTURE.md,
Rendering): pixels count from the top left, depth runs from 0 to 1. So the frame's dither falls on other pixels than
the Java's, and the GPU rounds a little differently here and there. Seed 42 this way, with `--seconds 30 --time 6000`
and the scene above, every pixel but three is within one level of the Java's. The three lie on the edges of a cloud, a
grass blade and the arm. About 232,000 pixels are one level off. With the dither counted from the bottom left, as
OpenGL counted it, only 182 differ, so the rest are the dither. The night scene (`--time 18000`, `time set 18000`)
gives the same: three pixels beyond one level, at the same places.

## Style

- **Prose:** plain English, short sentences, in comments and docs alike. Say what a thing is and does. Explain what
  is not obvious, especially a b1.7.3 quirk kept on purpose.
- **Modules:** each begins with a `//!` line on what it is and its Java origin.
- **Leave out:** commented-out code, "ported from" banners and TODOs without a work package.
- **Errors:** libraries use `thiserror`, binaries `anyhow`. Logging and profiling go through `tracing`.
