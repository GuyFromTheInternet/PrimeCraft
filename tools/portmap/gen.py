#!/usr/bin/env python3
"""Writes docs/port-map.tsv: every Java source file of PrimeCraft, and where it goes in this workspace.

    python tools/portmap/gen.py [JAVA_ROOT]        (JAVA_ROOT defaults to D:/Downoloads/MinecraftMod)

It reads the client tree (minecraft/src, PrimeCraft's code) and the files that only the server tree has
(minecraft_server/src, the untouched b1.7.3 server). A file both trees have is listed once, from the client tree; the
server's copy is still worth reading for what the server does differently.

Columns:
  java    the file, from JAVA_ROOT
  lines   its length, to size the work
  crate   the crate it goes to ('-' when dropped)
  module  the Rust module it goes to
  rust    the Rust name (Tile -> Block and the other renames of docs/PORTING.md)
  mode    faithful | split | redesign | replace | drop (docs/PORTING.md says what each means)
  wp      the work package that ports it (docs/WORK_PACKAGES.md)
  status  todo | started | done | dropped (hand-edited as work lands)
  notes   anything a porter must know (hand-edited too)

The crate/module/rust/mode/wp columns come from the RULES below: change a rule and run this again, never edit those
columns by hand. Running again keeps each row's status and notes (and its module and rust name, once the row is done,
so a module that moved during the port is not moved back).
"""

import csv
import os
import re
import sys

ROOT = sys.argv[1] if len(sys.argv) > 1 else "D:/Downoloads/MinecraftMod"
OUT = os.path.join(os.path.dirname(os.path.abspath(__file__)), "..", "..", "docs", "port-map.tsv")
COLUMNS = ["java", "lines", "crate", "module", "rust", "mode", "wp", "status", "notes"]

# Class renames, applied after the general Tile -> Block / TileEntity -> BlockEntity rename. A key that is a path in
# the tree renames that one file (two Java classes of one name in different packages).
RENAMES = {
    "net/minecraft/world/ContainerListener": "SimpleContainerListener",
    "ItemInstance": "ItemStack",
    "Sapling": "SaplingBlock",
    "Bush": "BushBlock",
    "Sponge": "SpongeBlock",
    "TallGrass": "TallGrassBlock",
    "DeadBush": "DeadBushBlock",
    "Mushroom": "MushroomBlock",
    "PistonPieceEntity": "PistonPieceBlockEntity",
    "Recipy": "Recipe",
    "ShapedRecipy": "ShapedRecipe",
    "ShapelessRecipy": "ShapelessRecipe",
    "FoodRecipies": "FoodRecipes",
    "OreRecipies": "OreRecipes",
    "StructureRecipies": "StructureRecipes",
    "ToolRecipies": "ToolRecipes",
    "WeaponRecipies": "WeaponRecipes",
    "EntityIO": "EntityIo",
    "SaltedMD5": "SaltedMd5",
    "GeneralStat": "StatKind::General",
    "ItemStat": "StatKind::Item",
    "AABB": "Aabb",
    "Snbt": "Snbt",
}


def rust_name(java, rel=None):
    name = java.replace("TileEntity", "BlockEntity").replace("Tile", "Block")
    return RENAMES.get(rel, RENAMES.get(java, RENAMES.get(name, name)))


def snake(name):
    s = re.sub(r"([a-z0-9])([A-Z])", r"\1_\2", name)
    s = re.sub(r"([A-Z]+)([A-Z][a-z])", r"\1_\2", s)
    return s.lower()


def module_for(base, rust, strip=None):
    """base::snake(rust), dropping a suffix the module already says (block::stone for StoneBlock)."""
    if strip:
        if rust == strip:
            return base
        if rust.endswith(strip):
            rust = rust[: -len(strip)]
    return f"{base}::{snake(rust)}"


