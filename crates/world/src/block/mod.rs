//! `world.level.tile.Tile` and its subclasses: the [`Block`] trait, [`BlockProps`], and one module per block class.
//!
//! # The design
//!
//! b1.7.3 made every block a `Tile` object in `Tile.tiles[256]`, with a deep class tree, mutable shape fields
//! (`xx0`..`zz1`) that rendering and ray clipping overwrote as they went, and a set of static per-id arrays
//! (`solid`, `lightBlock`, `lightEmission` and the rest). Here:
//!
//! - **[`Block`] is the class tree's virtual methods.** Every overridable `Tile` method is a trait method whose default
//!   body is `Tile`'s. A block class is a struct that implements `Block` and overrides what its Java class overrode.
//!   Java overloads get distinct names (`get_texture`, `get_texture_data`, `get_texture_at`; `get_color`,
//!   `get_color_at`; `may_place`, `may_place_on_face`; `may_pick`, `may_pick_data`; `spawn_resources`,
//!   `spawn_resources_odds`).
//! - **Super calls** go through free functions named `<class>_<method>`: [`tile_clip`], [`tile_add_aabbs`],
//!   [`tile_should_render_face`] and so on for `Tile`, `bush_can_survive`, `liquid_block_get_brightness` and so on
//!   for the intermediate classes. A subclass inherits its Java parent's overrides by forwarding to those functions.
//! - **[`BlockProps`] holds what a constructor and the static `Tile` chain set**: id, material, texture name, destroy
//!   time, explosion resistance, sound, light emission and light block, ticking, description id, the constructor's
//!   shape, and this id's entries of the static arrays. Every block embeds one; [`Block::props`] returns it.
//! - **Blocks hold no changing state.** They are shared by every level and thread. What Java kept in a block's fields
//!   or statics and changed while playing (the chest's and furnace's randoms, `RedStoneDustTile.shouldSignal`,
//!   `SandTile.instaFall`, `NotGateTile.recentToggles` and the like) belongs to the level that changes it:
//!   [`crate::level::BlockRuntime`].
//! - **Shapes are returned, never stored.** Java's `updateShape(level, x, y, z)` set the shape fields, and every
//!   reader read them back later. Here [`Block::get_shape`] returns the shape a block has at a place, and everything
//!   that read the fields ([`Block::get_aabb`], [`Block::get_tile_aabb`], [`Block::clip`]) asks it.
//!   [`Block::get_default_shape`] is `updateDefaultShape` (the shape for drawing the block as an item), and
//!   [`Block::should_render_face`] takes the shape the renderer is drawing, which Java read from the fields.
//!   Where Java read a shape that an earlier call left behind ("stale" shapes: a ladder with a data value outside
//!   2-5, a button facing up), the port answers with the shape for the place, or the constructor's shape; each such
//!   spot says so.
//! - **Textures are [`Icon`]s**: a texture name, and whether it is mirrored (`FlippedIcon`). Java's `registerIcons`
//!   looked the names up in the atlas once; the renderer (WP14) maps names to atlas sprites when it builds the atlas,
//!   so blocks only name their textures.
//! - **The registry** ([`registry`]) builds every block in `Tile`'s static order, applies the static chain's setters,
//!   and keeps the static per-id arrays as plain arrays: [`BlockRegistry::light_block`] and the rest.
//!
//! # Behaviour
//!
//! The behaviour methods (`tick`, `use`, `neighbor_changed`, `on_place`, redstone and the rest) are declared here with
//! `Tile`'s base bodies and take the [`Level`] by `&mut`. WP05 overrides them per block. They take no random: Java
//! always passed `level.random`, so they use [`Level::random`]; `animate_tick` keeps its random, which is the
//! client's own. Entities come in as [`Entity`] (the WP07 seam), taken out of the level's arena while they act.

