# Porting Java to Rust

How to turn a Java PrimeCraft class into Rust so that it behaves exactly the same. Read this before porting anything,
and keep to it: two hundred files ported two hundred ways would be impossible to check.

The Java sources:
- `D:\Downoloads\MinecraftMod\minecraft\src`: the client tree, PrimeCraft's code. This is the reference.
- `D:\Downoloads\MinecraftMod\minecraft_server\src`: the b1.7.3 server, untouched. It is the reference for what only
  the server does, and for how the server's copy of a shared class differs (its `Level`, its packet handlers).

## Modes

Every row of `docs/port-map.tsv` has a mode:

| mode | what it means |
|---|---|
| faithful | Port the logic statement by statement. The same inputs give the same outputs and the same random calls in the same order. Restructure only what Rust forces (ownership, nulls, inheritance). |
| split | One Java class goes to several places: its shared rules to pc-world, its drawing to pc-render, its server or client half to that crate. Each part is faithful. |
| redesign | New engine code that gives the same observable result: same world, same light, same packets at the same moments, same pixels. The Java class is the spec, not the template. |
| replace | Rust's standard library or a crate does the job (`IntHashMap` → `HashMap`, `Matrix4f` → glam). |
| drop | Not needed in Rust: Java, GL or Swing plumbing, downloads of Mojang's files. |

When a faithful port meets b1.7.3 behaviour that looks like a bug, **keep it** and say so in a comment. Players built
on those bugs: quasi-connectivity, the sand duplication, the light seams. If PrimeCraft's Java code already fixed
something, port the fix.

## Numbers

Most mismatches between a port and the Java come from here.

- **Types.** `int` → `i32`, `long` → `i64`, `float` → `f32`, `double` → `f64`, `short` → `i16`, `byte` → `i8`,
  `boolean` → `bool`, `char` → `u16` for arithmetic, `char` in text.
  - Block ids, data values and nibbles stored in arrays can be `u8` in storage.
  - The API keeps Java's `int` (see `pc_world::ids`).
- **Promotion.** Keep every literal's type and every promotion Java does.
  - In Java, `f * 0.5F` stays float, but `f * 0.5` is a double multiply: `(f as f64) * 0.5`.
  - `(float)(d * 2.0)` rounds once at the end.
  - Mixed int and float arithmetic converts the int first.
  - Write the casts out so the Rust does the same operations in the same precision.
- **Overflow.** Java wraps silently. Dev builds keep Rust's overflow checks on, so a panic there marks a place that
  needs `wrapping_add`, `wrapping_mul` and the like. Seeds, hashes and LCGs wrap by design, such as
  `x * 341873128712L + z * 132897987541L`. Never turn the checks off.
- **Shifts.**
  - `>>` on `int` and `long` is arithmetic, like Rust's on `i32` and `i64`.
  - `>>>` is `pc_core::java::ushr` (or `ushr_long`).
  - Java masks the shift count (`x << 33` is `x << 1` for an int). Rust panics in debug, so use `wrapping_shl`
    where the count can reach the width.
- **Division.** `/` and `%` truncate toward zero in both languages. Integer division by zero throws in Java and panics
  in Rust. Port the guard, not the panic.
- **Casts.**
  - Float to int saturates and NaN becomes 0, in both languages. `as` matches.
  - Narrowing an `int` to `byte` or `short` wraps, and `as i8` / `as i16` match.
  - Float to `byte` or `short` goes through `int` in Java: use `pc_core::java::{f2b, d2b, f2s, d2s}`.
- **Rounding.** `Math.round` is `pc_core::java::round_f32` / `round_f64` (half up, not half away from zero).
  `Math.floor(d)` is `d.floor()`. `(int)Math.floor(d)` is `d.floor() as i32`, and `pc_core::mth::floor_f64` does
  b1.7.3's `Mth.floor`.
- **Maths functions.**
  - `Mth.sin` and `Mth.cos` are the table in `pc_core::mth`: never `f32::sin`.
  - `Math.sqrt` is exact in both languages.
  - Rust's `sin`, `cos`, `tan`, `atan`, `atan2` and `exp` come from the platform's C library and differ from Java's
    in the last bit. Measured on this machine over 2,000,000 inputs each, against JDK 25: `atan2` differs in 17.8% of
    cases, `tan` in 4.4%, `atan` in 0.64%, and `sin`, `cos` and `exp` in 0.54%. Where those bits reach anything
    saved, compared or generated, such as entity motion, rotation or world generation, use `pc_core::java`:
    - `Math.atan2` and `Math.atan` are fdlibm's, the same as `StrictMath`: `pc_core::java::{atan2, atan}` (WP07).
    - `Math.sin` and `Math.cos` are not fdlibm's. HotSpot on x86-64 computes them with its own routine, which differs
      from fdlibm in 3.3% of cases. `pc_core::java::{sin, cos}` port that routine (WP23). The interpreter and the
      JIT agree. The reference is HotSpot on x86-64, as on this machine.
    - `Math.pow(x, 2.0)` equals `x * x` (checked over the same 2,000,000 inputs). In world code the only other
      exponent is `MusicTile`'s, for a sound's pitch.
    - When the inputs are a fixed set, a table of the JVM's results also works: WP03 did this for the Nether's 17
      cosines.
  - Elsewhere, such as a sky colour, a particle or an animation, Rust's own functions will do. Either way, the parity
    test is what tells you.
