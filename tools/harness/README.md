# Test harness

A headless way to drive the game for testing. It is built into the game's own sources
(`minecraft/src/net/minecraft/client/harness`), so it runs the real game code: no window, a fresh flat world, and
commands from scripts or a local socket. It can:

- place, change and inspect any block;
- spawn any entity and change any of its NBT;
- move the player, press keys, click, use items and operate every screen;
- put a free camera at any position and angle;
- freeze time and step it tick by tick;
- check the state with assertions;
- save screenshots to look at or compare.

## Quick start

From the project root, in Git Bash or any POSIX shell:

```sh
tools/harness/harness.sh build                 # recompile after changing the sources (RetroMCP recompile)
tools/harness/harness.sh start                 # start the game in the background; ready in about 5 seconds
tools/harness/harness.sh cmd setblock ~2 ~ ~3 blockGold
tools/harness/harness.sh cmd spawn Pig ~-1 ~ ~3 as=pig
tools/harness/harness.sh cmd screenshot first  # saved as harness-run/screenshots/first.png
tools/harness/harness.sh cmd help              # every command, with its usage
tools/harness/harness.sh stop
```

To send several commands, feed them on standard input. Quote the heredoc delimiter (`<<'EOF'`) so the shell leaves
`$`, `~`, `{}` and `[]` alone:

```sh
tools/harness/harness.sh cmd - <<'EOF'
spawn Sheep ~2 ~ ~4 as=sheep frozen {Color:14b}
assert nbt $sheep Color 14b
camera orbit ~2 ~1 ~4 5 180 20
screenshot red-sheep
EOF
```

To run the suites, which start the game, run every script, write a report and exit:

```sh
tools/harness/harness.sh run tools/harness/suites/*.txt
tools/harness/harness.sh run my-test.txt -- --fail-fast --size 1280x720
```

## Launchers

| action | what it does |
| --- | --- |
| `run <script>... [-- <options>]` | Start the game, run the scripts in order, write `report.txt`, and exit with the result. |
| `start [<options>]` | Start the game in the background and return once it takes commands. Its output goes to `harness.log`. |
| `cmd <command words...>` | Send one command and print the reply. |
| `cmd -` | Send each line of standard input as a command. |
| `shell` | Type commands interactively. |
| `stop` | Quit the running game. It saves first. |
| `status` | Whether a game is running on the port. |
| `log` | The background game's output so far. |
| `build` | Recompile the game sources. |
| `help` | Usage, then the game's own options. |

Files go to `HARNESS_DIR`, which defaults to `harness-run` in the project root. The folder holds the saves,
`options.txt`, the log, and `screenshots/` (with `report.txt`). The port is `HARNESS_PORT`, default 25599. Set a
different port to run two games at once.

`HARNESS_GAME_JAR` runs a packaged client instead of the workspace build: give a jar path relative to the project
root, or an absolute one. Use it to test a release. `java tools/release/Release.java <version> --merge jars/minecraft.jar`
writes `build/release/minecraft-merged.jar`: vanilla b1.7.3 with the jar mod applied, the way Prism Launcher and
MultiMC apply it. Then run `HARNESS_GAME_JAR=build/release/minecraft-merged.jar tools/harness/harness.sh run tools/harness/suites/*.txt`.
The client side (`harness.sh cmd`) still runs from `minecraft/bin`.

- **`harness.sh`** is the launcher that has been tested.
- **`harness.ps1`** does the same for PowerShell, but it has not been run yet. It needs an execution policy that
  allows local scripts.
- **Raw Java** works without either launcher. Run these from the project root, with `;` between classpath entries on
  Windows and `:` elsewhere:

```sh
# the game
java -Djava.library.path=libraries/natives \
  -cp "minecraft/bin;minecraft/jars/deobfuscated.jar;libraries/org/lwjgl/lwjgl/lwjgl/2.9.0/lwjgl-2.9.0.jar;libraries/org/lwjgl/lwjgl/lwjgl_util/2.9.0/lwjgl_util-2.9.0.jar;libraries/net/java/jinput/jinput/2.0.5/jinput-2.0.5.jar;libraries/net/java/jutils/jutils/1.0.0/jutils-1.0.0.jar" \
  net.minecraft.client.harness.HarnessMain [options]
# a client: one command, a file of commands (--file), or commands on standard input
java -cp minecraft/bin net.minecraft.client.harness.HarnessClient [--port n] [--wait seconds] [command words...]
```

The game needs Java 8. The launchers use the bundled `libraries/runtime/jre-legacy` when it is there.

### Game options