/// Implements [`Block::props`], [`Block::props_mut`] and [`Block::as_any`] for a struct with a `props` field. It is
/// defined before the block modules, so they see it without an import.
macro_rules! block_props {
    () => {
        fn props(&self) -> &$crate::block::BlockProps {
            &self.props
        }

        fn props_mut(&mut self) -> &mut $crate::block::BlockProps {
            &mut self.props
        }

        fn as_any(&self) -> &dyn ::std::any::Any {
            self
        }
    };
}

pub mod bed;
pub mod bookshelf;
pub mod bush;
pub mod button;
pub mod cactus;
pub mod cake;
pub mod chest;
pub mod clay;
pub mod cloth;
pub mod cream_brick;
pub mod crop;
pub mod dead_bush;
pub mod deck;
pub mod detector_rail;
pub mod diode;
pub mod dirt;
pub mod dispenser;
pub mod door;
pub mod entity;
pub mod farm;
pub mod fence;
pub mod fire;
pub mod furnace;
pub mod glass;
pub mod grass;
pub mod gravel;
pub mod half_transparent;
pub mod hell_sand;
pub mod hell_stone;
pub mod ice;
pub mod icon;
pub mod ladder;
pub mod leaf;
pub mod lever;
pub mod light_gem;
pub mod liquid;
pub mod liquid_block_dynamic;
pub mod liquid_block_static;
pub mod locked_chest;
pub mod metal;
pub mod mob_spawner;
pub mod mushroom;
pub mod music;
pub mod netting;
pub mod not_gate;
pub mod obsidian;
pub mod ore;
pub mod piston_arm;
pub mod piston_base;
pub mod piston_piece;
pub mod portal;
pub mod pressure_plate;
pub mod pumpkin;
pub mod rail;
pub mod record_player;
pub mod red_stone_dust;
pub mod red_stone_ore;
pub mod reed;
pub mod registry;
pub mod sand;
pub mod sand_stone;
pub mod sapling;
pub mod scaffold;
pub mod sign;
pub mod snow;
pub mod sound_type;
pub mod sponge;
pub mod stair;
pub mod stone;
pub mod stone_slab;
pub mod tall_grass;
pub mod tnt;
pub mod top_snow;
pub mod torch;
pub mod transparent;
pub mod trap_door;
pub mod tree;
pub mod web;
pub mod window;
pub mod workbench;

pub use icon::Icon;
pub use registry::{BlockRegistry, blocks};
pub use sound_type::SoundType;

use crate::block_entity::BlockEntity;
use crate::entity::Entity;
use crate::item::ItemStack;
use crate::level::{Level, LevelSource};
use crate::material::Material;
use pc_core::{Aabb, HitResult, JavaRandom, Vec3};
use std::any::Any;

/// What a `Tile` constructor and the static chain in `Tile` set: the block's fixed properties.
///
/// The `set_*` builders are `Tile`'s protected setters, with their arithmetic (`setDestroyTime` raising the
/// explosion resistance, `setLightEmission` scaling to 0-15). The static per-id arrays of `Tile` (`solid`,
/// `lightBlock`, `transculent` and the rest) are fields here; the registry gathers them into arrays.
#[derive(Debug, Clone)]
pub struct BlockProps {
    pub id: i32,
    pub material: &'static Material,
    pub texture_name: Option<&'static str>,
    pub destroy_speed: f32,
    pub explosion_resistance: f32,
    pub sound_type: &'static SoundType,
    pub gravity: f32,
    pub friction: f32,
    /// `"tile." + name`, or `None` where Java left it null (the piston arm).
    pub description_id: Option<String>,
    pub mined_stat: bool,
    /// The shape the constructor left: what `xx0`..`zz1` held before anything called `updateShape`.
    pub shape: Aabb,
    /// `Tile.shouldTick[id]`: random ticks reach it.
    pub should_tick: bool,
    /// `Tile.solid[id]`: what `isSolidRender()` returned while the `Tile` constructor ran (see [`BlockProps::new`]).
    pub solid: bool,
    /// `Tile.isEntityTile[id]`: it has a block entity.
    pub is_entity_tile: bool,
    /// `Tile.lightBlock[id]`: how much light it takes away, 0-255.
    pub light_block: i32,
    /// `Tile.transculent[id]`: its material lets light through.
    pub translucent: bool,
    /// `Tile.lightEmission[id]`, 0-15.
    pub light_emission: i32,
    /// `Tile.facedLight[id]` (PrimeCraft): its light comes out of its glowing faces only.
    pub faced_light: bool,
    /// `Tile.sendTileData[id]`: a data change is sent to clients rather than updating neighbours.
    pub send_tile_data: bool,
}

