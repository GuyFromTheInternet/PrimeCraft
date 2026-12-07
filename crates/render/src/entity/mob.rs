//! `client.renderer.entity.MobRenderer`: a mob drawn from its model, posed from its walk, its turn and its own state,
//! with up to four layers over it (armour, wool, a saddle, eyes), tinted red while hurt or dying, and its name over it.
//!
//! Java's subclasses each overrode a few of its steps; here [`MobKind`] stands for the subclass and each step asks it,
//! with the overrides in the modules named after the Java classes. A renderer keeps the models it draws, and `setArmor`
//! chooses among its own armour models ([`MobRenderer::armors`]).

use super::{
    EntityContext, chicken, creeper, ghast, giant_mob, humanoid_mob, pig, player, sheep, slime, spider, squid,
};
use super::{wolf, world_light};
use crate::model::{self, Model, ModelBuffer, Pose};
use pc_core::mth;
use pc_world::entity::{Entity, MobBase};

/// The models a mob wears over its own: its armour or fur, by layer.
type Armors = Vec<Box<dyn Model>>;

/// The Java subclass a [`MobRenderer`] is.
#[derive(Copy, Clone, Debug, PartialEq, Eq)]
pub enum MobKind {
    /// `MobRenderer` itself, for `Mob` and `Monster`.
    Mob,
    /// `HumanoidMobRenderer`: skeletons and zombies, with what they carry.
    HumanoidMob,
    /// `GiantMobRenderer`: a zombie six times the size.
    Giant,
    Player,
    Creeper,
    Spider,
    Sheep,
    Slime,
    Wolf,
    Chicken,
    Pig,
    Squid,
    Ghast,
    Cow,
}

/// See the module docs.
pub struct MobRenderer {
    pub kind: MobKind,
    pub model: Box<dyn Model>,
    /// The armour models `setArmor` chooses among.
    pub armors: Vec<Box<dyn Model>>,
    /// `armor`: the armour model chosen, if any.
    pub armor: Option<usize>,
    pub(crate) out: ModelBuffer,
}

impl MobRenderer {
    pub fn new(kind: MobKind, model: Box<dyn Model>) -> Self {
        Self { kind, model, armors: Vec::new(), armor: None, out: ModelBuffer::new() }
    }

    /// The renderer Java's `EntityRenderDispatcher` made for each kind of mob, with the models it made it with.
    pub fn for_kind(kind: MobKind) -> Self {
        use model::*;
        let (main, armors, armor): (Box<dyn Model>, Armors, Option<usize>) = match kind {
            MobKind::Mob => (Box::new(HumanoidModel::new(0.0, 0.0)), vec![], None),
            MobKind::HumanoidMob => (Box::new(zombie::new()), vec![], None),
            MobKind::Giant => (Box::new(zombie::new()), vec![], None),
            MobKind::Player => (
                Box::new(HumanoidModel::new(0.0, 0.0)),
                vec![Box::new(HumanoidModel::new(1.0, 0.0)), Box::new(HumanoidModel::new(0.5, 0.0))],
                None,
            ),
            MobKind::Creeper => (Box::new(CreeperModel::new(0.0)), vec![Box::new(CreeperModel::new(2.0))], None),
            MobKind::Spider => (Box::new(SpiderModel::new()), vec![Box::new(SpiderModel::new())], Some(0)),
            MobKind::Sheep => (Box::new(sheep::new()), vec![Box::new(sheep_fur::new())], Some(0)),
            MobKind::Slime => (Box::new(SlimeModel::new(16)), vec![Box::new(SlimeModel::new(0))], None),
            MobKind::Wolf => (Box::new(WolfModel::new()), vec![], None),
            MobKind::Chicken => (Box::new(ChickenModel::new()), vec![], None),
            MobKind::Pig => (Box::new(pig::new(0.0)), vec![Box::new(pig::new(0.5))], Some(0)),
            MobKind::Squid => (Box::new(SquidModel::new()), vec![], None),
            MobKind::Ghast => (Box::new(GhastModel::new()), vec![], None),
            MobKind::Cow => (Box::new(CowModel::new()), vec![], None),
        };
        Self { kind, model: main, armors, armor, out: ModelBuffer::new() }
    }

    /// A skeleton's renderer: a [`MobKind::HumanoidMob`] with the skeleton's model.
    pub fn skeleton() -> Self {
        Self::new(MobKind::HumanoidMob, Box::new(model::skeleton::new()))
    }

    /// `setArmor`: draws the armour layers with the renderer's armour model `index` from now on.
    pub fn set_armor(&mut self, index: usize) {
        self.armor = Some(index);
    }

