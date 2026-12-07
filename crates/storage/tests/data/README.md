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