/// The default sound of a new `Tile`: `SOUND_NORMAL`.
static DEFAULT_SOUND: &SoundType = &sound_type::NORMAL;

impl BlockProps {
    /// `new Tile(id, material)`. `solid_render` is what `isSolidRender()` returned inside that constructor: Java called
    /// it there, before the subclass's own fields were set, so a class whose answer depends on a field gave the
    /// field's default (the double stone slab says `false`, leaves `true`). Each block class passes that value.
    pub fn new(id: i32, material: &'static Material, solid_render: bool) -> Self {
        BlockProps {
            id,
            material,
            texture_name: None,
            destroy_speed: 0.0,
            explosion_resistance: 0.0,
            sound_type: DEFAULT_SOUND,
            gravity: 1.0,
            friction: 0.6,
            description_id: None,
            mined_stat: true,
            shape: Aabb::new(0.0, 0.0, 0.0, 1.0, 1.0, 1.0),
            should_tick: false,
            solid: solid_render,
            is_entity_tile: false,
            light_block: if solid_render { 255 } else { 0 },
            translucent: !material.blocks_light(),
            light_emission: 0,
            faced_light: false,
            send_tile_data: false,
        }
    }

    pub fn send_tile_data(mut self) -> Self {
        self.send_tile_data = true;
        self
    }

    pub fn set_texture_name(mut self, texture_name: &'static str) -> Self {
        self.texture_name = Some(texture_name);
        self
    }

    pub fn set_sound_type(mut self, sound_type: &'static SoundType) -> Self {
        self.sound_type = sound_type;
        self
    }

    pub fn set_light_block(mut self, i: i32) -> Self {
        self.light_block = i;
        self
    }

    /// `(int)(15.0F * f)`.
    pub fn set_light_emission(mut self, f: f32) -> Self {
        self.light_emission = (15.0f32 * f) as i32;
        self
    }

    pub fn set_explodeable(mut self, explosion_resistance: f32) -> Self {
        self.explosion_resistance = explosion_resistance * 3.0;
        self
    }

    /// Also raises the explosion resistance to at least five times the destroy time.
    pub fn set_destroy_time(mut self, destroy_speed: f32) -> Self {
        self.destroy_speed = destroy_speed;
        if self.explosion_resistance < destroy_speed * 5.0 {
            self.explosion_resistance = destroy_speed * 5.0;
        }
        self
    }

    pub fn set_no_destroy_time(self) -> Self {
        self.set_destroy_time(-1.0)
    }

    pub fn set_ticking(mut self, tick: bool) -> Self {
        self.should_tick = tick;
        self
    }

    /// `setShape(float...)`: the floats widen to the double fields.
    pub fn set_shape(mut self, x0: f32, y0: f32, z0: f32, x1: f32, y1: f32, z1: f32) -> Self {
        self.shape = shape(x0, y0, z0, x1, y1, z1);
        self
    }

    pub fn set_description_id(mut self, id: &str) -> Self {
        self.description_id = Some(format!("tile.{id}"));
        self
    }

    pub fn set_no_mined_stat(mut self) -> Self {
        self.mined_stat = false;
        self
    }

    /// The constructor of `EntityTile`.
    pub fn entity_tile(mut self) -> Self {
        self.is_entity_tile = true;
        self
    }

    /// PrimeCraft's `facedLight`: set by the jack-o'-lantern and the furnace constructors.
    pub fn faced_light(mut self, faced: bool) -> Self {
        self.faced_light = faced;
        self
    }