    fn armor_mut(&mut self) -> Option<&mut Box<dyn Model>> {
        self.armor.map(|i| &mut self.armors[i])
    }

    /// `render(mob, x, y, z, rot, a)`.
    #[allow(clippy::too_many_arguments)]
    pub fn render(&mut self, c: &mut EntityContext<'_>, e: &dyn Entity, x: f64, y: f64, z: f64, rot: f32, a: f32) {
        if self.kind == MobKind::Player {
            player::render(self, c, e, x, y, z, rot, a);
        } else {
            self.render_mob(c, e, x, y, z, a);
        }
    }

    /// `MobRenderer.render`.
    pub(crate) fn render_mob(&mut self, c: &mut EntityContext<'_>, e: &dyn Entity, x: f64, y: f64, z: f64, a: f32) {
        let Some(mob) = e.as_mob() else { return };
        let m: &MobBase = mob.mob();
        c.rs.push_matrix();
        c.rs.disable_cull();
        let attack = self.get_attack_anim(m, a);
        self.model.base_mut().attack_time = attack;
        if let Some(armor) = self.armor_mut() {
            armor.base_mut().attack_time = attack;
        }
        let riding = e.base().is_riding();
        self.model.base_mut().riding = riding;
        if let Some(armor) = self.armor_mut() {
            armor.base_mut().riding = riding;
        }

        let body_rot = m.y_body_rot_o + (m.y_body_rot - m.y_body_rot_o) * a;
        let b = e.base();
        let head_rot = b.y_rot_o + (b.y_rot - b.y_rot_o) * a;
        let head_rotx = b.x_rot_o + (b.x_rot - b.x_rot_o) * a;
        self.setup_position(c, e, x, y, z);
        let bob = self.get_bob(e, a);
        self.setup_rotations(c, e, bob, body_rot, a);
        let scale = 0.0625f32;
        c.rs.scale(-1.0, -1.0, 1.0);
        self.scale(c, e, a);
        c.rs.translate(0.0, -24.0 * scale - 0.0078125, 0.0);
        let mut ws = m.walk_anim_speed_o + (m.walk_anim_speed - m.walk_anim_speed_o) * a;
        let wp = m.walk_anim_pos - m.walk_anim_speed * (1.0 - a);
        if ws > 1.0 {
            ws = 1.0;
        }

        // bindTexture(customTextureUrl, getTexture()): the downloaded skin is left out, so the default one.
        if let Some(texture) = e.get_texture() {
            c.bind_texture(texture);
        }
        c.rs.enable_alpha_test();
        self.model.prepare_mob_model(e, wp, ws, a);
        if self.kind == MobKind::Wolf {
            wolf::after_prepare(c, e, a);
        }
        let pose = Pose { time: wp, r: ws, bob, y_rot: head_rot - body_rot, x_rot: head_rotx, scale };
        self.draw_model(c, &pose);

        for i in 0..4 {
            if self.prepare_armor(c, e, i, a) {
                self.draw_armor(c, &pose);
                c.rs.disable_blend();
                c.rs.enable_alpha_test();
            }
        }

        self.additional_rendering(c, e, a);
        world_light::for_entity(c.rs, e, c.level);
        let overlay = self.get_overlay_color(e, a);
        if (overlay >> 24 & 0xFF) > 0 || m.hurt_time > 0 || m.death_time > 0 {
            c.rs.disable_texture();
            c.rs.disable_alpha_test();
            c.rs.enable_blend();
            c.rs.blend_func_gl(770, 771);
            c.rs.depth_func_gl(514);
            if m.hurt_time > 0 || m.death_time > 0 {
                c.rs.color(1.0, 0.0, 0.0, 0.4);
                self.draw_model(c, &pose);
                for i in 0..4 {
                    if self.prepare_armor_overlay(c, e, i, a) {
                        // In the mob's own light, even over a layer that glows (a spider's eyes).
                        world_light::for_entity(c.rs, e, c.level);
                        c.rs.color(1.0, 0.0, 0.0, 0.4);
                        self.draw_armor(c, &pose);
                    }
                }
            }
            if (overlay >> 24 & 0xFF) > 0 {
                let r = (overlay >> 16 & 0xFF) as f32 / 255.0;
                let g = (overlay >> 8 & 0xFF) as f32 / 255.0;
                let bl = (overlay & 0xFF) as f32 / 255.0;
                let aa = (overlay >> 24 & 0xFF) as f32 / 255.0;
                c.rs.color(r, g, bl, aa);
                self.draw_model(c, &pose);
                for i in 0..4 {
                    if self.prepare_armor_overlay(c, e, i, a) {
                        world_light::for_entity(c.rs, e, c.level);
                        c.rs.color(r, g, bl, aa);
                        self.draw_armor(c, &pose);
                    }
                }
            }
            c.rs.depth_func_gl(515);
            c.rs.disable_blend();
            c.rs.enable_alpha_test();
            c.rs.enable_texture();
        }

        c.rs.enable_cull();
        c.rs.pop_matrix();
        self.render_name(c, e, x, y, z);
    }

