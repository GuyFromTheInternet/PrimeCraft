//! A leaf come loose from a tree (Java: `client.particle.FallingLeafParticle`, made by `LeafTile.animateTick`).
//!
//! It falls as a leaf does, slowly, rocking from side to side and gliding a little one way and then the other as it
//! goes, turning slowly; and it goes with the wind, and quickly, for a leaf is all surface and hardly any weight: off
//! sideways in a breeze, flying and tumbling over and over in a gale, lifted by the up draughts in its gusts. It is
//! drawn as a flat little leaf turned about in the air, not as a picture facing the camera. Where it comes down it
//! lies flat, on the ground, or afloat on water and carried along by the stream, and after a while it fades away.
//! Blown against a fence or a hedge it is held there while the wind presses it on, and slides down as it lets go;
//! lying, the wind near the ground hardly moves it.

use super::{
    AIR_DENSITY, FLAT_EDGE, LocalWind, Particle, ParticleBase, ParticleView, SpriteRef, WATER_DENSITY, interpolated,
    is_under_water, min_f, move_touching, particle_move, use_light,
};
use crate::{particle_deref, particle_entity};
use pc_core::{Aabb, EntityId, java, mth};
use pc_render::particle::particle_sprites::ParticleSprite;
use pc_render::tesselator::Tesselator;
use pc_world::block::{blocks, liquid};
use pc_world::entity::Entity;
use pc_world::ids::block as tile;
use pc_world::level::Level;
use pc_world::material;
use std::f32::consts::PI;

/// How fast a leaf falls through still air, in blocks a tick, a metre a second: gliding as it rocks holds it up.
const FALL: f32 = 0.05;
/// What a leaf weighs for its area, in kilograms a square metre: a fresh green leaf's.
const WEIGHT: f32 = 0.16;
/// The share of the difference between its fall and its pace through the air that a leaf makes up in a tick.
const CATCH_UP: f32 = 0.12;
/// The game's gravity on what falls, in blocks a tick each tick: what presses a leaf on the ground it lies on.
const GRAVITY: f32 = 0.04;
/// How hard water rubs on the underside of a leaf afloat on it, against how hard the air drags on a leaf face on.
const WATER_RUB: f32 = 0.005;
/// How fast a stream carries what floats in it, against how hard it pushes it in a tick (`checkAndHandleWater`).
const STREAM: f32 = 10.0;
/// How hard a leaf glides as it rocks, along the way it points, in blocks a tick each tick.
const GLIDE: f32 = 0.012;
/// How far over a leaf tips as it rocks, in radians.
const ROCK_TIP: f32 = 0.6;
/// `FoliageColor.getDefaultColor()`.
const DEFAULT_FOLIAGE: i32 = 4764952;

#[derive(Clone, Debug)]
pub struct FallingLeafParticle {
    p: ParticleBase,
    /// Half the leaf's width, in blocks.
    half: f32,
    /// The way the leaf's length points, round the vertical, in radians; and how fast it turns.
    heading: f32,
    o_heading: f32,
    turn: f32,
    /// How far through its rocking from side to side the leaf is, in radians; and how fast it rocks.
    rock: f32,
    rock_rate: f32,
    /// How far the leaf is tipped over about its width, rocking and tumbling, in radians.
    tip: f32,
    o_tip: f32,
    /// How far it has tumbled over and over in the wind, in radians; how fast, one way or the other.
    tumble: f32,
    tumble_rate: f32,
    tumble_way: f32,
    /// Whether it has come down: lying on the ground, or afloat on water.
    landed: bool,
    afloat: bool,
    /// How many more ticks it lies where it came down before it fades away.
    rest: i32,
}

particle_deref!(FallingLeafParticle, p);
particle_entity!(FallingLeafParticle);