    /// `this.icon` after `registerIcons`: the texture name, or the missing icon.
    pub fn icon(&self) -> Icon {
        match self.texture_name {
            Some(name) => Icon::new(name),
            None => Icon::MISSING,
        }
    }
}

/// A shape from `setShape`'s float arguments, widened to doubles as Java's fields widened them.
#[inline]
pub const fn shape(x0: f32, y0: f32, z0: f32, x1: f32, y1: f32, z1: f32) -> Aabb {
    Aabb::new(x0 as f64, y0 as f64, z0 as f64, x1 as f64, y1 as f64, z1 as f64)
}

/// A `new Tile(id, material)`: a block with no class of its own (cobblestone, planks, bedrock, the lapis block,
/// bricks, mossy cobblestone).
pub struct PlainBlock {
    props: BlockProps,
}

impl PlainBlock {
    pub fn new(id: i32, material: &'static Material) -> Self {
        PlainBlock { props: BlockProps::new(id, material, true) }
    }
}

impl Block for PlainBlock {
    block_props!();
}

/// The full cube, `setShape(0, 0, 0, 1, 1, 1)`.
pub const FULL_CUBE: Aabb = Aabb::new(0.0, 0.0, 0.0, 1.0, 1.0, 1.0);

/// `Tile`'s virtual methods. See the module docs for the design; each method's default is `Tile`'s body.
pub trait Block: Any + Send + Sync {
    /// The construction-time properties.
    fn props(&self) -> &BlockProps;

    /// For the registry's builders only: the properties while the block is being built.
    fn props_mut(&mut self) -> &mut BlockProps;

    /// For downcasting to the block class (Java's casts, such as `(StairTile) tiles[id]`).
    fn as_any(&self) -> &dyn Any;

    // ---- Shape and drawing --------------------------------------------------------------------------------------

    fn is_cube_shaped(&self) -> bool {
        true
    }

    fn get_render_shape(&self) -> i32 {
        0
    }

    fn is_solid_render(&self) -> bool {
        true
    }

    fn get_render_layer(&self) -> i32 {
        0
    }

    /// `updateShape(level, x, y, z)`, returned: the block's shape at that place, relative to its corner.
    fn get_shape(&self, level: &dyn LevelSource, x: i32, y: i32, z: i32) -> Aabb {
        let _ = (level, x, y, z);
        self.props().shape
    }

    /// `updateDefaultShape()`, returned: the shape the block is drawn with as an item.
    fn get_default_shape(&self) -> Aabb {
        self.props().shape
    }

    fn get_brightness(&self, level: &dyn LevelSource, x: i32, y: i32, z: i32) -> f32 {
        tile_get_brightness(self, level, x, y, z)
    }

    /// PrimeCraft: how strongly a face shines by itself, 0-15.
    fn get_glow(&self, level: &dyn LevelSource, x: i32, y: i32, z: i32, face: i32) -> i32 {
        let _ = (level, x, y, z, face);
        self.props().light_emission
    }

    /// PrimeCraft: [`Block::get_glow`] for the block drawn as an item.
    fn get_item_glow(&self, face: i32, data: i32) -> i32 {
        let _ = (face, data);
        self.props().light_emission
    }

    /// PrimeCraft: the packed light the block is drawn with (WP14's `LightColor`).
    fn get_light_color(&self, level: &dyn LevelSource, x: i32, y: i32, z: i32) -> i32 {
        level.get_light_color(x, y, z, own_emission(self.props()))
    }

    /// Whether the face toward `(x, y, z)` (the neighbour's place) is drawn. `shape` is the shape the renderer is
    /// drawing this block with: Java read it from the shape fields.
    fn should_render_face(&self, level: &dyn LevelSource, x: i32, y: i32, z: i32, face: i32, shape: &Aabb) -> bool {
        tile_should_render_face(self, level, x, y, z, face, shape)
    }

    fn has_solid_side(&self, level: &dyn LevelSource, x: i32, y: i32, z: i32, face: i32) -> bool {
        let _ = face;
        level.get_material(x, y, z).is_solid()
    }