# (path regex, crate, module base, suffix to strip, mode, wp, note). The first match wins. Paths are relative to the
# tree's src and have no .java. A module base of "=" puts the class in the base module itself (one module for several
# Java classes); "!" followed by a module path puts it exactly there.
RULES = [
    # --- done in the shell (WP00) ---
    (r"util/Mth", "pc-core", "!pc_core::mth", None, "faithful", "WP00", ""),
    (r"util/SmoothFloat", "pc-core", "!pc_core::mth", None, "faithful", "WP00", ""),
    (r"util/Randoms", "pc-core", "!pc_core::randoms", None, "faithful", "WP00", ""),
    (r"net/minecraft/(Direction|Facing)", "pc-core", "!pc_core::direction", None, "faithful", "WP00", ""),
    (r"net/minecraft/Pos", "pc-core", "!pc_core::pos", None, "faithful", "WP00", ""),
    (r"net/minecraft/world/level/(TilePos|ChunkPos)", "pc-core", "!pc_core::pos", None, "faithful", "WP00", ""),
    (r"net/minecraft/world/phys/\w+", "pc-core", "pc_core::phys", None, "faithful", "WP00", ""),
    (r"net/minecraft/client/Timer", "pc-client", "!pc_client::timer", None, "faithful", "WP00", ""),
    (r"net/minecraft/client/platform/\w+", "pc-platform", "pc_platform", None, "redesign", "WP00",
     "winit in place of GLFW; key codes keep GLFW's numbers"),

    # --- dropped or replaced by Rust's own ---
    (r"argo/.*", "-", "-", None, "drop", "WP22",
     "a JSON library; the stats files are read by pc_client::stats::json, a port of the part they need"),
    (r"net/minecraft/isom/\w+", "-", "-", None, "drop", "-", "the isometric preview applet, not part of the game"),
    (r"util/(IntHashMap|LongHashMap)", "-", "-", None, "replace", "WP02",
     "std HashMap with a fast hasher, or pc_world::chunk::ChunkMap for chunks"),
    (r"net/minecraft/client/BackgroundDownloader", "pc-audio", "!pc_audio::background_downloader", None, "redesign",
     "WP20", "the resource bucket is gone: lists Mojang's pre-1.6 asset index instead, in the bucket's key order, and "
     "fetches only the five folders the game plays; files land under a temporary name and are renamed once whole; "
     "the game thread takes them from a channel (Client::add_downloaded_sounds); loadAll without a listing"),
    (r"net/minecraft/client/(StopGameException|MemoryTracker|CrashInfoPanel)", "-", "-", None,
     "drop", "-", "Java or GL plumbing with no Rust counterpart"),
    (r"net/minecraft/client/renderer/(HttpTexture|HttpTextureProcessor|MobSkinTextureProcessor)", "-", "-", None,
     "drop", "-", "downloaded skins and capes from Mojang's servers"),
    (r"net/minecraft/client/renderer/terrain/TileCopies", "-", "-", None, "drop", "WP14",
     "per-thread block copies: Rust blocks keep no drawing state, so threads share them"),
    (r"net/minecraft/world/entity/Creature", "-", "-", None, "drop", "WP07",
     "the server decompile's name for PathfinderMob"),
    (r"net/minecraft/server/(MemoryUseComponent|ServerWindow)", "-", "-", None, "drop", "-", "the server's Swing GUI"),
    (r"net/minecraft/server/(LogAreaHandler|LogFormatter|ServerLogger)", "primecraft-server", "!primecraft_server::log",
     None, "replace", "WP11", "tracing, with server.log written by a tracing layer"),
    (r"net/minecraft/server/TickListener", "-", "-", None, "replace", "WP11", "the server loop's own hooks"),
    (r"net/minecraft/client/renderer/gpu/(Matrix4f|MatrixStack)", "pc-render", "!pc_render::gpu::matrix", None,
     "replace", "WP04", "glam; the stack is a Vec<Mat4>"),
    (r"net/minecraft/client/renderer/gpu/RenderSystem", "pc-render", "!pc_render::gpu::pipelines", None, "replace",
     "WP04", "GL state machine -> a cache of wgpu pipelines keyed by the state each draw needs"),
    (r"net/minecraft/network/packet/(Packet|PacketListener)", "pc-protocol", "!pc_protocol::packet", None, "replace",
     "WP12", "packets are enums; a listener is a match"),

    # --- NBT and files ---
    (r"com/mojang/nbt/NbtIo", "pc-nbt", "!pc_nbt::io", None, "faithful", "WP01", "bytes exactly b1.7.3's"),
    (r"com/mojang/nbt/CompoundTag", "pc-nbt", "!pc_nbt::compound", None, "redesign", "WP01",
     "bytes exactly b1.7.3's; Java's HashMap order"),
    (r"com/mojang/nbt/\w+", "pc-nbt", "!pc_nbt::tag", None, "redesign", "WP01", "one Tag enum; bytes exactly b1.7.3's"),
    (r"net/minecraft/client/harness/Snbt", "pc-nbt", "!pc_nbt::snbt", None, "faithful", "WP01",
     "the harness's NBT text, parsed and printed as the Java harness does"),
    (r"net/minecraft/world/level/storage/(RegionFile|RegionFiles)", "pc-storage", "pc_storage::region", None,
     "faithful", "WP01", "byte-compatible region files"),
    (r"net/minecraft/world/level/storage/LevelData", "pc-storage", "!pc_storage::level_data", None, "faithful", "WP01",
     ""),
    (r"net/minecraft/world/level/storage/(MapSavedData)", "pc-world", "!pc_world::item::map_data", None, "faithful",
     "WP06", ""),
    (r"net/minecraft/world/level/storage/SavedData", "pc-world", "!pc_world::saved_data", None, "faithful", "WP10", ""),
    (r"net/minecraft/world/level/storage/\w+", "pc-storage", "pc_storage", None, "redesign", "WP10",
     "same files on disk; IO off the tick thread"),
    (r"net/minecraft/world/level/chunk/storage/\w+", "pc-storage", "pc_storage::chunk", None, "redesign", "WP10",
     "same chunk NBT; IO off the tick thread"),
    (r"net/minecraft/world/level/chunk/ChunkTileFixer", "pc-storage", "!pc_storage::chunk::block_fixer", None,
     "faithful", "WP10", "drops ids no block has, on load"),
    (r"net/minecraft/world/level/LevelConflictException", "pc-storage", "!pc_storage", None, "replace", "WP10",
     "an error variant (session.lock taken by another game)"),

    # --- world core (WP02) ---
    (r"net/minecraft/SharedConstants", "pc-world", "!pc_world::shared_constants", None, "faithful", "WP19",
     "the font's characters come with the font (WP19)"),
    (r"net/minecraft/world/level/material/\w+", "pc-world", "pc_world::material", "Material", "faithful", "WP02", ""),
    (r"net/minecraft/world/level/tile/entity/\w+", "pc-world", "pc_world::block_entity", "BlockEntity", "faithful",
     "WP05", ""),
    (r"net/minecraft/world/level/tile/Tile", "pc-world", "!pc_world::block", None, "split", "WP02",
     "the Block trait, BlockProps and the registry (WP02); per-block behaviour arrives with WP05"),
    (r"net/minecraft/world/level/tile/\w+", "pc-world", "pc_world::block", "Block", "split", "WP02+WP05",
     "WP02: construction, shape, textures, properties; WP05: behaviour (ticks, use, neighbours, redstone)"),
    (r"net/minecraft/world/item/crafting/\w+", "pc-world", "pc_world::item::crafting", None, "faithful", "WP06",
     "recipe order matters: the first match wins, as in b1.7.3"),
    (r"net/minecraft/world/item/(Item|ItemInstance)", "pc-world", "pc_world::item", None, "split", "WP02",
     "WP02: Item trait, ItemProps, registry, ItemStack; WP06: behaviour"),
    (r"net/minecraft/world/item/\w+", "pc-world", "pc_world::item", "Item", "split", "WP02+WP06",
     "WP02: construction and properties; WP06: behaviour (use, useOn, hurtEnemy, mineBlock)"),
    (r"net/minecraft/world/level/chunk/(ChunkMap|ChunkSource|DataLayer|EmptyLevelChunk|LevelChunk)", "pc-world",
     "pc_world::chunk", None, "redesign", "WP02", "16x16x16 sections; same contents and same rules"),
    (r"net/minecraft/world/level/chunk/(ChunkCache|ServerChunkCache)", "pc-server", "!pc_server::chunk_cache", None,
     "redesign", "WP11", "one chunk cache for singleplayer and the dedicated server, with the async pipeline"),
    (r"net/minecraft/world/level/(Level|LevelSource)", "pc-world", "pc_world::level", None, "split", "WP02",
     "shared core here (WP02); ticking a whole level is pc-server's (WP11), the client's copy pc-client's (WP13)"),
    (r"net/minecraft/world/level/LevelListener", "pc-world", "!pc_world::level::level_listener", None, "redesign",
     "WP11", "events out of the level: packets on the server, mesh rebuilds on the client"),
    (r"net/minecraft/world/level/(LightLayer|LightUpdate)", "pc-world", "pc_world::light", None, "redesign", "WP08",
     "BFS light engine (RESEARCH.md 5.3); same light wherever b1.7.3's was correct"),
    (r"net/minecraft/world/level/TickNextTickData", "pc-world", "!pc_world::level::tick_wheel", None, "redesign",
     "WP11", "scheduled ticks in a wheel (RESEARCH.md 5.4); same order as b1.7.3's TreeSet"),
    (r"net/minecraft/world/level/(Explosion|MobSpawner|PortalForcer)", "pc-world", "pc_world::level", None,
     "faithful", "WP11", ""),
    (r"net/minecraft/world/level/Region", "pc-world", "!pc_world::level::region", None, "redesign", "WP14",
     "a read-only snapshot of a few chunks, for meshing off the game thread"),
    (r"net/minecraft/world/level/(FoliageColor|GrassColor|WaterColor)", "pc-world", "!pc_world::level::colormap", None,
     "faithful", "WP14", "in pc-world, where the level and the section copies read the colours; pc_render::colormap "
     "loads the pictures (placeholders unless the user's pack has them)"),
    (r"net/minecraft/world/level/LightColor", "pc-world", "!pc_world::light::light_color", None, "faithful",
     "WP02+WP14", "in pc-world, as Level, Entity and LiquidTile use it: WP02 has pack, FULL_BRIGHT and "
     "takesNeighbourLight; WP14 adds the rest to the same file"),
    (r"net/minecraft/world/(CompoundContainer|Container|ContainerListener|SimpleContainer)", "pc-world",
     "pc_world::inventory", None, "faithful", "WP06", ""),
    (r"net/minecraft/world/inventory/\w+", "pc-world", "pc_world::inventory", None, "faithful", "WP06", ""),

    # --- terrain generation (WP03) and population (WP09) ---
    (r"net/minecraft/world/level/levelgen/synth/Synth", "-", "-", None, "drop", "WP03",
     "an empty abstract base class; the noise types share no code"),
    (r"net/minecraft/world/level/levelgen/synth/\w+", "pc-world", "pc_world::synth", None, "faithful", "WP03",
     "bit-exact"),
    (r"net/minecraft/world/level/biome/(Flat|Forest|Hell|Rainforest|Sky|Swamp|Taiga)Biome", "pc-world",
     "!pc_world::biome", None, "faithful", "WP03", "folded into Biome: one struct, one static per biome"),
    (r"net/minecraft/world/level/dimension/(Normal|Hell|Sky)Dimension", "pc-world", "!pc_world::dimension", None,
     "faithful", "WP03", "folded into Dimension: a DimensionKind variant picks the overrides"),
    (r"net/minecraft/world/level/biome/\w+", "pc-world", "pc_world::biome", "Biome", "faithful", "WP03",
     "bit-exact biome source; mob lists name entities by their save id until WP07"),
    (r"net/minecraft/world/level/dimension/\w+", "pc-world", "pc_world::dimension", "Dimension", "faithful", "WP03",
     ""),
    (r"net/minecraft/world/level/levelgen/(LargeFeature|LargeCaveFeature|LargeHellCaveFeature)", "pc-worldgen",
     "pc_worldgen::cave", None, "faithful", "WP03", "bit-exact"),
    (r"net/minecraft/world/level/levelgen/\w+", "pc-worldgen", "pc_worldgen", None, "split", "WP03+WP09",
     "WP03: terrain (prepareHeights, buildSurfaces, caves), bit-exact; WP09: postProcess (population)"),
    (r"net/minecraft/world/level/levelgen/feature/\w+", "pc-worldgen", "pc_worldgen::feature", "Feature", "faithful",
     "WP09", "bit-exact, in b1.7.3's order"),
    (r"net/minecraft/world/level/levelgen/structure/\w+", "pc-worldgen", "pc_worldgen::structure", None, "faithful",
     "WP09", "PrimeCraft's Konsent"),

    # --- entities (WP07) ---
    (r"net/minecraft/world/entity/player/Inventory", "pc-world", "!pc_world::entity::player::inventory", None,
     "faithful", "WP06", ""),
    (r"net/minecraft/world/entity/(animal|item|monster|player|projectile)/\w+", "pc-world", "pc_world::entity::\\1",
     None, "faithful", "WP07", ""),
    (r"net/minecraft/world/entity/\w+", "pc-world", "pc_world::entity", None, "faithful", "WP07", ""),
    (r"net/minecraft/world/level/pathfinder/\w+", "pc-world", "pc_world::pathfinder", None, "faithful", "WP07", ""),

    # --- stats (WP22) ---
    (r"net/minecraft/stats/(PlayerStats|StatsSyncher|SaltedMD5)", "pc-client", "pc_client::stats", None, "faithful",
     "WP22", "stats files stay compatible"),
    (r"net/minecraft/stats/(GeneralStat|ItemStat)", "pc-world", "!pc_world::stats::stat", None, "faithful", "WP22",
     ""),
    (r"net/minecraft/stats/DescriptionFormatter", "pc-world", "!pc_world::stats::achievement", None, "faithful",
     "WP22", ""),
    (r"net/minecraft/stats/\w+", "pc-world", "pc_world::stats", None, "faithful", "WP22", ""),

    # --- language (WP19) ---
    (r"net/minecraft/(client/)?locale/\w+", "pc-world", "pc_world::locale", None, "faithful", "WP19",
     "the server names items too, so the language is shared"),

    # --- protocol (WP12) ---
    (r"net/minecraft/network/Connection", "pc-protocol", "!pc_protocol::tcp", None, "redesign", "WP12",
     "framed, encoded packets over TCP; writes flushed at the end of each tick"),
    (r"net/minecraft/network/packet/\w+", "pc-protocol", "!pc_protocol::packet", None, "redesign", "WP12",
     "the state it carries crosses in PrimeCraft's own packet; not b1.7.3's wire format"),

    # --- server (WP11, WP12) ---
    (r"net/minecraft/server/(ConnectionAcceptor|PendingConnection)", "pc-server", "pc_server::net", None, "redesign",
     "WP12", ""),
    (r"net/minecraft/server/MinecraftServer", "pc-server", "!pc_server::server", None, "split", "WP11",
     "the shell has the tick loop; levels, saving and players come with WP11"),
    (r"net/minecraft/server/(EntityViewMap|ViewedEntity)", "pc-server", "!pc_server::tracker", None, "redesign", "WP11",
     "player-grid tracker (RESEARCH.md 5.7); same packets at the same moments"),
    (r"net/minecraft/server/PlayerNameList", "pc-server", "!pc_server::server_players", None, "faithful", "WP11", ""),
    (r"net/minecraft/server/LinkedServerLevel", "pc-server", "!pc_server::server", None, "faithful", "WP11", ""),
    (r"net/minecraft/server/(PlayerViewMap)", "pc-server", "!pc_server::player_view_map", None, "redesign", "WP11", ""),
    (r"net/minecraft/server/(ServerLevelChunkCache)", "pc-server", "!pc_server::chunk_cache", None, "redesign", "WP11",
     "async chunk pipeline (RESEARCH.md 5.2)"),
    (r"net/minecraft/server/(CommandIssuer|QueuedCommand|ServerCommandHandler)", "pc-server", "pc_server::command",
     None, "faithful", "WP11", ""),
    (r"net/minecraft/server/\w+", "pc-server", "pc_server", None, "faithful", "WP11", ""),

    # --- client (WP13) ---
    (r"net/minecraft/client/Minecraft", "pc-client", "!pc_client::game", None, "split", "WP13+WP19",
     "the shell has the frame loop; play arrives with WP13, screens and options with WP19"),
    (r"net/minecraft/client/(MouseHandler|User)", "pc-client", "pc_client", None, "faithful", "WP13", ""),
    (r"net/minecraft/client/gamemode/\w+", "pc-client", "pc_client::gamemode", None, "split", "WP13",
     "the client always plays against a server: SurvivalMode's rules move to pc_server::ServerGameMode"),
    (r"net/minecraft/client/multiplayer/(ConnectScreen|DisconnectedScreen|ReceivingLevelScreen)", "pc-client",
     "pc_client::gui", None, "faithful", "WP19", ""),
    (r"net/minecraft/client/multiplayer/MultiPlayerLevel", "pc-client", "!pc_client::level", None, "split", "WP13",
     "the client's copy of the level, on pc_world::level"),
    (r"net/minecraft/client/multiplayer/MultiPlayerChunkCache", "pc-client", "!pc_client::level::chunk_cache", None,
     "faithful", "WP13", ""),
    (r"net/minecraft/client/multiplayer/MultiPlayerGameMode", "pc-client", "!pc_client::gamemode", None, "faithful",
     "WP13", ""),
    (r"net/minecraft/client/multiplayer/MultiplayerLocalPlayer", "pc-client", "!pc_client::player::local_player", None,
     "faithful", "WP13", "merged into LocalPlayer: every client is a multiplayer client"),
    (r"net/minecraft/client/multiplayer/ClientConnection", "pc-client", "!pc_client::connection", None, "faithful",
     "WP13", "what each packet does to the client, from b1.7.3's handlers"),
    (r"net/minecraft/client/player/\w+", "pc-client", "pc_client::player", None, "faithful", "WP13", ""),

    # --- interface (WP19) and stats screens (WP22) ---
    (r"net/minecraft/client/gui/(StatisticsScreen|AchievementScreen|AchievementPopup)", "pc-client", "pc_client::gui",
     None, "faithful", "WP22", ""),
    (r"net/minecraft/client/gui/inventory/\w+", "pc-client", "pc_client::gui::inventory", None, "faithful", "WP19",
     ""),
    (r"net/minecraft/client/gui/Font", "pc-render", "!pc_render::font", None, "faithful", "WP17",
     "in pc-render, as name tags, signs, maps and item counts draw text; same metrics and layout; glyphs from the "
     "user's font texture or a built-in placeholder"),
    (r"net/minecraft/client/gui/\w+", "pc-client", "pc_client::gui", None, "faithful", "WP19", ""),
    (r"net/minecraft/client/title/\w+", "pc-client", "pc_client::gui", None, "faithful", "WP19", ""),
    (r"net/minecraft/client/(GuiMessage|ProgressRenderer)", "pc-client", "pc_client::gui", None, "faithful", "WP19",
     ""),
    (r"net/minecraft/client/(Options|KeyMapping)", "pc-client", "pc_client::options", None, "faithful", "WP19",
     "options.txt stays compatible"),
    (r"net/minecraft/client/(Screenshot|CrashReport)", "pc-client", "pc_client", None, "redesign", "WP19", ""),
    (r"net/minecraft/client/skins/TexturePackSelectScreen", "pc-client", "!pc_client::gui::texture_pack_select_screen",
     None, "faithful", "WP19", ""),
    (r"net/minecraft/client/skins/\w+", "pc-assets", "pc_assets::texture_pack", None, "redesign", "WP19",
     "the default pack is generated placeholders, never Mojang's textures"),

    # --- particles and weather (WP18) ---
    (r"net/minecraft/client/particle/ParticleSprites", "pc-render", "!pc_render::particle::particle_sprites", None,
     "faithful", "WP18", "in pc-render, as Textures and the fishing line's renderer use it"),
    (r"net/minecraft/client/particle/\w+", "pc-client", "pc_client::particle", "Particle", "faithful", "WP18",
     "simulation here; drawing in pc_render::particle"),
    (r"net/minecraft/client/renderer/(Wind)", "pc-render", "!pc_render::weather::wind", None, "faithful", "WP18",
     "in pc-render, as Atmosphere, GameRenderer and SnowFall use it"),
    (r"net/minecraft/client/renderer/(SnowFall)", "pc-render", "!pc_render::weather::snow_fall", None, "faithful",
     "WP18", ""),

    # --- sky (WP15) ---
    (r"net/minecraft/client/renderer/(Atmosphere|CloudRenderer|DeepSkyCatalogue|LightPollution|SkyRenderer|"
     r"StarCatalogue|StarField)", "pc-render", "pc_render::sky", None, "faithful", "WP15",
     "shaders ported to WGSL; the sky data files are PrimeCraft's own (CREDITS)"),

    # --- light and shadows (WP16) ---
    (r"net/minecraft/client/renderer/(FallingLight|LightSources|LightVolume|SunShadow|WorldLight|Lighting)",
     "pc-render", "pc_render::light", None, "faithful", "WP16", ""),
    (r"net/minecraft/client/Lighting", "pc-render", "!pc_render::light::item_lighting", None, "redesign", "WP17",
     "fixed-function GL light for items and mobs -> shader uniforms"),

    # --- terrain rendering (WP14) ---
    (r"net/minecraft/client/renderer/TileRenderer", "pc-render", "!pc_render::terrain::block_renderer", None,
     "faithful", "WP14", "every block's geometry exactly as b1.7.3 + PrimeCraft draw it"),
    (r"net/minecraft/client/renderer/terrain/\w+", "pc-render", "pc_render::terrain", None, "redesign", "WP14", ""),
    (r"net/minecraft/client/renderer/culling/\w+", "pc-render", "!pc_render::culling", None, "redesign", "WP14",
     "glam frustum"),
    (r"net/minecraft/client/renderer/LevelRenderer", "pc-render", "!pc_render::level_renderer", None, "split",
     "WP14+WP17", "WP14: terrain and the frame's order; WP17: entities, block entities, selection, breaking"),

    # --- entity and item rendering (WP17) ---
    (r"net/minecraft/client/model/\w+", "pc-render", "pc_render::model", "Model", "faithful", "WP17", ""),
    (r"net/minecraft/client/renderer/entity/\w+", "pc-render", "pc_render::entity", "Renderer", "faithful", "WP17",
     ""),
    (r"net/minecraft/client/renderer/tileentity/\w+", "pc-render", "pc_render::block_entity", "Renderer", "faithful",
     "WP17", ""),
    (r"net/minecraft/client/renderer/(GameRenderer|ItemInHandRenderer|MapDrawer)", "pc-render", "pc_render", None,
     "split", "WP17", "picking what the crosshair is on is game logic: pc_client"),

    # --- the GPU layer (WP04) ---
    (r"net/minecraft/client/renderer/gpu/\w+", "pc-render", "pc_render::gpu", None, "redesign", "WP04", ""),
    (r"net/minecraft/client/renderer/texture/\w+", "pc-render", "pc_render::texture", None, "redesign", "WP04",
     "same atlas layout rules; textures are the user's or placeholders"),
    (r"net/minecraft/client/renderer/ptexture/\w+", "pc-render", "pc_render::ptexture", "Texture", "faithful", "WP04",
     "the animated textures b1.7.3 computes (water, lava, fire, portal): same pixels"),
    (r"net/minecraft/client/renderer/(Tesselator|Textures)", "pc-render", "pc_render", None, "redesign", "WP04", ""),

    # --- sound (WP20) ---
    (r"net/minecraft/client/sound/\w+", "pc-audio", "pc_audio", None, "redesign", "WP20",
     "same sound events, volumes, pitches and distances; the user's sound files or silence"),

    # --- harness (WP21) ---
    (r"net/minecraft/client/harness/\w+", "pc-harness", "pc_harness", None, "faithful", "WP21",
     "the same commands, replies and scripts as the Java harness"),

    # --- odds and ends ---
    (r"util/ProgressListener", "pc-world", "!pc_world::progress", None, "faithful", "WP11", ""),
]