    /// `model.render(...)`: the model posed and drawn in one draw.
    fn draw_model(&mut self, c: &mut EntityContext<'_>, pose: &Pose) {
        self.model.render(&mut self.out, pose);
        self.out.draw(c.rs);
    }

    /// `armor.render(...)`, with the armour model chosen.
    fn draw_armor(&mut self, c: &mut EntityContext<'_>, pose: &Pose) {
        if let Some(i) = self.armor {
            self.armors[i].render(&mut self.out, pose);
            self.out.draw(c.rs);
        }
    }

    /// `setupPosition`.
    fn setup_position(&self, c: &mut EntityContext<'_>, e: &dyn Entity, x: f64, y: f64, z: f64) {
        if self.kind == MobKind::Player {
            player::setup_position(c, e, x, y, z);
        } else {
            setup_position(c, x, y, z);
        }
    }

    /// `setupRotations`.
    fn setup_rotations(&self, c: &mut EntityContext<'_>, e: &dyn Entity, bob: f32, body_rot: f32, a: f32) {
        match self.kind {
            MobKind::Squid => squid::setup_rotations(c, e, body_rot, a),
            MobKind::Player => player::setup_rotations(c, e, body_rot, a, self.get_flip_degrees()),
            _ => setup_rotations(c, e, body_rot, a, self.get_flip_degrees()),
        }
        let _ = bob;
    }

    /// `getAttackAnim`.
    fn get_attack_anim(&self, m: &MobBase, a: f32) -> f32 {
        m.get_attack_anim(a)
    }

    /// `getBob`: the mob's own animation, its age by default.
    fn get_bob(&self, e: &dyn Entity, a: f32) -> f32 {
        match self.kind {
            MobKind::Wolf => wolf::get_bob(e),
            MobKind::Chicken => chicken::get_bob(e, a),
            MobKind::Squid => squid::get_bob(e, a),
            _ => e.base().tick_count as f32 + a,
        }
    }

    /// `additionalRendering`: what a mob carries or wears beyond its layers.
    fn additional_rendering(&mut self, c: &mut EntityContext<'_>, e: &dyn Entity, a: f32) {
        match self.kind {
            MobKind::HumanoidMob => humanoid_mob::additional_rendering(self, c, e),
            MobKind::Player => player::additional_rendering(self, c, e, a),
            _ => {}
        }
    }

    /// `prepareArmorOverlay`: whether a layer is drawn again red while hurt; as `prepareArmor` unless overridden.
    fn prepare_armor_overlay(&mut self, c: &mut EntityContext<'_>, e: &dyn Entity, layer: i32, a: f32) -> bool {
        match self.kind {
            MobKind::Creeper => false,
            _ => self.prepare_armor(c, e, layer, a),
        }
    }

    /// `prepareArmor`: readies layer 0 to 3 and tells whether to draw it.
    fn prepare_armor(&mut self, c: &mut EntityContext<'_>, e: &dyn Entity, layer: i32, a: f32) -> bool {
        match self.kind {
            MobKind::Player => player::prepare_armor(self, c, e, layer),
            MobKind::Creeper => creeper::prepare_armor(self, c, e, layer, a),
            MobKind::Spider => spider::prepare_armor(c, e, layer),
            MobKind::Sheep => sheep::prepare_armor(c, e, layer),
            MobKind::Slime => slime::prepare_armor(self, c, layer),
            MobKind::Pig => pig::prepare_armor(c, e, layer),
            _ => false,
        }
    }

    /// `getFlipDegrees`: how far it falls over as it dies.
    fn get_flip_degrees(&self) -> f32 {
        match self.kind {
            MobKind::Spider => 180.0,
            _ => 90.0,
        }
    }

    /// `getOverlayColor`: ARGB laid over it, as the creeper flashes.
    fn get_overlay_color(&self, e: &dyn Entity, a: f32) -> i32 {
        match self.kind {
            MobKind::Creeper => creeper::get_overlay_color(e, a),
            _ => 0,
        }
    }