    /// `getTexture(LevelSource, x, y, z, face)`.
    fn get_texture_at(&self, level: &dyn LevelSource, x: i32, y: i32, z: i32, face: i32) -> Icon {
        self.get_texture_data(face, level.get_data(x, y, z))
    }

    /// `getTexture(face, data)`.
    fn get_texture_data(&self, face: i32, data: i32) -> Icon {
        let _ = data;
        self.get_texture(face)
    }

    /// `getTexture(face)`.
    fn get_texture(&self, face: i32) -> Icon {
        let _ = face;
        self.props().icon()
    }

    /// The selection box: the shape at the place, moved there.
    fn get_tile_aabb(&self, level: &dyn LevelSource, x: i32, y: i32, z: i32) -> Aabb {
        at(self.get_shape(level, x, y, z), x, y, z)
    }

    /// Adds the collision boxes that meet `bb` to `boxes`.
    fn add_aabbs(&self, level: &dyn LevelSource, x: i32, y: i32, z: i32, bb: &Aabb, boxes: &mut Vec<Aabb>) {
        tile_add_aabbs(self, level, x, y, z, bb, boxes);
    }

    /// The collision box, or `None` for blocks that are walked through. Java's base read the shape fields: here the
    /// shape at the place.
    fn get_aabb(&self, level: &dyn LevelSource, x: i32, y: i32, z: i32) -> Option<Aabb> {
        Some(at(self.get_shape(level, x, y, z), x, y, z))
    }

    /// `mayPick(data, liquid)`: whether a ray stops here.
    fn may_pick_data(&self, data: i32, liquid: bool) -> bool {
        let _ = (data, liquid);
        self.may_pick()
    }

    fn may_pick(&self) -> bool {
        true
    }

    fn clip(&self, level: &dyn LevelSource, xt: i32, yt: i32, zt: i32, a: Vec3, b: Vec3) -> Option<HitResult> {
        tile_clip(self.get_shape(level, xt, yt, zt), xt, yt, zt, a, b)
    }

    /// `getColor(data)`: the colour the block is drawn with as an item.
    fn get_color(&self, data: i32) -> i32 {
        let _ = data;
        16777215
    }

    /// `getColor(LevelSource, x, y, z)`: the colour multiplier in the world.
    fn get_color_at(&self, level: &dyn LevelSource, x: i32, y: i32, z: i32) -> i32 {
        let _ = (level, x, y, z);
        16777215
    }

    // ---- Properties ---------------------------------------------------------------------------------------------

    fn get_tick_delay(&self) -> i32 {
        10
    }

    fn get_explosion_resistance(&self, source: Option<&dyn Entity>) -> f32 {
        let _ = source;
        self.props().explosion_resistance / 5.0
    }

    fn get_piston_reaction(&self) -> i32 {
        self.props().material.get_piston_reaction()
    }

    fn is_signal_source(&self) -> bool {
        false
    }

    fn has_mined_stat(&self) -> bool {
        self.props().mined_stat
    }

    /// `newTileEntity()` of `EntityTile`: the block entity a new block of this kind gets. `None` for blocks
    /// without one.
    fn new_tile_entity(&self) -> Option<Box<dyn BlockEntity>> {
        None
    }

    // ---- Behaviour: WP05 overrides these per block --------------------------------------------------------------

    /// A random or scheduled tick. Java's random argument was always `level.random`.
    fn tick(&self, level: &mut Level, x: i32, y: i32, z: i32) {
        let _ = (level, x, y, z);
    }

    /// Client-side effects (smoke, drips), with the client's own random.
    fn animate_tick(&self, level: &mut Level, x: i32, y: i32, z: i32, random: &mut JavaRandom) {
        let _ = (level, x, y, z, random);
    }

    fn destroy(&self, level: &mut Level, x: i32, y: i32, z: i32, data: i32) {
        let _ = (level, x, y, z, data);
    }

