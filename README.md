# PrimeCraft

A mod for Minecraft Beta 1.7.3 that adds:

- **ЖК «Консент» in world generation:** a replica of the abandoned, unfinished 13-storey block of flats in Perovo,
  Moscow. It was measured from street panoramas: cream brick with thin red bands, PVC windows, blue scaffolding, torn
  construction netting, a debris chute and a hoist. Each 512 × 512 region of a new world has a 50% chance of one, on
  dry, low, nearly flat ground.
- **Five new blocks**, used by the structure and without recipes:

  | Id | Block |
  |---|---|
  | 97 | Cream brick (data 1 adds the red band) |
  | 98 | Scaffold tube |
  | 99 | Construction netting |
  | 100 | PVC window |
  | 101 | Scaffold boards |
- **Every texture as its own file:** blocks, items, particles, GUI sprites, paintings and map icons are separate PNGs,
  at any resolution. To convert a texture pack made for the old sheets, run
  `java tools/TextureSplitter.java --pack old.zip new.zip`.
- **A test harness** built into the game: a headless client you script and screenshot. See
  [tools/harness/README.md](tools/harness/README.md).

## Install

Download from [Releases](https://github.com/GuyFromTheInternet/PrimeCraft/releases):

- **Prism Launcher or MultiMC:** get `PrimeCraft-<version>-PrismLauncher-MultiMC.zip`. Choose Add Instance → Import
  and pick the zip, or paste its link. The launcher downloads vanilla b1.7.3 and applies the mod. The game runs on
  Java 8.
- **Only the jar mod:** get `PrimeCraft-<version>.jar`.
  - In a b1.7.3 instance in Prism Launcher or MultiMC, use Edit → Version → Add to Minecraft.jar.
  - In other launchers, copy its files into the b1.7.3 client jar and delete that jar's `META-INF`.

Only the client changes. The structure appears in singleplayer worlds, in chunks generated with the mod installed.

## Building from source

`minecraft/src` holds the client's decompiled source with PrimeCraft's changes. It was decompiled with
[RetroMCP for Beta_1.7.3_Accurate](https://github.com/GuyFromTheInternet/RetroMCP-Beta_1.7.3_Accurate)
v1.2.1-accurate.2. This repository does not include Mojang's jars and sounds, the libraries or the mappings;
RetroMCP downloads them.

1. Put `RetroMCP-Java-CLI.jar` from
   [v1.2.1-accurate.2](https://github.com/GuyFromTheInternet/RetroMCP-Beta_1.7.3_Accurate/releases/tag/v1.2.1-accurate.2)
   in an empty folder. Then run these with Java 17:
   ```sh
   java -jar RetroMCP-Java-CLI.jar setup b1.7.3
   java -jar RetroMCP-Java-CLI.jar decompile client
   ```
2. In the same folder, replace the decompiled sources with this repository:
   ```sh
   git init -b main
   git remote add origin https://github.com/GuyFromTheInternet/PrimeCraft.git
   git fetch origin
   git reset --hard origin/main
   ```
3. Compile with `java -jar RetroMCP-Java-CLI.jar recompile`.

To make a release, run `java tools/release/Release.java <version> --merge jars/minecraft.jar` from the workspace root.
It writes three files to `build/release/`:
- the jar mod;
- the Prism Launcher / MultiMC instance zip;
- `minecraft-merged.jar`, the vanilla jar with the mod applied.

Test the merged jar with `HARNESS_GAME_JAR=build/release/minecraft-merged.jar tools/harness/harness.sh run tools/harness/suites/*.txt`.

## Legal

Minecraft belongs to Mojang. PrimeCraft is not an official Minecraft product and is not approved by or associated
with Mojang or Microsoft. `minecraft/src` is Mojang's code, decompiled and changed.