- **Strings.** `String.hashCode` is `pc_core::java::string_hash`. Java strings are UTF-16: where code indexes or
  measures them, as the font, chat and signs do, count UTF-16 units the way Java does.

## Randomness

- `java.util.Random` is `pc_core::JavaRandom`, bit for bit. Port every call in the same order, with the same bounds:
  `nextInt(n)` is `next_int_bounded(n)`, never `next_int() % n`. The order of random calls is part of the behaviour.
  A reordered call changes the world.
- Where Java seeds from the clock (`new Random()`, `Math.random()`), use `pc_core::randoms`. It follows the clock
  normally and gives reproducible seeds in exact mode (`--exact`, `PRIMECRAFT_EXACT`), for tests.
- A `Random` that Java shares between objects (a level's random, a static one) stays shared in Rust. Give it the same
  owner, not a copy.

## Collections

- `ArrayList` → `Vec`, arrays → arrays or `Vec`, `LinkedList` used as a queue → `VecDeque`.
- **Iteration order is behaviour.** Where Java iterates a `HashMap` or `HashSet` and the order shows, reproduce
  Java's order. Entities in a set, tile entities in a map and chunks in a map all count, because the order decides
  who moves first. Use an ordered structure that gives the same order, or port Java's hashing.
  Where order cannot show, as in a lookup, use the fast structure.
- `TreeSet` with a comparator → an ordered structure with the same ordering, ties included.

## Classes

### Inheritance

A Java class tree becomes a trait for what subclasses override, and structs for the data.

- **Overridable methods** go in a trait. A default method's body is the base class's body.
- **Super calls.** The base class's version of an overridden method is also a free function, `<class>_<method>`, which
  the trait's default calls. An override calls it where Java calls `super.method()`:

  ```rust
  pub trait EntityBehaviour {
      fn tick(&mut self, level: &mut Level) { entity_tick(self, level) }
  }
  /// Entity.tick.
  pub fn entity_tick<E: EntityBehaviour + ?Sized>(e: &mut E, level: &mut Level) { /* ... */ }

  impl EntityBehaviour for Zombie {
      fn tick(&mut self, level: &mut Level) {
          // Zombie.tick: burn in daylight, then super.tick()
          monster_tick(self, level);
      }
  }
  ```

  Calls inside a base function to other overridable methods go through the trait (`e.hurt(...)`), so they reach
  the subclass's version as Java's virtual calls do.
- **Fields** live in a struct per class. Each subclass struct embeds its parent's, and implements
  `Deref`/`DerefMut` to it, so `self.x` reads as it does in Java. Use this for the deep entity tree. Use plain
  composition wherever it reads better.
- **`instanceof`** becomes a trait method (`fn as_mob(&self) -> Option<&Mob>`) or a kind enum. Never a chain of
  `Any` downcasts in hot code.
- **Interfaces** become traits.

### Blocks and items

- Blocks and items are singletons, as in Java. Registries are built once at start and never change.
  - Blocks: `Tile.tiles[]` becomes `pc_world::block`'s registry.
  - Items: `Item.items[]` becomes `pc_world::item`'s registry.
- **Blocks hold no changing state.** Java's `Tile` stores its current shape in fields (`setShape`,
  `updateShape`), set by whoever asked last, which is why it needed `TileCopies` for threads. In Rust a block returns
  its shape. It does not store it. The renderer, collision and ray casts each ask for what they need. Any other
  mutable per-block state moves to whoever owns it (the level, the renderer).

### Entities

- Entities live in the level's arena and are addressed by `EntityId` (`pc_core::EntityId`, b1.7.3's entity id).
- A Java reference from one entity to another becomes an `EntityId` resolved when used: `riding`, `rider`, `target`,
  `owner` and the like. Never `Rc<RefCell<_>>`.
