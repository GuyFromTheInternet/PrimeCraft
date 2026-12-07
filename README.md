# PrimeCraft (Rust)

PrimeCraft rewritten in Rust. PrimeCraft is a mod of Minecraft Beta 1.7.3: a new renderer with light and shadows, the
real night sky, wind and particles, the Konsent structure, Russian and a test harness. This is the same game on a new
engine:

- a server and a client in separate crates, with singleplayer running the server on its own thread;
- wgpu (Vulkan, DirectX 12 or Metal) in place of OpenGL;
- worlds generated bit for bit as b1.7.3 generates them, and saves that move between this and the Java game both ways.

It ships no Mojang textures, sounds or fonts. Missing textures are drawn from generated placeholders, and you can use
your own (`assets/pack/README.md`).

**Status:** the game starts its integrated server, joins it, and draws PrimeCraft's sky at the server's time: the sun,
the moon, the stars, the clouds. Terrain, entities and play are being ported in work packages
(`docs/WORK_PACKAGES.md`), and `docs/reports/` says what each finished package delivered.

## Running

Install Rust (stable), then:

```sh
cargo run --release                          # the game
cargo run --release -- --help                # its options: username, world, seed, window size, vsync...
cargo run --release -p primecraft-server     # a dedicated server
```

In the window, click to grab the mouse, press Escape to free it (or quit when it is free), and F11 to toggle
fullscreen.

## Layout

- `crates/`: the libraries, from `pc-core` (Java-exact numbers) up to `pc-client` and `pc-server`
  (`docs/ARCHITECTURE.md`).
- `apps/`: the two executables.
- `assets/`: shaders, language files and data. No Mojang assets.
- `tools/`: the port map generator, and the Java programs that produce the reference data for parity tests.
- `docs/`: architecture, porting rules, work packages, and the port map of all 722 Java files.

## Legal

Minecraft belongs to Mojang. PrimeCraft is not an official Minecraft product and is not approved by or associated
with Mojang or Microsoft.

`crates/core/src/java_math.rs`, the port of HotSpot's `Math.sin` and `Math.cos` (Intel's LIBM stubs in OpenJDK), is
derived from OpenJDK and licensed under GPL-2.0-only, as they are; its copyright and licence notices are at its top.