    fn neighbor_changed(&self, level: &mut Level, x: i32, y: i32, z: i32, type_: i32) {
        let _ = (level, x, y, z, type_);
    }

    fn on_place(&self, level: &mut Level, x: i32, y: i32, z: i32) {
        tile_on_place(self, level, x, y, z);
    }

    fn on_remove(&self, level: &mut Level, x: i32, y: i32, z: i32) {
        tile_on_remove(self, level, x, y, z);
    }

    fn get_resource_count(&self, random: &mut JavaRandom) -> i32 {
        let _ = random;
        1
    }

    fn get_resource(&self, data: i32, random: &mut JavaRandom) -> i32 {
        let _ = (data, random);
        self.props().id
    }

    /// `getDestroyProgress(player)`: how much of the block one tick of digging takes. The level tells whether the
    /// player is under water.
    fn get_destroy_progress(&self, level: &Level, player: &dyn Entity) -> f32 {
        tile_get_destroy_progress(self, level, player)
    }

    /// `spawnResources(level, x, y, z, data)`, final in Java: drops with odds 1.
    fn spawn_resources(&self, level: &mut Level, x: i32, y: i32, z: i32, data: i32) {
        self.spawn_resources_odds(level, x, y, z, data, 1.0);
    }

    fn spawn_resources_odds(&self, level: &mut Level, x: i32, y: i32, z: i32, data: i32, odds: f32) {
        tile_spawn_resources_odds(self, level, x, y, z, data, odds);
    }

    fn pop_resource(&self, level: &mut Level, x: i32, y: i32, z: i32, item: ItemStack) {
        tile_pop_resource(level, x, y, z, item);
    }

    fn get_spawn_resources_aux_value(&self, data: i32) -> i32 {
        let _ = data;
        0
    }

    fn was_exploded(&self, level: &mut Level, x: i32, y: i32, z: i32) {
        let _ = (level, x, y, z);
    }

    /// `mayPlace(level, x, y, z, face)`.
    fn may_place_on_face(&self, level: &Level, x: i32, y: i32, z: i32, face: i32) -> bool {
        let _ = face;
        self.may_place(level, x, y, z)
    }

    fn may_place(&self, level: &Level, x: i32, y: i32, z: i32) -> bool {
        tile_may_place(level, x, y, z)
    }

    /// `use`: a player's right click. Returns whether it did something.
    fn use_(&self, level: &mut Level, x: i32, y: i32, z: i32, player: &mut dyn Entity) -> bool {
        let _ = (level, x, y, z, player);
        false
    }

    fn step_on(&self, level: &mut Level, x: i32, y: i32, z: i32, entity: &mut dyn Entity) {
        let _ = (level, x, y, z, entity);
    }

    fn set_placed_on_face(&self, level: &mut Level, x: i32, y: i32, z: i32, face: i32) {
        let _ = (level, x, y, z, face);
    }

    fn attack(&self, level: &mut Level, x: i32, y: i32, z: i32, player: &mut dyn Entity) {
        let _ = (level, x, y, z, player);
    }

    /// Pushes an entity in a liquid: adds the flow to `current`.
    fn handle_entity_inside(
        &self,
        level: &mut Level,
        x: i32,
        y: i32,
        z: i32,
        entity: &mut dyn Entity,
        current: &mut Vec3,
    ) {
        let _ = (level, x, y, z, entity, current);
    }

    /// `getSignal`: whether it powers the block on side `dir` weakly. Takes the level rather than a `LevelSource`
    /// because redstone dust reads the level's [`crate::level::BlockRuntime`].
    fn get_signal(&self, level: &Level, x: i32, y: i32, z: i32, dir: i32) -> bool {
        let _ = (level, x, y, z, dir);
        false
    }

    fn entity_inside(&self, level: &mut Level, x: i32, y: i32, z: i32, entity: &mut dyn Entity) {
        let _ = (level, x, y, z, entity);
    }

    fn get_direct_signal(&self, level: &Level, x: i32, y: i32, z: i32, dir: i32) -> bool {
        let _ = (level, x, y, z, dir);
        false
    }

