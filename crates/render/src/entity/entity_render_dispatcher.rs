//! `client.renderer.entity.EntityRenderDispatcher`: picks the renderer for each entity and keeps where the camera is
//! seen from for them all.
//!
//! Java looked a renderer up by the entity's class, walking up to a superclass that had one, and cached the answer;
//! here [`EntityRenderDispatcher::render_at`] matches the entity's kind against the same table, with the walk written
//! out: a zombie pigman is drawn by the zombie's renderer, a bare `Monster` by `Mob`'s, and anything unknown as its box
//! (`DefaultRenderer`), or as a `Mob` if it is one. Renderers keep state of their own (their models, the item
//! renderer's random), so mobs of a kind share theirs, as in Java.

use super::item::{ItemRenderer, register_item_icons};
use super::mob::{MobKind, MobRenderer};
use super::{
    EntityContext, Frame, arrow, boat, default, entity, falling_block, fireball, fishing_hook, item_sprite, lightning,
    minecart, painting, player, tnt, world_light,
};
use crate::terrain::block_icons::BlockIcons;
use crate::terrain::block_renderer::MeshSettings;
use crate::textures::{AtlasKind, Textures};
use pc_core::{EntityId, mth};
use pc_world::entity::{Entity, EntityBase, EntityKind};
use pc_world::ids::{block as block_ids, item as item_ids};
use pc_world::item::registry::items;
use pc_world::level::Level;
use std::sync::Arc;
use std::sync::atomic::{AtomicBool, Ordering};

/// What of the options the entity renderers read (Java read them from `Minecraft` and its `Options`).
#[derive(Copy, Clone, Debug, PartialEq)]
pub struct EntityOptions {
    /// `options.thirdPersonView`: the fishing line runs from the rod as others see it.
    pub third_person_view: bool,
    /// `Minecraft.isGuiVisible()`: other players' names show.
    pub gui_visible: bool,
    /// `Minecraft.isRenderDebug()`: every mob's id shows over it.
    pub render_debug: bool,
    /// How blocks drawn as items look (fancy leaves, smooth light, anaglyph colours).
    pub mesh: MeshSettings,
    /// `RenderSystem.isShadowPass()`: drawing into the sun's shadow map, where name tags and fire are left out and a
    /// falling block takes one place's light. `// WP16:` the shadow pass sets it.
    pub shadow_pass: bool,
}

impl Default for EntityOptions {
    fn default() -> Self {
        Self {
            third_person_view: false,
            gui_visible: true,
            render_debug: false,
            mesh: MeshSettings::default(),
            shadow_pass: false,
        }
    }
}

/// Where entities are seen from: the dispatcher's fields, set by [`EntityRenderDispatcher::prepare`].
#[derive(Copy, Clone, Debug, Default)]
pub struct EntityCamera {
    /// `player`: the mob the camera follows.
    pub player: Option<EntityId>,
    /// Its place this tick, which name tags measure their distance from (`distanceTo`).
    pub player_pos: [f64; 3],
    /// `playerRotY` and `playerRotX`: its turn at the partial tick, or along its bed while it sleeps in one.
    pub player_rot_y: f32,
    pub player_rot_x: f32,
    /// `xPlayer`, `yPlayer`, `zPlayer`: its place at the partial tick.
    pub x_player: f64,
    pub y_player: f64,
    pub z_player: f64,
    /// `xOff`, `yOff`, `zOff`: subtracted from every entity's place as it is drawn (the camera's place).
    pub x_off: f64,
    pub y_off: f64,
    pub z_off: f64,
    pub options: EntityOptions,
}

impl EntityCamera {
    /// `mob.distanceTo(player)`, in floats.
    pub fn distance_to_player(&self, b: &EntityBase) -> f32 {
        let xd = (b.x - self.player_pos[0]) as f32;
        let yd = (b.y - self.player_pos[1]) as f32;
        let zd = (b.z - self.player_pos[2]) as f32;
        mth::sqrt(xd * xd + yd * yd + zd * zd)
    }

    /// Whether `e` is the player the camera follows: the local player, whose name is not shown and who sneaks with
    /// its eyes lowered rather than its body (`mob instanceof LocalPlayer`, `mob != player`).
    pub fn is_local_player(&self, e: &dyn Entity) -> bool {
        self.player == Some(e.base().id)
    }
}

/// See the module docs.
pub struct EntityRenderDispatcher {
    pub camera: EntityCamera,
    icons: Arc<BlockIcons>,
    atlas_reloaded: Arc<AtomicBool>,
    renderers: Renderers,
}