    /// `scale`.
    fn scale(&self, c: &mut EntityContext<'_>, e: &dyn Entity, a: f32) {
        match self.kind {
            MobKind::Giant => giant_mob::scale(c),
            MobKind::Player => player::scale(c),
            MobKind::Creeper => creeper::scale(c, e, a),
            MobKind::Slime => slime::scale(c, e, a),
            MobKind::Ghast => ghast::scale(c, e, a),
            _ => {}
        }
    }

    /// `renderName`: the mob's id over it, with the debug screen's entity view on.
    fn render_name(&self, c: &mut EntityContext<'_>, e: &dyn Entity, x: f64, y: f64, z: f64) {
        if self.kind == MobKind::Player {
            player::render_name(c, e, x, y, z);
        } else if c.camera.options.render_debug {
            render_name_tag(c, e, &e.base().id.0.to_string(), x, y, z, 64);
        }
    }
}

/// `MobRenderer.setupPosition`.
pub(crate) fn setup_position(c: &mut EntityContext<'_>, x: f64, y: f64, z: f64) {
    c.rs.translate(x as f32, y as f32, z as f32);
}

/// `MobRenderer.setupRotations`: turned to its body's heading, falling over to one side as it dies.
pub(crate) fn setup_rotations(c: &mut EntityContext<'_>, e: &dyn Entity, body_rot: f32, a: f32, flip_degrees: f32) {
    c.rs.rotate(180.0 - body_rot, 0.0, 1.0, 0.0);
    let death_time = e.as_mob().map_or(0, |m| m.mob().death_time);
    if death_time > 0 {
        let mut fall = (death_time as f32 + a - 1.0) / 20.0 * 1.6;
        fall = mth::sqrt(fall);
        if fall > 1.0 {
            fall = 1.0;
        }
        c.rs.rotate(fall * flip_degrees, 0.0, 0.0, 1.0);
    }
}

/// `renderNameTag`: a name over a mob's head, facing the camera, on a dark backing, seen through walls faintly.
pub fn render_name_tag(c: &mut EntityContext<'_>, e: &dyn Entity, name: &str, x: f64, y: f64, z: f64, max_dist: i32) {
    let dist = c.camera.distance_to_player(e.base());
    if dist > max_dist as f32 || c.camera.options.shadow_pass {
        return;
    }
    // Name tags are drawn as they are, whatever the light.
    let lit = world_light::suspend(c.rs);
    let size = 1.6f32;
    let s = 0.016666668f32 * size;
    c.rs.push_matrix();
    c.rs.translate(x as f32 + 0.0, y as f32 + 2.3, z as f32);
    c.rs.normal(0.0, 1.0, 0.0);
    c.rs.rotate(-c.camera.player_rot_y, 0.0, 1.0, 0.0);
    c.rs.rotate(c.camera.player_rot_x, 1.0, 0.0, 0.0);
    c.rs.scale(-s, -s, s);
    c.rs.disable_lighting();
    c.rs.depth_mask(false);
    c.rs.disable_depth_test();
    c.rs.enable_blend();
    c.rs.blend_func_gl(770, 771);
    let offs: i32 = if name == "deadmau5" { -10 } else { 0 };
    draw_name_backing(c, name, offs);
    let font = c.font;
    font.draw(c.rs, c.textures, c.t, name, -font.width(name) / 2, offs, 553648127);
    c.rs.enable_depth_test();
    c.rs.depth_mask(true);
    font.draw(c.rs, c.textures, c.t, name, -font.width(name) / 2, offs, -1);
    c.rs.enable_lighting();
    c.rs.disable_blend();
    c.rs.color(1.0, 1.0, 1.0, 1.0);
    c.rs.pop_matrix();
    world_light::resume(c.rs, lit);
}

/// The dark quad behind a name tag, a pixel wider than the name all round.
pub(crate) fn draw_name_backing(c: &mut EntityContext<'_>, name: &str, offs: i32) {
    c.rs.disable_texture();
    let t = &mut *c.t;
    t.begin();
    let w = c.font.width(name) / 2;
    t.color_fa(0.0, 0.0, 0.0, 0.25);
    t.vertex((-w - 1) as f64, (-1 + offs) as f64, 0.0);
    t.vertex((-w - 1) as f64, (8 + offs) as f64, 0.0);
    t.vertex((w + 1) as f64, (8 + offs) as f64, 0.0);
    t.vertex((w + 1) as f64, (-1 + offs) as f64, 0.0);
    t.end(c.rs);
    c.rs.enable_texture();
}