impl FallingLeafParticle {
    /// A leaf come loose from the leaves just above x, y, z: tinted as they are.
    pub fn new(id: EntityId, level: &Level, x: f64, y: f64, z: f64) -> Self {
        let mut p = ParticleBase::new(id, x, y, z, 0.0, 0.0, 0.0);
        p.set_size(0.05, 0.02);
        p.height_offset = p.bb_height / 2.0;
        p.set_pos(x, y, z);
        p.xo = x;
        p.yo = y;
        p.zo = z;
        let bx = mth::floor_f64(x);
        let by = mth::floor_f64(y) + 1;
        let bz = mth::floor_f64(z);
        let mut kind = 0;
        let mut color = DEFAULT_FOLIAGE;
        if level.get_tile(bx, by, bz) == tile::LEAVES {
            kind = level.get_data(bx, by, bz) & 3;
            color = blocks().block(tile::LEAVES).get_color_at(level, bx, by, bz);
        }
        let bright = 0.85 + p.random.next_float() * 0.2;
        p.r_col = (color >> 16 & 0xFF) as f32 / 255.0 * bright;
        p.g_col = (color >> 8 & 0xFF) as f32 / 255.0 * bright;
        p.b_col = (color & 0xFF) as f32 / 255.0 * bright;
        let half;
        if kind == 1 {
            // A sprig of the spruce's needles.
            p.sprite = Some(SpriteRef::Particle(ParticleSprite::Leaf(3)));
            half = 0.065 + p.random.next_float() * 0.015;
        } else if kind == 2 {
            // The birch's rounder leaves.
            let leaf = if p.random.next_int_bounded(3) == 0 { 0 } else { 2 };
            p.sprite = Some(SpriteRef::Particle(ParticleSprite::Leaf(leaf)));
            half = 0.085 + p.random.next_float() * 0.025;
        } else {
            let leaf = p.random.next_int_bounded(2) as u8;
            p.sprite = Some(SpriteRef::Particle(ParticleSprite::Leaf(leaf)));
            half = 0.09 + p.random.next_float() * 0.03;
        }
        p.xd = ((p.random.next_float() - 0.5) * 0.02) as f64;
        p.yd = -0.01f32 as f64;
        p.zd = ((p.random.next_float() - 0.5) * 0.02) as f64;
        let heading = p.random.next_float() * PI * 2.0;
        let turn = (0.02 + p.random.next_float() * 0.06) * if p.random.next_boolean() { 1.0 } else { -1.0 };
        let rock = p.random.next_float() * PI * 2.0;
        let rock_rate = 0.18 + p.random.next_float() * 0.12;
        let tumble_way = if p.random.next_boolean() { 1.0 } else { -1.0 };
        p.lifetime = 400 + p.random.next_int_bounded(400);
        p.soft = true;
        p.flake_of(WEIGHT, half * 2.0);
        p.end_ticks = 30;
        Self {
            p,
            half,
            heading,
            o_heading: heading,
            turn,
            rock,
            rock_rate,
            tip: 0.0,
            o_tip: 0.0,
            tumble: 0.0,
            tumble_rate: 0.0,
            tumble_way,
            landed: false,
            afloat: false,
            rest: 0,
        }
    }

    /// `fly`: falls, rocking and gliding, on the air, tumbling over and over in a strong wind. Pressed against the side
    /// of a block, it lies flat to it, held there as long as the wind presses it on.
    fn fly(&mut self, level: &mut Level) {
        let wind = mth::sqrt(self.p.air_x * self.p.air_x + self.p.air_z * self.p.air_z);
        let side = self.p.side();
        if side != 0 {
            self.lean(if side == 1 { 0.0 } else { PI * 0.5 });
        } else {
            // Tumbles in a wind, faster the harder it blows; in still air it only rocks.
            let tumbling = super::max_f(0.0, wind - 0.05) * 6.0 * self.tumble_way;
            self.tumble_rate += (tumbling - self.tumble_rate) * 0.1;
            self.tumble += self.tumble_rate;
            let rocking = 1.0 / (1.0 + self.tumble_rate.abs() * 4.0);
            self.rock += self.rock_rate;
            let glide = mth::cos(self.rock) * GLIDE * rocking;
            self.heading += self.turn * (1.0 + wind * 6.0);
            self.tip = mth::sin(self.rock) * ROCK_TIP * rocking + self.tumble;
            self.p.xd += (mth::cos(self.heading) * glide) as f64;
            self.p.zd += (mth::sin(self.heading) * glide) as f64;
        }
        // Dragged sideways by the air going past it, for its weight (drift); its fall it keeps to its own pace.
        let share = self.p.drag_share(1.0) as f64;
        let p = &mut self.p;
        p.xd += (p.air_x as f64 - p.xd) * share;
        p.yd += ((p.air_y - FALL) as f64 - p.yd) * CATCH_UP as f64;
        p.zd += (p.air_z as f64 - p.zd) * share;
        // Against a block, it presses on it and is held there by friction as hard as it presses (moveTouching).
        move_touching(self, level);
        if self.on_water(level) {
            self.afloat = true;
            self.landed = true;
            self.rest = 100 + self.p.random.next_int_bounded(200);
        } else if self.p.lying() {
            self.landed = true;
            self.rest = 60 + self.p.random.next_int_bounded(120);
        }
    }

    /// `lie`: lies flat where it came down. It shows the wind only its curled edge, which lifts it as hard as it pushes
    /// it along; its weight presses it on the ground, which holds it by friction; off an edge, it falls again.
    fn lie(&mut self, level: &mut Level) {
        self.settle(0.7);
        let p = &mut self.p;
        let share = p.drag_share(FLAT_EDGE) as f64;
        let ux = p.air_x as f64 - p.xd;
        let uz = p.air_z as f64 - p.zd;
        p.xd += ux * share;
        p.yd += (p.air_y as f64 - p.yd) * share + (ux * ux + uz * uz).sqrt() * share;
        p.zd += uz * share;
        p.yd -= GRAVITY as f64;
        move_touching(self, level);
        if !self.p.lying() {
            self.landed = false;
        }
    }