```
--dir <path>          game directory: saves, options.txt, screenshots (default: harness-run)
--out <path>          where screenshots and reports go (default: <dir>/screenshots)
--port <n>            listen for commands on 127.0.0.1:<n>, 0 for none (default: 25599)
--script <file>       run a command script; may be given more than once
--keep-open           stay running after the scripts (default: exit with their result)
--fail-fast           stop a script at its first failed command
--size <w>x<h>        render size in pixels (default: 854x480)
--window <mode>       hidden (default; offscreen rendering, no window) or visible
--world <name>        world to create at startup (default: harness)
--seed <n>            world seed (default: 0)
--terrain <kind>      flat (default) or normal
--flat-layers <spec>  flat layers bottom-up, e.g. 1*7,59*1,3*3,1*2 (the default)
--keep-world          load the world if it exists instead of starting it fresh
--keep-options        keep options.txt from the last run (default: start from the game's defaults, so runs look alike)
--no-world            start at the title screen
--fps <n>             frame rate while idle (default: 60)
--timeout <seconds>   kill the game if it runs longer (default: none)
--user <name>         player name (default: Tester)
```

## Scripts

- Scripts have one command per line. Lines starting with `#` are comments, and blank lines are skipped.
- `include other.txt` inlines another script; the path is relative to the including script.
- Every line passes or fails, and the script fails if any line failed.
- A failing line does not stop the script unless `--fail-fast` is given.
- Begin each suite with `reset`. It returns the game to its startup state, so suites never depend on each other.

The suites in `suites/` are tests and examples at once:

| suite | covers |
| --- | --- |
| `smoke.txt` | basics, and that a still view gives the same picture twice |
| `blocks.txt` | colours by data, hollow fills, `raw` against normal placement, falling sand, water flow, a piston on a lever, chest and sign NBT, explosions, digging and the crack |
| `entities.txt` | NBT variants, riding, a dressed NPC, health and death, teleporting, motion, counting, every mob |
| `player.txt` | inventory and stacking, armour, health and food, walking, throwing, dropping |
| `gui.txt` | crafting in the inventory, a chest, editing a sign, menus, chat, death and respawn |
| `world.txt` | sky colour by time of day, weather, exact ticks with TNT, the Nether |
| `camera.txt` | free camera angles, field of view, third person, HUD, debug overlay, render size, crop and scale |

A run prints every command with its output. It then writes `report.txt` with one `PASS` or `FAIL` line per script, each
failure with its `file:line`, and `ALL PASSED` or `SOME FAILED`.

## Command syntax

**Tokens** are separated by spaces.
- `"quoted strings"` keep their spaces.
- `{...}` and `[...]` (SNBT) stay one token whatever is inside them.

**Coordinates** take numbers or `~` / `~n`, relative to the origin.
- The origin is the player's feet in a new world: `0 64 0` in the default flat world, where the grass top is y 63.
- `origin here` or `origin <x> <y> <z>` moves it.
- Block positions are whole numbers. Entity positions are exact, so `~0.5` is a block centre.

**Variables** are set with `set <name> <value>` and used as `$name`; `$$` is a literal `$`. Built in:
- `$world`: the world name.
- `$last`: the id of the last entity spawned.
- `$<var>`: set by `spawn ... as=<var>`.
- `$shot`: the last screenshot's path.
- `$px $py $pz`: the player's feet block.
- `$ox $oy $oz`: the origin.

**Entities** are referred to by id (`5` or `#5`), by `$var`, or as `@player`, `@camera` or `@target` (what the
crosshair is on).

**Directions**
- Yaw 0 faces south (+z), 90 west, 180 north and 270 east. Pitch 90 looks straight down.
- `tp` takes the feet position, while the player's NBT `Pos[1]` is eye height, 1.62 higher.

**Blocks and items** go by the game's internal names (`list blocks`, `list items`) or numeric ids, with an optional
`:data`.
- Where one name covers two ids, the lower id wins: `water` is 8 (flowing), `lava` is 10, `sign` is 63 (standing).
- Names that may surprise:

  | name | what it is |
  | --- | --- |
  | `cloth` | wool |
  | `wood` | planks |
  | `log` | logs |
  | `stonebrick` | cobblestone |
  | `notGate` | redstone torch |
  | `redstoneDust` | redstone wire |
  | `pistonBase` | piston |
  | `blockGold` | block of gold |
  | `emerald` | the diamond item (id 264) |

- Every block is also an item, under its block name.

## Commands

`help` lists them all and `help <command>` shows one in full. In outline:

| group | commands |
| --- | --- |
| general | `help`, `echo`, `set`, `vars`, `origin`, `wait <ticks>`, `waitframes`, `sleep <ms>`, `run <script>`, `reset`, `status`, `list <blocks\|items\|entities\|mobs\|paintings\|screens\|commands>`, `quit [code]` |
| world | `world [info \| new [name] [seed] [flat\|normal] [layers=] [keep] \| save \| dimension nether\|overworld]`, `time [set <ticks\|sunrise\|day\|noon\|sunset\|night\|midnight> \| add <ticks> \| freeze on\|off]`, `weather clear\|rain\|thunder`, `clouds on\|off`, `freeze on\|off`, `step [ticks]`, `spawning on\|off`, `difficulty`, `toasts on\|off` |
| blocks | `setblock <x y z> <block>[:data] [raw]`, `fill <x1 y1 z1> <x2 y2 z2> <block> [raw] [hollow]`, `setdata`, `block <x y z>` (everything about a block), `break`, `mine <x y z> [face] [ticks=] \| stop`, `use <x y z> [face]`, `hit`, `tiletick`, `update`, `tileentity <x y z> [{nbt}]`, `explode <x y z> [power] [fire]`, `structure konsent <x y z> [rot=] [seed=] \| find [<x z>] [regions=]` |
| entities | `spawn <type> <x y z> [yaw] [pitch] [{nbt}] [as=] [frozen] [despawn] [name=\|motive=\|dir=\|block=\|item=\|count=\|type=]`, `entity <ref> [info\|tp\|rotate\|lookat\|motion\|nbt\|health\|hurt\|kill\|remove\|fire\|ride\|dismount\|freeze\|unfreeze\|hold\|armor\|swing\|sneak]`, `entities`, `killall`, `interact <ref>`, `attack <ref>`, `gallery <mobs\|items\|blocks\|paintings> <x y z>` |
| player | `player`, `tp`, `look`, `lookat`, `give`, `hold`, `slot`, `inventory`, `clearinv`, `armor`, `health`, `gamemode`, `key <key> [down\|up\|tap <ticks>]`, `releasekeys`, `click left\|right`, `useitem`, `drop`, `swing`, `respawn` |
| camera and view | `camera [info \| player \| set \| lookat \| orbit \| move \| turn]`, `fov`, `thirdperson`, `hud`, `debug`, `resolution [w h]`, `option [name value]`, `target` |
| screens and gui | `screen [info [all] \| open <name> [x y z] \| close]`, `gui click\|release\|button\|slot\|key\|type`, `mouse <x> <y> \| off`, `say` |
| capture | `screenshot [name] [nohud] [nosettle] [crop=x,y,w,h] [scale=n] [frames=]`, `settle`, `compare <image> <reference> [tolerance=] [diff=]`, `pixel <x> <y> [image]` |
| checks | `assert block \| alive \| removed \| count \| pos \| health \| nbt \| tilenbt \| light \| screen \| holding \| slot \| target \| pixel \| image \| equals ...` |

**Screens** go by the names `screen open` takes.
- These are `inventory`, `chat`, `pause`, `options`, `video`, `controls`, `achievements`, `stats`, `death`, `sleep`,
  `title`, `selectworld`, `createworld` and `multiplayer`.
- Block screens are `crafting`, `chest`, `furnace`, `dispenser` and `sign`, each followed by `<x y z>`.
- `assert screen` accepts the same names, and the game's class names.

**Slots**
- In the inventory screen: 0 is the crafting result, 1–4 the crafting grid, 5–8 armour, 9–35 the main inventory and
  36–44 the hotbar.
- In a single chest: 0–26 are the chest, 27–53 the inventory and 54–62 the hotbar.
- `gui slot` takes these menu indices. `assert slot` and `slot` take player inventory indices: 0–8 is the hotbar.

**Images** in `compare`, `pixel` and `assert image|pixel` are named by a screenshot name in the output folder, a path,
`@last` (the last screenshot) or `@frame` (the frame just drawn).

## Socket protocol

The game listens on `127.0.0.1:<port>` only. Send one command per line in UTF-8. The reply is any number of output
lines, streamed as the command runs, then one terminator:

- `<<< ok`
- `<<< fail: <why>`: a check did not hold.
- `<<< error: <why>`: the command could not run, for example from bad usage or an exception.

Commands from every connection go into one queue and run on the game thread between frames, one at a time. A command
that takes time (`wait`, `step`, `mine`, `screenshot` and the like) holds its connection until it is done.

`HarnessClient` exits with 0 when every command succeeded, 1 when one failed or errored, and 2 when no game was
listening. `--wait <seconds>` keeps retrying the connection that long.

The game exits with:
- 0: every script passed;
- 1: something failed;
- 2: the game crashed;
- 3: `--timeout` ran out;
- 64: bad options.

`quit <code>` exits with any code.

## What to expect in pictures

### Every run starts the same

- The game's default options, unless `--keep-options`, with sound off.
- A fresh flat world with seed 0.
- Noon, held still, and clear weather, with clouds drawn. `clouds off` hides them, so they cannot cover anything
  built up through their height (y 108); `reset` draws them again.