STATUS_DONE_WP00 = "done"


def classify(rel):
    """rel: path inside a src tree, without .java."""
    for pattern, crate, base, strip, mode, wp, note in RULES:
        m = re.fullmatch(pattern, rel)
        if not m:
            continue
        java = rel.rsplit("/", 1)[-1]
        rust = rust_name(java, rel)
        if crate == "-":
            module = "-"
        elif base.startswith("!"):
            module = base[1:]
        else:
            module = module_for(m.expand(base), rust, strip)
        return crate, module, rust, mode, wp, note
    raise SystemExit(f"no rule for {rel}: add one to tools/portmap/gen.py")


def java_files(tree):
    src = os.path.join(ROOT, tree, "src")
    for dirpath, _, files in os.walk(src):
        for name in files:
            if name.endswith(".java"):
                full = os.path.join(dirpath, name)
                rel = os.path.relpath(full, src).replace(os.sep, "/")[: -len(".java")]
                yield rel, full


def main():
    old = {}
    if os.path.exists(OUT):
        with open(OUT, encoding="utf-8", newline="") as f:
            for row in csv.DictReader(f, delimiter="\t"):
                old[row["java"]] = row

    client = dict(java_files("minecraft"))
    server = {rel: full for rel, full in java_files("minecraft_server") if rel not in client}
    rows = []
    for tree, files in (("minecraft", client), ("minecraft_server", server)):
        for rel, full in sorted(files.items()):
            with open(full, encoding="utf-8", errors="replace") as f:
                lines = sum(1 for _ in f)
            crate, module, rust, mode, wp, note = classify(rel)
            java = f"{tree}/src/{rel}.java"
            status = "dropped" if mode == "drop" else (STATUS_DONE_WP00 if wp == "WP00" else "todo")
            row = dict(java=java, lines=lines, crate=crate, module=module, rust=rust, mode=mode, wp=wp,
                       status=status, notes=note)
            prev = old.get(java)
            if prev:
                row["status"] = prev.get("status") or row["status"]
                row["notes"] = prev.get("notes", "") if prev.get("notes", "") != "" else row["notes"]
                if row["status"] == "done":
                    row["module"], row["rust"] = prev["module"], prev["rust"]
            rows.append(row)

    os.makedirs(os.path.dirname(OUT), exist_ok=True)
    with open(OUT, "w", encoding="utf-8", newline="") as f:
        w = csv.DictWriter(f, fieldnames=COLUMNS, delimiter="\t", lineterminator="\n")
        w.writeheader()
        w.writerows(rows)

    by_wp = {}
    for r in rows:
        by_wp.setdefault(r["wp"], [0, 0])
        by_wp[r["wp"]][0] += 1
        by_wp[r["wp"]][1] += int(r["lines"])
    print(f"{len(rows)} files -> {os.path.normpath(OUT)}")
    for wp in sorted(by_wp):
        n, lines = by_wp[wp]
        print(f"  {wp:12} {n:4} files {lines:7} lines")


if __name__ == "__main__":
    main()