    /// `floatOn`: floats at the water's surface, turning slowly. The water rubs on its underside, which holds it to
    /// the stream; the wind drags on its curled edge, which pushes it across the water a little.
    fn float_on(&mut self, level: &mut Level) {
        self.settle(0.92);
        let p = &mut self.p;
        let bx = mth::floor_f64(p.x);
        let by = mth::floor_f64(p.y);
        let bz = mth::floor_f64(p.z);
        let surface: f64 = if *level.get_material(bx, by, bz) == material::WATER {
            if *level.get_material(bx, by + 1, bz) == material::WATER {
                by as f64 + 1.0
            } else {
                ((by + 1) as f32 - liquid::get_height(level.get_data(bx, by, bz))) as f64
            }
        } else if *level.get_material(bx, by - 1, bz) == material::WATER {
            (by as f32 - liquid::get_height(level.get_data(bx, by - 1, bz))) as f64
        } else {
            // The water has gone from under it: it falls again.
            self.afloat = false;
            self.landed = false;
            return;
        };
        p.yd = (surface + 0.015 - p.y) * 0.4;
        // The stream's own speed, from how hard it pushes things down it.
        let xd = p.xd;
        let zd = p.zd;
        let bb = Aabb::new(p.x - 0.05, p.y - 0.2, p.z - 0.05, p.x + 0.05, p.y, p.z + 0.05);
        level.check_and_handle_water(&bb, &material::WATER, self.as_entity_mut());
        let p = &mut self.p;
        let stream_x = (p.xd - xd) * STREAM as f64;
        let stream_z = (p.zd - zd) * STREAM as f64;
        p.xd = xd;
        p.zd = zd;
        let wx = stream_x - p.xd;
        let wz = stream_z - p.zd;
        let k = p.drag() * WATER_DENSITY / AIR_DENSITY * WATER_RUB * (wx * wx + wz * wz).sqrt() as f32;
        let held = (k / (1.0 + k)) as f64;
        p.xd += wx * held;
        p.zd += wz * held;
        let share = p.drag_share(FLAT_EDGE) as f64;
        p.xd += (p.air_x as f64 - p.xd) * share;
        p.zd += (p.air_z as f64 - p.zd) * share;
        let (xd, yd, zd) = (p.xd, p.yd, p.zd);
        particle_move(self, level, xd, yd, zd);
    }

    /// `settle`: comes to lie flat, one side up or the other, its turning slowing by the share `keep` a tick.
    fn settle(&mut self, keep: f32) {
        let flat = java::round_f32(self.tip / PI) as f32 * PI;
        self.tip += (flat - self.tip) * 0.4;
        self.still();
        self.turn *= keep;
        self.heading += self.turn * 0.3;
    }

    /// `lean`: comes to lie flat against the side of a block that faces the way given (a heading round the vertical),
    /// turning its length upright and its width along the face, whichever way round is nearer.
    fn lean(&mut self, face: f32) {
        let half = PI * 0.5;
        let mut turn = face - self.heading;
        turn -= java::round_f32(turn / PI) as f32 * PI;
        self.heading += turn * 0.4;
        let upright = java::round_f32((self.tip - half) / PI) as f32 * PI + half;
        self.tip += (upright - self.tip) * 0.4;
        self.still();
    }

    /// `still`: stops its tumbling where it is, so that flying off again it rocks and tumbles on from as it lies.
    fn still(&mut self) {
        self.tumble_rate = 0.0;
        self.tumble = self.tip - mth::sin(self.rock) * ROCK_TIP;
    }

    /// `onWater`: whether it has come down onto water: it is in a water block, not above its surface.
    fn on_water(&self, level: &Level) -> bool {
        let p = &self.p;
        let bx = mth::floor_f64(p.x);
        let by = mth::floor_f64(p.y);
        let bz = mth::floor_f64(p.z);
        *level.get_material(bx, by, bz) == material::WATER
            && (*level.get_material(bx, by + 1, bz) == material::WATER
                || p.y < ((by + 1) as f32 - liquid::get_height(level.get_data(bx, by, bz))) as f64 + 0.02)
    }

    /// `state`: 0 flying, 1 lying on the ground, 2 afloat.
    pub fn state(&self) -> i32 {
        if self.afloat {
            2
        } else if self.landed {
            1
        } else {
            0
        }
    }

    /// Its heading and tip, for tests.
    pub fn turn_state(&self) -> (f32, f32) {
        (self.heading, self.tip)
    }
}

impl Particle for FallingLeafParticle {
    fn particle(&self) -> &ParticleBase {
        &self.p
    }

