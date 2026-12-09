//! The level core shared by the server and the client (Java: `world.level.Level` and the interfaces round it).
//!
//! # The design
//!
//! - **[`Level`] owns the loaded chunks**, in a [`ChunkMap`](crate::chunk::ChunkMap) keyed by chunk position with a
//!   last-hit cache, so `get_tile`, `get_data` and `set_tile` neither hash on a repeat hit nor allocate. A chunk that is
//!   not loaded reads as b1.7.3's `EmptyLevelChunk` (air, no light, writes ignored but answered true). The chunk cache
//!   (WP11 on the server, the client's own on the client) owns the [`ChunkSource`](crate::chunk::ChunkSource)s and puts
//!   chunks into the level with [`Level::insert_chunk`] and [`Level::load_chunk`]. A level source works out a new
//!   chunk's heightmap with [`Level::recalc_heightmap_detached`] before the cache puts it in, as Java's did.
//! - **`LevelChunk` methods that called back into the level live on `Level`** (`chunk_set_tile_and_data`,
//!   `chunk_set_tile`, `chunk_set_data`, `recalc_heightmap`, `relight_faced_lights`). They keep Java's statement order:
//!   where a block's `onRemove` ran between storing the block and storing its data, it still does.
//! - **Blocks and items hold no changing state.** What their Java classes kept in fields or statics (the furnace's
//!   "keep the inventory" flag, the torch burn-out list, redstone's "should signal") lives in [`BlockRuntime`], one per
//!   level.
//! - **Entities live in an arena** ([`EntityArena`]), keyed by [`EntityId`](pc_core::EntityId), in Java's list order.
//!   To tick one, the level takes it out of the arena, hands it `&mut Level`, and puts it back; while it is out,
//!   lookups of its id find nothing. Chunks hold ids, not entities. [`Level::with_entity`] takes another entity out
//!   to act on it.
//! - **Block entities live in their chunk**, in a map that iterates in Java's `HashMap<TilePos, TileEntity>` order.
//!   The level keeps `tileEntityList` as `(place, serial)` pairs and ticks each one taken out of its chunk; a block
//!   entity that a chunk let go while it was still listed (the furnace's `setLit` leaves one) is kept as an orphan and
//!   still ticks, as the Java object did.
//! - **Light** lives in the chunk sections, and the level reads and writes it with plain accessors. The level holds
//!   the light engine ([`crate::light::engine`]): [`Level::update_light`] queues b1.7.3's boxes, and
//!   [`Level::update_lights`] settles the light where b1.7.3 drained its queue. In exact runs it drains the queue as
//!   b1.7.3 did instead ([`crate::light::LightMode::B173`], WP24).
//!
//! # For the work packages that build on it
//!
//! - **WP05 (block behaviour):** blocks get `&mut Level` in `tick`, `neighbor_changed`, `on_place`, `on_remove`,
//!   `use_`, `attack` and the rest, and `&Level` (or `&dyn LevelSource` for shapes) where Java only read. Per-level
//!   block state goes in [`BlockRuntime`]; `Level::random` is the level random. Block entities are made by
//!   `Block::new_tile_entity` and placed with [`Level::set_tile_entity`].
//! - **WP06 (items), done:** `use_on` and `use_` get `&mut Level`; dropping an item goes through
//!   [`Level::spawn_item_entity`]. Items draw from [`Level::item_random`], and maps keep their data in
//!   [`Level::saved_data`], which the server replaces with its own store.
//! - **WP07 (entities), done:** entities live in the level's [`EntityArena`] and act taken out of it
//!   ([`Level::with_entity`]). [`Level::get_cubes_into`] and [`Level::get_entities_into`] are the collision queries;
//!   [`Level::clip`] is the ray pick.
//! - **WP08 (light), done:** the chunk edits call [`Level::update_light`] with Java's boxes in Java's order; the engine
//!   repairs the light when [`Level::update_lights`] runs, and tells the listeners which sections changed
//!   ([`LevelListener::section_light_changed`]). New chunks come in [`LightState::Unlit`](crate::light::LightState)
//!   unless a worker lit them ([`crate::light::light_chunk`]); a chunk read with its saved light should come in
//!   `Joined`.
//! - **WP11 (server level):** the whole-level tick (weather, sky darkness, random ticks, mob spawning, saving), the
//!   chunk cache, and the scheduled-tick wheel that replaces [`ScheduledTicks`]. `rand_value` is the random-tick
//!   picker's state.
//! - **WP14 (rendering):** listeners ([`LevelListener`]) hear block, light and entity changes; [`LevelSource`] is what
//!   chunk meshing reads, and `get_light_color` packs light as [`crate::light::light_color`] does.

pub mod block_runtime;
pub mod colormap;
mod entities;
pub mod entity_arena;
pub mod explosion;
pub mod java_hash_set;
pub mod level;
pub mod level_info;
pub mod level_listener;
pub mod level_source;
pub mod mob_spawner;
pub mod portal_forcer;
pub mod region;
pub mod scheduled_ticks;

pub use block_runtime::BlockRuntime;
pub use entities::with_entity_query;
pub use entity_arena::EntityArena;
pub use explosion::Explosion;
pub use java_hash_set::JavaHashSet;
pub use level::{InteractRule, Level, LightRequestHook, NoUpdateChange};
pub use level_info::LevelInfo;
pub use level_listener::LevelListener;
pub use level_source::LevelSource;
pub use mob_spawner::MobSpawner;
pub use portal_forcer::PortalForcer;
pub use scheduled_ticks::{ScheduledTicks, TickNextTickData};