/// Every renderer, each with its own state.
struct Renderers {
    mob: MobRenderer,
    spider: MobRenderer,
    pig: MobRenderer,
    sheep: MobRenderer,
    cow: MobRenderer,
    wolf: MobRenderer,
    chicken: MobRenderer,
    creeper: MobRenderer,
    skeleton: MobRenderer,
    zombie: MobRenderer,
    slime: MobRenderer,
    player: MobRenderer,
    giant: MobRenderer,
    ghast: MobRenderer,
    squid: MobRenderer,
    item: ItemRenderer,
    boat: boat::BoatRenderer,
    minecart: minecart::MinecartRenderer,
}

impl Renderers {
    fn new() -> Self {
        Self {
            mob: MobRenderer::for_kind(MobKind::Mob),
            spider: MobRenderer::for_kind(MobKind::Spider),
            pig: MobRenderer::for_kind(MobKind::Pig),
            sheep: MobRenderer::for_kind(MobKind::Sheep),
            cow: MobRenderer::for_kind(MobKind::Cow),
            wolf: MobRenderer::for_kind(MobKind::Wolf),
            chicken: MobRenderer::for_kind(MobKind::Chicken),
            creeper: MobRenderer::for_kind(MobKind::Creeper),
            skeleton: MobRenderer::skeleton(),
            zombie: MobRenderer::for_kind(MobKind::HumanoidMob),
            slime: MobRenderer::for_kind(MobKind::Slime),
            player: MobRenderer::for_kind(MobKind::Player),
            giant: MobRenderer::for_kind(MobKind::Giant),
            ghast: MobRenderer::for_kind(MobKind::Ghast),
            squid: MobRenderer::for_kind(MobKind::Squid),
            item: ItemRenderer::new(),
            boat: boat::BoatRenderer::new(),
            minecart: minecart::MinecartRenderer::new(),
        }
    }

    /// The mob renderer Java's class lookup found for a kind, if it is a mob's.
    fn mob_renderer(&mut self, kind: EntityKind, e: &dyn Entity) -> Option<&mut MobRenderer> {
        Some(match kind {
            EntityKind::Mob | EntityKind::Monster => &mut self.mob,
            EntityKind::Creeper => &mut self.creeper,
            EntityKind::Skeleton => &mut self.skeleton,
            EntityKind::Spider => &mut self.spider,
            EntityKind::Giant => &mut self.giant,
            EntityKind::Zombie | EntityKind::PigZombie => &mut self.zombie,
            EntityKind::Slime => &mut self.slime,
            EntityKind::Ghast => &mut self.ghast,
            EntityKind::Pig => &mut self.pig,
            EntityKind::Sheep => &mut self.sheep,
            EntityKind::Cow => &mut self.cow,
            EntityKind::Chicken => &mut self.chicken,
            EntityKind::Wolf => &mut self.wolf,
            EntityKind::Squid => &mut self.squid,
            EntityKind::Player => &mut self.player,
            _ if e.as_mob().is_some() => &mut self.mob,
            _ => return None,
        })
    }
}

impl EntityRenderDispatcher {
    /// The dispatcher and every renderer. Registers the items' textures on the item atlas (as Java's `Textures` did)
    /// and listens for the block atlas being stitched again; the atlases are to be (re)loaded after this.
    pub fn new(textures: &mut Textures) -> Self {
        textures.atlas_mut(AtlasKind::Items).add_registrar(register_item_icons);
        let atlas_reloaded = Arc::new(AtomicBool::new(true));
        let flag = atlas_reloaded.clone();
        textures.atlas_mut(AtlasKind::Blocks).add_reload_listener(move || flag.store(true, Ordering::Release));
        Self {
            camera: EntityCamera::default(),
            icons: Arc::new(BlockIcons::from_atlas(textures.get_block_atlas())),
            atlas_reloaded,
            renderers: Renderers::new(),
        }
    }

    /// The block atlas's coordinates the renderers draw blocks with, as last stitched.
    pub fn icons(&self) -> &Arc<BlockIcons> {
        &self.icons
    }

    /// Takes the block atlas's coordinates again if it was stitched again since.
    pub fn refresh_icons(&mut self, textures: &Textures) {
        if self.atlas_reloaded.swap(false, Ordering::AcqRel) {
            self.icons = Arc::new(BlockIcons::from_atlas(textures.get_block_atlas()));
        }
    }