- To tick an entity, the level takes it out of the arena, ticks it with `&mut Level`, and puts it back. Code that
  looks up other entities therefore never sees the one ticking, as Java's code excludes `this`.

### Level

- `pc_world::level::Level` holds the state both sides share:
  - chunks, through a `ChunkSource`;
  - entities, tile entities, time, weather, the random, the dimension;
  - a listener for events.
- pc-server's `ServerLevel` and pc-client's `ClientLevel` own one.
- Gameplay code takes `&mut Level` wherever Java took a `Level`, and `&dyn LevelSource` (read-only blocks) wherever
  Java took a `LevelSource`.

### Other Java constructs

- **Statics.** A static that never changes after start is a `const`, a `static` or a `LazyLock`. A static that changes
  is state with an owner: move it to the level, the server or the client. Never a global `Mutex`. Statics are what
  would stop region threading. RESEARCH.md §3 lists the server's.
- **`null`** → `Option`. **Checked exceptions** (IO, parsing) → `Result`. **Runtime exceptions** that b1.7.3 catches
  and carries on from → handle them the same way. Bugs → panics.

## Names

- **Renames:**
  - `Tile` → `Block` throughout: `StoneTile` → `StoneBlock`, `TileEntity` → `BlockEntity`,
    `TileRenderer` → `BlockRenderer`, `TilePos` → `BlockPos`.
  - `ItemInstance` → `ItemStack`; `TileItem` → `BlockItem`.
  - Block classes without the suffix gain it: `Sapling` → `SaplingBlock`, `Bush` → `BushBlock`.
  - `Recipy` / `Recipies` → `Recipe` / `Recipes`.
  - The `rust` column of the port map is authoritative.
- **Methods and fields:** the Java name in snake_case (`getTile` → `get_tile`, `isSolidRender` → `is_solid_render`,
  `xOld` → `x_old`), so a search finds both sides. Do not improve names in faithful code. In redesigned code, name
  things for what they are.
- **Constants:** the Java name in SCREAMING_SNAKE_CASE (`Tile.rock.id` → `ids::block::ROCK`).
- **Parameters:** keep Java's order and its separate `x, y, z` ints. Do not bundle them into `BlockPos` in ported
  signatures: it makes the code harder to check against the Java, and buys nothing.

## Comments and style

- **Each module begins** with a line on what it is and its Java origin (`//! ... (Java: net.minecraft.world.level.tile.FireTile)`).
- **Doc comments** say what a thing is and does. Comments in code explain what is not obvious, above all the kept
  b1.7.3 quirks (`// b1.7.3 tests y < 0 here, not y <= 0: kept`).
- **No commented-out code, no "ported from" banners on every item, no TODOs** without a work package
  (`// WP05: ...`).
- **Plain English, short sentences,** as in the shell's code.
- **Formatting and lints.** Run `cargo fmt` (`rustfmt.toml`: max width 120). The workspace lints in `Cargo.toml`
  apply, and clippy runs clean: `cargo clippy --workspace --all-targets -- -D warnings`.
- **`unsafe`** only with a `// SAFETY:` comment, and only where a measurement showed it pays.

## Parity tests

Code that computes anything a player could tell apart is checked against the JVM. That covers generation, noise,
physics, AI decisions given the same random, crafting results, light, colours, packets' contents and the like.

1. **Write a reference program** in `tools/java-ref/`: one Java source file, ASCII only, that prints or writes what
   the Java code computes for chosen inputs. Use fixed seeds and enough cases to cover the branches.
2. **Run it on JDK 25** (`"C:/Program Files/Java/jdk-25/bin/java"`) with the Java game's compiled classes on the
   classpath: `-cp D:/Downoloads/MinecraftMod/minecraft/bin` (add `libraries/` jars only if the code touches them).
3. **Check the output in** under `crates/<crate>/tests/data/`. Gzip anything over 1 MB, and keep the total small.
   Write the regenerating command at the top of the test that reads it. Redirect to a `.new` file and rename it:
   a failed run must not leave a truncated reference.
4. **Tests never run Java.** They read the checked-in data, so `cargo test` works on any machine.

`crates/core/tests/java_parity.rs` and `tools/java-ref/JavaRef.java` are the model to follow.

Where the Java code needs a running game, as a level, a client or GL do, test at the level below. Feed the Java
function the same inputs a level would and capture what it returns. Do not try to start the Java game headless
unless there is no other way.

## The port map

`docs/port-map.tsv` lists every Java file. When you port one:

- set its `status` to `done`, or `started` if part of it is ported;
- put anything the next porter must know in `notes`;
- if the module or Rust name differs from the map, change the rule in `tools/portmap/gen.py` and run it again. It
  keeps status and notes.

Never delete rows.