    fn particle_mut(&mut self) -> &mut ParticleBase {
        &mut self.p
    }

    /// Feels the air where the leaf is, before its tick; its tick takes the air's drag on it itself, as it flies,
    /// lies or floats.
    fn drift(&mut self, level: &Level, air: Option<&mut LocalWind>) {
        self.p.submerged = is_under_water(level, self.p.x, self.p.y, self.p.z);
        self.p.feel_air(level, air);
    }

    fn tick(&mut self, level: &mut Level) {
        let p = &mut self.p;
        p.xo = p.x;
        p.yo = p.y;
        p.zo = p.z;
        self.o_heading = self.heading;
        self.o_tip = self.tip;
        let age = p.age;
        p.age += 1;
        if age >= p.lifetime {
            // Blown about for long enough, far off by now: it fades where it is.
            p.remove();
        }
        if *level.get_material(mth::floor_f64(p.x), mth::floor_f64(p.y), mth::floor_f64(p.z)) == material::LAVA {
            p.end_ticks = p.end_ticks.min(4);
            p.remove();
        }
        if self.afloat {
            self.float_on(level);
        } else if self.landed {
            self.lie(level);
        } else {
            self.fly(level);
        }
        if self.landed && !self.p.is_ending() {
            self.rest -= 1;
            if self.rest <= 0 {
                self.p.remove();
            }
        }
    }

    /// Fades in over its first ticks, from the leaves it came from, and thins away when it goes.
    fn alpha(&self, a: f32) -> f32 {
        self.p.alpha_base(a) * min_f((self.p.age as f32 + a) / 3.0, 1.0)
    }

    /// Draws the leaf turned as it is in the air: its length along its heading, tipped up or down by its rocking and
    /// tumbling, its width level across it. Wound to face the camera, whichever of its sides that sees.
    fn render(&mut self, t: &mut Tesselator, view: &ParticleView<'_>, a: f32) {
        let Some(icon) = self.p.sprite.as_ref().and_then(|s| view.icon(s)) else { return };
        let (x, y, z) = interpolated(&self.p, view, a);
        let heading = self.o_heading + (self.heading - self.o_heading) * a;
        let tip = self.o_tip + (self.tip - self.o_tip) * a;
        let cos = mth::cos(heading);
        let sin = mth::sin(heading);
        let up = mth::sin(tip);
        let along = mth::cos(tip);
        let h = self.half;
        // Across its width, level; along its length, tipped.
        let wx = -sin * h;
        let wz = cos * h;
        let lx = cos * along * h;
        let ly = up * h;
        let lz = sin * along * h;
        let u0 = icon.get_u0();
        let u1 = icon.get_u(15.984f32 as f64);
        let v0 = icon.get_v0();
        let v1 = icon.get_v(15.984f32 as f64);
        // The side that faces the camera (at 0, 0, 0 here): the one the winding below shows, length crossed with width.
        let nx = ly * wz;
        let ny = lz * wx - lx * wz;
        let nz = -ly * wx;
        let flip = nx * x + ny * y + nz * z > 0.0;
        // Lit as its upper side is, the side the sun is on (a leaf lets light through, so it glows from below too):
        // lying on the ground, as the ground is; catching the sun and losing it as it tumbles.
        let lit = (if ny < 0.0 { -1.0 } else { 1.0 }) / (h * h);
        use_light(self, t, view.level, a);
        t.normal(nx * lit, ny * lit, nz * lit);
        t.color_fa(self.p.r_col, self.p.g_col, self.p.b_col, self.alpha(a));
        let v = |t: &mut Tesselator, x: f32, y: f32, z: f32, u: f32, vv: f32| {
            t.vertex_uv(x as f64, y as f64, z as f64, u as f64, vv as f64)
        };
        if !flip {
            v(t, x - wx - lx, y - ly, z - wz - lz, u0, v1);
            v(t, x - wx + lx, y + ly, z - wz + lz, u0, v0);
            v(t, x + wx + lx, y + ly, z + wz + lz, u1, v0);
            v(t, x + wx - lx, y - ly, z + wz - lz, u1, v1);
        } else {
            v(t, x + wx - lx, y - ly, z + wz - lz, u1, v1);
            v(t, x + wx + lx, y + ly, z + wz + lz, u1, v0);
            v(t, x - wx + lx, y + ly, z - wz + lz, u0, v0);
            v(t, x - wx - lx, y - ly, z - wz - lz, u0, v1);
        }
        // The particles after it face the camera, lit from all round.
        t.normal(0.0, 0.0, 0.0);
    }

    fn kind_name(&self) -> String {
        "FallingLeafParticle".into()
    }

    fn as_falling_leaf(&self) -> Option<&FallingLeafParticle> {
        Some(self)
    }
}