    /// `prepare(level, textures, font, player, options, a)`: where the camera is for this frame's entities.
    pub fn prepare(&mut self, level: &Level, textures: &Textures, player: &dyn Entity, options: EntityOptions, a: f32) {
        self.refresh_icons(textures);
        let c = &mut self.camera;
        c.options = options;
        let p = player.base();
        c.player = Some(p.id);
        c.player_pos = [p.x, p.y, p.z];
        if player.as_mob().is_some_and(|m| m.is_sleeping()) {
            let (x, y, z) = (mth::floor_f64(p.x), mth::floor_f64(p.y), mth::floor_f64(p.z));
            if level.get_tile(x, y, z) == block_ids::BED {
                let data = level.get_data(x, y, z);
                let direction = data & 3;
                c.player_rot_y = (direction * 90 + 180) as f32;
                c.player_rot_x = 0.0;
            }
        } else {
            c.player_rot_y = p.y_rot_o + (p.y_rot - p.y_rot_o) * a;
            c.player_rot_x = p.x_rot_o + (p.x_rot - p.x_rot_o) * a;
        }
        let ad = a as f64;
        c.x_player = p.x_old + (p.x - p.x_old) * ad;
        c.y_player = p.y_old + (p.y - p.y_old) * ad;
        c.z_player = p.z_old + (p.z - p.z_old) * ad;
    }

    /// The context renderers draw with this frame.
    pub fn context<'s>(&'s self, frame: &'s mut Frame<'_>) -> EntityContext<'s> {
        EntityContext::new(frame, &self.icons, &self.camera)
    }

    /// `render(entity, a)`: an entity at its place at the partial tick, in the light where it is.
    pub fn render(&mut self, frame: &mut Frame<'_>, e: &dyn Entity, a: f32) {
        let b = e.base();
        let ad = a as f64;
        let x = b.x_old + (b.x - b.x_old) * ad;
        let y = b.y_old + (b.y - b.y_old) * ad;
        let z = b.z_old + (b.z - b.z_old) * ad;
        let r = b.y_rot_o + (b.y_rot - b.y_rot_o) * a;
        world_light::for_entity(frame.rs, e, frame.level);
        frame.rs.color3(1.0, 1.0, 1.0);
        let (xo, yo, zo) = (self.camera.x_off, self.camera.y_off, self.camera.z_off);
        self.render_at(frame, e, x - xo, y - yo, z - zo, r, a);
    }

    /// `render(entity, x, y, z, rot, a)`: an entity at a place relative to the camera, then the fire round it if it
    /// burns (not in the shadow pass).
    #[allow(clippy::too_many_arguments)]
    pub fn render_at(&mut self, frame: &mut Frame<'_>, e: &dyn Entity, x: f64, y: f64, z: f64, rot: f32, a: f32) {
        let Self { camera, icons, renderers: r, .. } = self;
        let mut c = EntityContext::new(frame, icons, camera);
        let cover = c.cover;
        match e.kind() {
            EntityKind::Item => r.item.render(&mut c, e, x, y, z, a),
            EntityKind::Painting => painting::render(&mut c, e, x, y, z, rot),
            EntityKind::Arrow => arrow::render(&mut c, e, x, y, z, a),
            EntityKind::Snowball => item_sprite::render(&mut c, items().item(item_ids::SNOW_BALL), x, y, z),
            EntityKind::ThrownEgg => item_sprite::render(&mut c, items().item(item_ids::EGG), x, y, z),
            EntityKind::Fireball => fireball::render(&mut c, x, y, z),
            EntityKind::FishingHook => fishing_hook::render(&mut c, e, x, y, z, a),
            EntityKind::PrimedTnt => tnt::render(&mut c, e, x, y, z, a),
            EntityKind::FallingBlock => falling_block::render(&mut c, e, x, y, z, a, cover),
            EntityKind::Minecart => r.minecart.render(&mut c, e, x, y, z, rot, a),
            EntityKind::Boat => r.boat.render(&mut c, e, x, y, z, rot, a),
            EntityKind::Lightning => lightning::render(&mut c, e, x, y, z),
            kind => match r.mob_renderer(kind, e) {
                Some(m) => m.render(&mut c, e, x, y, z, rot, a),
                None => default::render(&mut c, e, x, y, z),
            },
        }
        if !camera.options.shadow_pass {
            entity::post_render(&mut c, e, x, y, z);
        }
    }

    /// The player's renderer's `renderHand`: the right arm alone, for the first-person view.
    pub fn render_hand(&mut self, frame: &mut Frame<'_>) {
        let Self { camera, icons, renderers, .. } = self;
        let mut c = EntityContext::new(frame, icons, camera);
        player::render_hand(&mut renderers.player, &mut c);
    }

    /// `distanceToSqr(x, y, z)`: from the camera's place at the partial tick.
    pub fn distance_to_sqr(&self, x: f64, y: f64, z: f64) -> f64 {
        let xd = x - self.camera.x_player;
        let yd = y - self.camera.y_player;
        let zd = z - self.camera.z_player;
        xd * xd + yd * yd + zd * zd
    }

    /// The item renderer, for items in the interface's slots (WP19).
    pub fn item_renderer(&self) -> &ItemRenderer {
        &self.renderers.item
    }
}