- Normal difficulty. Peaceful would delete hostile mobs as soon as they are spawned.
- No natural mob spawning and no achievement pop-ups.
- The default skin. The harness never goes online: no skin download, no session check, no background downloads.

### Time and movement

- **Time of day is held by default.** The sun, sky and daylight stay put, while the world clock that block ticks,
  growth and redstone run on keeps going. `time freeze off` lets the day pass.
- **`freeze on` holds the whole world still:** entities and their AI, block ticks, fluids, fire, particles, clouds,
  rain and animated textures.
- **`step <n>` runs exactly n ticks.**
- **Frozen frames are identical:** two pictures of a frozen world match pixel for pixel. `smoke.txt` checks this.

### Screenshots

- **`screenshot` waits for a complete view.** It holds the world still while lighting finishes and every chunk in view
  is built, so the picture shows the moment it was asked for.
- **It also skips the view's easing:** the fog brightness, the vignette and the held-item swap.
- **`nosettle`** takes the next frame as it is.
- **Each new world starts its clouds in the same place.**

### Never pixel-identical between runs

These come from the game's own randomness. Compare them with a tolerance, or freeze before they happen:

- water, lava and fire textures;
- mob wandering;
- particles;
- the exact shape of an explosion.

### `raw` placement

`raw` means no reaction at all. The neighbours are not told, and neither are the old and new blocks themselves. So a
torch in mid-air stays, sand does not fall until something next to it changes, and a furnace keeps the facing given.
Block entities are still made, so a raw chest can hold items.

### Digging

`mine` digs the block it is given, whether or not the player is looking at it. Its crack is drawn on that block, from
the player's view and from the free camera alike. The selection outline still marks what the player looks at, and only
in the player's own view.

### Free camera

A free camera shows the player's body. Effects that belong to the player's own eyes are not drawn from it: the hand,
the pumpkin and portal overlays, and the portal wobble.

### Behaviour of b1.7.3 itself, not of the harness

- F1 (`hud off`) also hides name tags.
- `fov` zooms the first-person hand along with the view, as being under water does.
- Particles are entities, so entity ids jump.
- Apples do not stack.
- The sun moves north to south: it rises in the north.
- The death screen says `Score: &e0` because the original code has that typo.
- jinput's "Failed to acquire device" warnings at startup are harmless.

## How it hooks into the game

`minecraft/src/net/minecraft/client/harness/` holds the harness itself.

| file | role |
| --- | --- |
| `HarnessMain` | startup: hidden frame, options, game |
| `HarnessConfig` | the options |
| `TestHarness` | state, and the hooks the game calls |
| `RenderTarget` | the offscreen framebuffer |
| `HarnessServer`, `HarnessClient` | the socket |
| `ScriptRunner`, `ScriptPending` | scripts |
| `Args` | the command-line parser |
| `CommandRegistry`, `HarnessCommand`, `Reply` | how commands are registered, run and answered |
| one `*Commands` file per group | the commands |
| `Registries` | the name tables |
| `Snbt` | NBT text |
| `Images` | PNG, compare and crop |
| `HarnessCamera` | the free camera entity |

The game's own classes have small hooks, each doing nothing when `Minecraft.harness` is null, as it is in normal play:

| file | hooks |
| --- | --- |
| `Minecraft` | the `harness` field and its frame, tick, startup and shutdown hooks; world freezing; harness digging; the hidden window counted as focused; no session check or background downloader; a flat overworld kept on return from the Nether |
| `GameRenderer` | field-of-view override; virtual mouse; the hand and the portal wobble only from the player's own eyes; rain held while frozen; `settleView()`; the crack drawn on the block being dug |
| `Gui` | pumpkin and portal overlays only in the player's own view; `settleVignette()` |
| `ItemInHandRenderer` | `settle()` |
| `LevelRenderer` | counting and rebuilding chunks in view; `resetCloudDrift()`; `renderHit` takes any camera entity |
| `Level` | `fixedDayTime` and `updateSkyDarken()` (the held time of day); `setTileAndDataRaw()`; `getPendingLightUpdates()`; `setThunderLevel()` |
| `LevelChunk` | `setTileAndData(..., react)`, which the normal method calls with `true` |
| `EntityTile` | `createTileEntity()` |
| `Entity` | `setSneaking()`; fall distance |
| `Mob` | `persistent`, so spawned mobs do not despawn |
| `EntityIO` | the list of entity ids |
| `CompoundTag`, `ListTag` | `get`, `remove`, `getElementType` |
| `ChatScreen` | `getMessage()` |
| `LocalPlayer` | no skin download under the harness |
| `FlatDimension`, `FlatLevelSource` (new) | flat worlds |
