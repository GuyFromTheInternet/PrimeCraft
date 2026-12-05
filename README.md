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
- **A new renderer, with light and weather to match:** the game draws everything with OpenGL 4.6 shaders, on LWJGL
  3.4.3.
  - **Light:** the sky lights the world from above, and the sun or the moon from its direction wherever the sky is open
    enough to see it, coloured by the time of day, the weather and the moon. Torches, fire and lava give warm light.
  - **Shadows:** the sun by day and the moon by night cast soft shadows. A tree's shadow lies long across the grass at
    sunrise and draws in through the morning, and a zombie's follows it about.
  - **Moving lights:** a torch, glowstone or a jack-o'-lantern held or dropped lights the world round it. So do
    anything on fire, a ghast's fireball, lit TNT, a creeper about to go off, a furnace minecart and lightning.
    Falling sand and gravel shade and light the blocks round them as a block would, all the way down.
  - **Glow and fog:** bright things glow (Options → Video Settings → Bloom), and fog is coloured by the sky behind
    it.
  - **Sky:** gold and pink at sunrise and sunset. The sun is a square with an even glow, and the moon goes through its
    phases. There are shooting stars, the aurora over cold lands, and a faint rainbow opposite the sun after rain.
  - **Clouds:** coloured by the time of day and lit from inside by lightning, with a lower, darker deck of storm cloud
    while it rains.
  - **Wind:** gusts sweep through the world, stronger in rain and strongest in storms. Rain slants in the wind and
    snow drifts in it. Snow falls flake by flake, bright where light catches it. Particles feel the wind where they
    are: slower near the ground, sheltered behind walls, hedges and hills, still in closed rooms and caves, and let in
    only through doors and windows facing it. Particles have weight: the air drags on each by its size and its weight,
    so leaf scraps, wool tufts, cobweb and powder snow flutter down and blow away, while chips of stone, wood or glass
    fall straight. Smoke and dust go with the air; flames stay on their torches.
  - **Particles that land:** they lie where they fall, held by friction, and slide on ice. Hard chips bounce off
    stone. The wind pins leaves against fences and hedges until it eases.
  - **Falling leaves:** leaves fall from trees, more in rain and storms. They tumble downwind, settle on the ground or
    float on water, then fade away.
  - **Particles:** they no longer blink out; puffs thin away, and drops and chips shrink away.
  - **Breaking blocks:** a block breaks into chips of what you can see of it, still the same flat squares. A whole block
    gives 64, as before; anything smaller gives as many as its surface is of a whole block's: a slab about 43, a flower
    6, a torch 3 or 4. Each chip comes from its own place on the block and shows the texture there. A grass block's top
    gives green chips, its sides earth with the green fringe, and its bottom plain earth; a TNT block gives pieces of its
    label. Stone bursts apart, earth crumbles and leaves fall apart, and chips of glowing blocks glow. Chips from blows
    fly out of the face where the crosshair is, and no chip vanishes in mid-air.
  - **Anisotropic filtering** up to 8×, and **VSync**, on by default (Options → Video Settings).
- **Every texture as its own file:** blocks, items, particles, GUI sprites, paintings and map icons are separate PNGs,
  at any resolution. To convert a texture pack made for the old sheets, run
  `java tools/TextureSplitter.java --pack old.zip new.zip`. A light source's texture can have an emission map beside
  it, such as `glowstone_e.png` for `glowstone.png`. Each pixel glows by its alpha times its brightest channel, so only
  the parts that shine by themselves light up and bloom: a torch's flame, not its stick. A texture without a map glows
  all over, and a pack's own texture never takes the game's map for the texture it replaces.
- **The real night sky:** every star of the Hipparcos Catalogue to magnitude 8, about 41,000, each where it really is
  with its real brightness and colour. The Milky Way, with its dust lanes, star clouds and nebulae, comes from ESO's
  photograph of the whole sky. Its faint glow and its grain of single stars are drawn in the same big sky pixels as the
  stars. Over 600 galaxies, star clusters and nebulae are drawn too, each from its own photograph at its true place
  and size: every Messier and Caldwell object, every one with a name, every one brighter than magnitude 10 and every
  big nebula, from the Magellanic Clouds and Andromeda to the Orion Nebula and the Pleiades. After dusk the zodiacal
  light leans up from where the sun set, and on moonless nights the faint airglow and the gegenschein show. The sky
  turns through a year of 96 days, and the moon washes its faint parts out.
  `java tools/DeepSky.java <sources dir> minecraft/src` makes the deep sky's data, then
  `java tools/SkyData.java <hip_main.tsv> <eso0932a.jpg> minecraft/src` the stars and the Milky Way, in
  `minecraft/src/sky/`; each tool lists its sources.
- **Light Pollution** (Options → Video Settings): from None, the darkest sky on Earth, to City Centre, on the Bortle
  scale. Each step brightens the sky as measured for that class, with warm light domes over towns beyond the horizon
  that spread round it as the class rises; the stars fainter than the eye could find there fade out, the Milky Way and
  the deep sky lose their faint parts first, clouds are lit orange from below, and the night is a little lighter.