    fn player_destroy(&self, level: &mut Level, player: &mut dyn Entity, x: i32, y: i32, z: i32, data: i32) {
        // WP22: player.awardStat(Stats.blockMined[id], 1) goes first.
        let _ = player;
        self.spawn_resources(level, x, y, z, data);
    }

    fn can_survive(&self, level: &Level, x: i32, y: i32, z: i32) -> bool {
        let _ = (level, x, y, z);
        true
    }

    fn set_placed_by(&self, level: &mut Level, x: i32, y: i32, z: i32, by: &mut dyn Entity) {
        let _ = (level, x, y, z, by);
    }

    fn trigger_event(&self, level: &mut Level, x: i32, y: i32, z: i32, b0: i32, b1: i32) {
        let _ = (level, x, y, z, b0, b1);
    }
}

impl dyn Block {
    #[inline]
    pub fn id(&self) -> i32 {
        self.props().id
    }

    #[inline]
    pub fn material(&self) -> &'static Material {
        self.props().material
    }

    /// `getDestroySpeed()`.
    #[inline]
    pub fn get_destroy_speed(&self) -> f32 {
        self.props().destroy_speed
    }

    pub fn get_description_id(&self) -> Option<&str> {
        self.props().description_id.as_deref()
    }

    pub fn get_texture_name(&self) -> Option<&'static str> {
        self.props().texture_name
    }

    /// Downcasts to a block class.
    pub fn downcast_ref<T: Block>(&self) -> Option<&T> {
        self.as_any().downcast_ref::<T>()
    }
}

/// The box `shape` placed at `(x, y, z)`: `AABB.newTemp(x + xx0, ...)`.
#[inline]
pub fn at(shape: Aabb, x: i32, y: i32, z: i32) -> Aabb {
    Aabb::new(
        x as f64 + shape.x0,
        y as f64 + shape.y0,
        z as f64 + shape.z0,
        x as f64 + shape.x1,
        y as f64 + shape.y1,
        z as f64 + shape.z1,
    )
}

/// `Tile.ownEmission`: the light a block gives off from its own place, none for faced-light blocks.
#[inline]
pub fn own_emission(props: &BlockProps) -> i32 {
    if props.faced_light { 0 } else { props.light_emission }
}

pub fn tile_get_brightness<B: Block + ?Sized>(b: &B, level: &dyn LevelSource, x: i32, y: i32, z: i32) -> f32 {
    level.get_brightness_min(x, y, z, own_emission(b.props()))
}

pub fn tile_should_render_face<B: Block + ?Sized>(
    b: &B,
    level: &dyn LevelSource,
    x: i32,
    y: i32,
    z: i32,
    face: i32,
    shape: &Aabb,
) -> bool {
    let _ = b;
    (face == 0 && shape.y0 > 0.0)
        || (face == 1 && shape.y1 < 1.0)
        || (face == 2 && shape.z0 > 0.0)
        || (face == 3 && shape.z1 < 1.0)
        || (face == 4 && shape.x0 > 0.0)
        || (face == 5 && shape.x1 < 1.0)
        || !level.is_solid_render_tile(x, y, z)
}

pub fn tile_add_aabbs<B: Block + ?Sized>(
    b: &B,
    level: &dyn LevelSource,
    x: i32,
    y: i32,
    z: i32,
    bb: &Aabb,
    boxes: &mut Vec<Aabb>,
) {
    if let Some(aabb) = b.get_aabb(level, x, y, z) {
        if bb.intersects(&aabb) {
            boxes.push(aabb);
        }
    }
}

