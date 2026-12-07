# pc-storage test data

Small files from the Java game's harness saves, and the output of the reference programs in `tools/java-ref/`. No
textures, sounds or fonts: only world data and numbers.

- `level.dat`: `harness-run/saves/af2/level.dat`, a world whose player has an inventory.
- `player.dat`: that player's compound, written by `LevelDataRef.java` with `NbtIo.writeCompressed` of an unnamed
  compound, as b1.7.3's server writes `players/<name>.dat`.
- `chunks/*.zlib`: single chunks as their region files store them (the bytes after the version byte), named
  `<world>_<chunk x>_<chunk z>.zlib`:
  - `af2_-10_-4`: from `harness-run/saves/af2/region/r.-1.-1.mcr`, with 5 entities;
  - `af2_2_-8`: from `harness-run/saves/af2/region/r.0.-1.mcr`, with 3 tile entities;
  - `fcworld_0_1`: from `harness-j25/saves/fcworld/region/r.0.0.mcr`, with 80 tile entities;
  - `harness-nether_-8_-8`: from `harness-j25/saves/harness/DIM-1/region/r.-1.-1.mcr`, the Nether;
  - `harness_0_0`: from `harness-j25/saves/harness/region/r.0.0.mcr`, with 21 entities.
- `level_data_ref.txt`: `tools/java-ref/LevelDataRef.java`'s output.
- `region_ref.txt`: `tools/java-ref/RegionRef.java`'s output.

Each program's header says how to run it again.

## WP10: worlds and reference output

Made by `tools/java-ref/StorageRef.java` from the Java game's classes, seed 42. Its header gives the commands.

- `worlds/mcregion`: a small McRegion world, as b1.7.3 saves it. It holds:
  - the overworld's chunks from -1 to 1, and the four populated Nether chunks;
  - a player with an inventory, in `level.dat` and in `players/Tester.dat`;
  - block entities of every kind but the piston, and entities of several kinds;
  - a map (`data/map_0.dat`) and its counter (`data/idcounts.dat`).
  The `session.lock` is left out: it holds the clock, and the tests make their own.
- `worlds/alpha`: the same seed in the old format (one gzipped file per chunk, storage version 0), for the conversion
  to McRegion.
- `java_dump_ref.txt`: `StorageRef dump` of `worlds/mcregion`, which is what the Java game reads from it: `level.dat`,
  the players, the map and the counters, and every chunk's arrays, entities and block entities.
- `rust_world_java_dump.txt`: `StorageRef dump` of the world that `java_world.rs` saves again through pc-storage. It
  equals `java_dump_ref.txt`, so the Java game reads the Rust-saved world as it reads its own.
- `convert_ref.txt`: `StorageRef convert` of `worlds/alpha`. It gives the progress steps, `level.dat` after the
  conversion, the files left, and every converted chunk's NBT as a length and a CRC-32.