- **Russian (Русский)**, chosen under Options → Language... and switchable while playing. It covers every string in
  the game, including text b1.7.3 had built into its code (death screen, pause menu, container titles, loading
  messages). Wherever an official Minecraft release has the same English text, its official Russian is used;
  the rest is translated from Beta's English. The font gains a Cyrillic page (`font/cyrillic.png`, with
  glyphs from Minecraft 26.1's font), so Russian can also be typed in chat, on signs and in world names. Another
  language is a `lang/<code>.lang` file plus a line in `lang/languages.txt`.
- **A test harness** built into the game: a headless client you script and screenshot. See
  [tools/harness/README.md](tools/harness/README.md).

## Install

PrimeCraft needs a graphics card and driver with OpenGL 4.6, on Windows or Linux. macOS is not supported: it stops at
OpenGL 4.1.

Download from [Releases](https://github.com/GuyFromTheInternet/PrimeCraft/releases):

- **Prism Launcher or MultiMC:** get `PrimeCraft-<version>-PrismLauncher-MultiMC.zip`. Choose Add Instance → Import
  and pick the zip, or paste its link. The launcher downloads vanilla b1.7.3 and LWJGL 3.4.3, then applies the mod.
  The game runs on Java 25. The instance asks for it (as Mojang's `java-runtime-epsilon`), so Prism Launcher can find
  or download it. MultiMC does not read that: choose a Java 25 in the instance's settings there.
- **Only the jar mod:** get `PrimeCraft-<version>.jar`, for other launchers. Copy its files into the b1.7.3 client
  jar and delete that jar's `META-INF`. Then start that jar with LWJGL 3.4.3 in place of LWJGL 2: lwjgl,
  lwjgl-glfw, lwjgl-opengl, lwjgl-openal and lwjgl-stb, each with its natives. Start it on Java 25 from
  `net.minecraft.client.Minecraft` rather than as an applet, with the same arguments. Give the JVM
  `--enable-native-access=ALL-UNNAMED --add-exports=java.base/jdk.internal.misc=ALL-UNNAMED`: LWJGL warns at start-up
  without them, and reaches memory through the slower `sun.misc.Unsafe`. A b1.7.3 instance in Prism
  Launcher or MultiMC with only the jar mod added still has LWJGL 2 and the applet, so the game cannot start there.
  Use the instance zip instead.

Only the client changes. The structure appears in singleplayer worlds, in chunks generated with the mod installed.

## Building from source

`minecraft/src` holds the client's decompiled source with PrimeCraft's changes. It was decompiled with
[RetroMCP for Beta_1.7.3_Accurate](https://github.com/GuyFromTheInternet/RetroMCP-Beta_1.7.3_Accurate)
v1.2.1-accurate.2. This repository does not include Mojang's jars and sounds, the libraries or the mappings;
RetroMCP downloads them.

1. Put `RetroMCP-Java-CLI.jar` from
   [v1.2.1-accurate.2](https://github.com/GuyFromTheInternet/RetroMCP-Beta_1.7.3_Accurate/releases/tag/v1.2.1-accurate.2)
   in an empty folder. Then run these with Java 17 or later (JDK 25 from step 3 on):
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
3. Switch the workspace to LWJGL 3.4.3 and Java 25 with `java tools/setup/Setup.java`. It downloads LWJGL from Maven
   Central into `libraries/` and changes `conf/version.json`, which RetroMCP builds against, to match. It also sets
   `source=25` in RetroMCP's `options.cfg`. Run it again after anything that rewrites `conf/`, such as RetroMCP's
   setup.
4. Compile with `java -jar RetroMCP-Java-CLI.jar recompile`, run by JDK 25: RetroMCP compiles with the Java that runs
   it.

To make a release, run `java tools/release/Release.java <version> --merge jars/minecraft.jar` from the workspace root.
It writes three files to `build/release/`:
- the jar mod;
- the Prism Launcher / MultiMC instance zip;
- `minecraft-merged.jar`, the vanilla jar with the mod applied.

Test the merged jar with `HARNESS_GAME_JAR=build/release/minecraft-merged.jar tools/harness/harness.sh run tools/harness/suites/*.txt`.

## Legal

Minecraft belongs to Mojang. PrimeCraft is not an official Minecraft product and is not approved by or associated
with Mojang or Microsoft. `minecraft/src` is Mojang's code, decompiled and changed.

The night sky is made from:

- **Milky Way:** "The Milky Way panorama" (eso0932a), credit ESO/S. Brunier, under
  [CC BY 4.0](https://creativecommons.org/licenses/by/4.0/). It was changed: turned into true galactic coordinates,
  scaled down, with the stars and Jupiter removed and the dark sky subtracted.
- **Stars:** The Hipparcos and Tycho Catalogues (ESA 1997), retrieved from VizieR (CDS, Strasbourg, France).
- **Galaxies, clusters and nebulae:** positions, sizes and names from [OpenNGC](https://github.com/mattiaverga/OpenNGC)
  by Mattia Verga, under [CC BY-SA 4.0](https://creativecommons.org/licenses/by-sa/4.0/); pictures cut from Axel
  Mellinger's Milky Way Panorama (PASP 121, 1180, 2009) through the hips2fits service of CDS, Strasbourg.

See `minecraft/src/sky/CREDITS.txt`, which is also in the jar.