/// `Tile.clip` against `shape`, the block's shape at `(xt, yt, zt)`. Candidates are tried in Java's order (x0, x1,
/// y0, y1, z0, z1) and the nearest kept by `distanceTo`, with its float square root, strictly: of two at the same
/// distance the first wins.
pub fn tile_clip(shape: Aabb, xt: i32, yt: i32, zt: i32, a: Vec3, b: Vec3) -> Option<HitResult> {
    let a = a.add(-xt as f64, -yt as f64, -zt as f64);
    let b = b.add(-xt as f64, -yt as f64, -zt as f64);
    let s = shape;
    let contains_x = |v: &Vec3| v.y >= s.y0 && v.y <= s.y1 && v.z >= s.z0 && v.z <= s.z1;
    let contains_y = |v: &Vec3| v.x >= s.x0 && v.x <= s.x1 && v.z >= s.z0 && v.z <= s.z1;
    let contains_z = |v: &Vec3| v.x >= s.x0 && v.x <= s.x1 && v.y >= s.y0 && v.y <= s.y1;
    let candidates: [(Option<Vec3>, i32); 6] = [
        (a.clip_x(b, s.x0).filter(contains_x), 4),
        (a.clip_x(b, s.x1).filter(contains_x), 5),
        (a.clip_y(b, s.y0).filter(contains_y), 0),
        (a.clip_y(b, s.y1).filter(contains_y), 1),
        (a.clip_z(b, s.z0).filter(contains_z), 2),
        (a.clip_z(b, s.z1).filter(contains_z), 3),
    ];
    let mut closest: Option<(Vec3, i32)> = None;
    for (hit, face) in candidates {
        if let Some(h) = hit {
            if closest.is_none_or(|(c, _)| a.distance_to(h) < a.distance_to(c)) {
                closest = Some((h, face));
            }
        }
    }
    let (closest, face) = closest?;
    Some(HitResult::Tile { x: xt, y: yt, z: zt, face, pos: closest.add(xt as f64, yt as f64, zt as f64) })
}

pub fn tile_on_place<B: Block + ?Sized>(b: &B, level: &mut Level, x: i32, y: i32, z: i32) {
    let _ = (b, level, x, y, z);
}

pub fn tile_on_remove<B: Block + ?Sized>(b: &B, level: &mut Level, x: i32, y: i32, z: i32) {
    let _ = (b, level, x, y, z);
}

pub fn tile_get_destroy_progress<B: Block + ?Sized>(b: &B, level: &Level, player: &dyn Entity) -> f32 {
    let destroy_speed = b.props().destroy_speed;
    if destroy_speed < 0.0 {
        0.0
    } else if !player.can_destroy(b.props().id) {
        1.0 / destroy_speed / 100.0
    } else {
        player.get_destroy_speed(level, b.props().id) / destroy_speed / 30.0
    }
}

pub fn tile_spawn_resources_odds<B: Block + ?Sized>(
    b: &B,
    level: &mut Level,
    x: i32,
    y: i32,
    z: i32,
    data: i32,
    odds: f32,
) {
    if !level.is_online {
        let count = b.get_resource_count(&mut level.random);
        for _ in 0..count {
            if !(level.random.next_float() > odds) {
                let type_ = b.get_resource(data, &mut level.random);
                if type_ > 0 {
                    b.pop_resource(level, x, y, z, ItemStack::new(type_, 1, b.get_spawn_resources_aux_value(data)));
                }
            }
        }
    }
}

/// `Tile.popResource`: the three offsets come from the level's random in Java's order; the item entity is WP07's.
pub fn tile_pop_resource(level: &mut Level, x: i32, y: i32, z: i32, item: ItemStack) {
    if !level.is_online {
        let s = 0.7f32;
        let xo = (level.random.next_float() * s) as f64 + (1.0f32 - s) as f64 * 0.5;
        let yo = (level.random.next_float() * s) as f64 + (1.0f32 - s) as f64 * 0.5;
        let zo = (level.random.next_float() * s) as f64 + (1.0f32 - s) as f64 * 0.5;
        level.spawn_item_entity(x as f64 + xo, y as f64 + yo, z as f64 + zo, item, 10);
    }
}

pub fn tile_may_place(level: &Level, x: i32, y: i32, z: i32) -> bool {
    let t = level.get_tile(x, y, z);
    t == 0 || blocks().get(t).is_some_and(|b| b.props().material.is_replaceable())
}
