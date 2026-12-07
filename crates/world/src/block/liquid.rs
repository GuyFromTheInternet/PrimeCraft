//! `world.level.tile.LiquidTile`: the base of water and lava, flowing and still: shape, textures, light, the flow
//! direction the renderer and entities read, the push of the flow, lava hardening where it meets water, and the
//! sounds and particles.

use super::{Block, BlockProps, Icon, tile_should_render_face};
use crate::ids::block as tile;
use crate::level::{Level, LevelSource};
use crate::material::{self, Material};
use pc_core::mth;
use pc_core::{Aabb, JavaRandom};

/// The `LiquidTile` constructor: full shape (with Java's zero offsets), ticking.
pub fn liquid_props(id: i32, material: &'static Material) -> BlockProps {
    let yo = 0.0f32;
    let e = 0.0f32;
    BlockProps::new(id, material, false)
        .set_shape(0.0 + e, 0.0 + yo, 0.0 + e, 1.0 + e, 1.0 + yo, 1.0 + e)
        .set_ticking(true)
}

/// `LiquidTile.getHeight`: how much of the block a liquid of depth `d` leaves empty, in ninths (falling liquid counts
/// as depth 0).
pub fn get_height(d: i32) -> f32 {
    let d = if d >= 8 { 0 } else { d };
    (d + 1) as f32 / 9.0
}

/// `getRenderedDepth`: the depth of this liquid at a place, falling liquid as 0, or -1 for another material.
pub fn liquid_get_rendered_depth(material: &Material, level: &dyn LevelSource, x: i32, y: i32, z: i32) -> i32 {
    if *level.get_material(x, y, z) != *material {
        return -1;
    }
    let d = level.get_data(x, y, z);
    if d >= 8 { 0 } else { d }
}

/// `LiquidTile.hasSolidSide`.
pub fn liquid_has_solid_side(material: &Material, level: &dyn LevelSource, x: i32, y: i32, z: i32, face: i32) -> bool {
    let m = level.get_material(x, y, z);
    if *m == *material || *m == material::ICE {
        false
    } else if face == 1 {
        true
    } else {
        m.is_solid()
    }
}

/// `LiquidTile.flow`: the way the liquid at a place flows, a unit vector (or zero), in double arithmetic step for step
/// as Java's, with `Mth.sqrt`'s float square roots.
pub fn liquid_flow(material: &Material, level: &dyn LevelSource, x: i32, y: i32, z: i32) -> [f64; 3] {
    let mut fx = 0.0f64;
    let mut fy = 0.0f64;
    let mut fz = 0.0f64;
    let mid = liquid_get_rendered_depth(material, level, x, y, z);
    for d in 0..4 {
        let mut xt = x;
        let yt = y;
        let mut zt = z;
        if d == 0 {
            xt -= 1;
        }
        if d == 1 {
            zt -= 1;
        }
        if d == 2 {
            xt += 1;
        }
        if d == 3 {
            zt += 1;
        }
        let mut t = liquid_get_rendered_depth(material, level, xt, yt, zt);
        if t < 0 {
            if !level.get_material(xt, yt, zt).blocks_motion() {
                t = liquid_get_rendered_depth(material, level, xt, yt - 1, zt);
                if t >= 0 {
                    let dir = t - (mid - 8);
                    fx += ((xt - x) * dir) as f64;
                    fy += ((yt - y) * dir) as f64;
                    fz += ((zt - z) * dir) as f64;
                }
            }
        } else if t >= 0 {
            let dir = t - mid;
            fx += ((xt - x) * dir) as f64;
            fy += ((yt - y) * dir) as f64;
            fz += ((zt - z) * dir) as f64;
        }
    }
    if level.get_data(x, y, z) >= 8 {
        let side = |x: i32, y: i32, z: i32, face: i32| liquid_has_solid_side(material, level, x, y, z, face);
        let ok = side(x, y, z - 1, 2)
            || side(x, y, z + 1, 3)
            || side(x - 1, y, z, 4)
            || side(x + 1, y, z, 5)
            || side(x, y + 1, z - 1, 2)
            || side(x, y + 1, z + 1, 3)
            || side(x - 1, y + 1, z, 4)
            || side(x + 1, y + 1, z, 5);
        if ok {
            let dist = mth::sqrt_f64(fx * fx + fy * fy + fz * fz) as f64;
            if dist < 1.0E-4 {
                fx = 0.0;
                fy = 0.0;
                fz = 0.0;
            } else {
                fx /= dist;
                fy /= dist;
                fz /= dist;
            }
            fx += 0.0;
            fy += -6.0;
            fz += 0.0;
        }
    }
    let dist = mth::sqrt_f64(fx * fx + fy * fy + fz * fz) as f64;
    if dist < 1.0E-4 { [0.0, 0.0, 0.0] } else { [fx / dist, fy / dist, fz / dist] }
}

/// `LiquidTile.getSlopeAngle`: the angle the surface texture flows at, or -1000 where the liquid lies still. `m` is
/// water or lava. WP14: Java's `Math.atan2` is fdlibm's; check the last bit against it when the renderer lands.
pub fn get_slope_angle(level: &dyn LevelSource, x: i32, y: i32, z: i32, m: &Material) -> f64 {
    let flow = liquid_flow(m, level, x, y, z);
    if flow[0] == 0.0 && flow[2] == 0.0 { -1000.0 } else { flow[2].atan2(flow[0]) - std::f64::consts::FRAC_PI_2 }
}

/// `LiquidTile.getTickDelay`.
pub fn liquid_get_tick_delay(material: &Material) -> i32 {
    if *material == material::WATER {
        5
    } else if *material == material::LAVA {
        30
    } else {
        0
    }
}

/// The still and flowing textures of a liquid: `<name>_still` and `<name>_flow`.
pub fn liquid_icons(material: &Material) -> (Icon, Icon) {
    if *material == material::LAVA {
        (Icon::new("lava_still"), Icon::new("lava_flow"))
    } else {
        (Icon::new("water_still"), Icon::new("water_flow"))
    }
}

/// Implements `LiquidTile`'s overrides, for flowing and still liquids.
macro_rules! liquid_methods {
    () => {
        fn get_color_at(&self, _level: &dyn LevelSource, _x: i32, _y: i32, _z: i32) -> i32 {
            16777215
        }

        fn get_texture(&self, face: i32) -> Icon {
            let (still, flow) = $crate::block::liquid::liquid_icons(self.props.material);
            if face != 0 && face != 1 { flow } else { still }
        }

        fn is_cube_shaped(&self) -> bool {
            false
        }

        fn is_solid_render(&self) -> bool {
            false
        }

        fn may_pick_data(&self, data: i32, liquid: bool) -> bool {
            liquid && data == 0
        }

        fn has_solid_side(&self, level: &dyn LevelSource, x: i32, y: i32, z: i32, face: i32) -> bool {
            $crate::block::liquid::liquid_has_solid_side(self.props.material, level, x, y, z, face)
        }

        fn should_render_face(
            &self,
            level: &dyn LevelSource,
            x: i32,
            y: i32,
            z: i32,
            face: i32,
            shape: &pc_core::Aabb,
        ) -> bool {
            $crate::block::liquid::liquid_should_render_face(self, level, x, y, z, face, shape)
        }

        fn get_aabb(&self, _level: &dyn LevelSource, _x: i32, _y: i32, _z: i32) -> Option<pc_core::Aabb> {
            None
        }

        fn get_render_shape(&self) -> i32 {
            4
        }

        fn get_tick_delay(&self) -> i32 {
            $crate::block::liquid::liquid_get_tick_delay(self.props.material)
        }

        fn get_brightness(&self, level: &dyn LevelSource, x: i32, y: i32, z: i32) -> f32 {
            let a = level.get_brightness(x, y, z);
            let b = level.get_brightness(x, y + 1, z);
            if a > b { a } else { b }
        }

        fn get_light_color(&self, level: &dyn LevelSource, x: i32, y: i32, z: i32) -> i32 {
            $crate::light::light_color::max(level.get_light_color(x, y, z, 0), level.get_light_color(x, y + 1, z, 0))
        }

        fn get_render_layer(&self) -> i32 {
            if *self.props.material == $crate::material::WATER { 1 } else { 0 }
        }

        fn get_resource(&self, _data: i32, _random: &mut pc_core::JavaRandom) -> i32 {
            0
        }

        fn get_resource_count(&self, _random: &mut pc_core::JavaRandom) -> i32 {
            0
        }

        /// The flow pushes what is in it: its direction is added to `current`.
        fn handle_entity_inside(
            &self,
            level: &mut $crate::level::Level,
            x: i32,
            y: i32,
            z: i32,
            _entity: &mut dyn $crate::entity::Entity,
            current: &mut pc_core::Vec3,
        ) {
            let flow = $crate::block::liquid::liquid_flow(self.props.material, level, x, y, z);
            current.x += flow[0];
            current.y += flow[1];
            current.z += flow[2];
        }

        fn animate_tick(
            &self,
            level: &mut $crate::level::Level,
            x: i32,
            y: i32,
            z: i32,
            random: &mut pc_core::JavaRandom,
        ) {
            $crate::block::liquid::liquid_animate_tick(self, level, x, y, z, random);
        }
    };
}
pub(crate) use liquid_methods;

/// `LiquidTile.shouldRenderFace`.
pub fn liquid_should_render_face<B: Block + ?Sized>(
    b: &B,
    level: &dyn LevelSource,
    x: i32,
    y: i32,
    z: i32,
    face: i32,
    shape: &Aabb,
) -> bool {
    let m = level.get_material(x, y, z);
    if *m == *b.props().material || *m == material::ICE {
        false
    } else if face == 1 {
        true
    } else {
        tile_should_render_face(b, level, x, y, z, face, shape)
    }
}

/// `getDepth`: the data of this liquid at a place, or -1 for another material.
pub fn liquid_get_depth(material: &Material, level: &Level, x: i32, y: i32, z: i32) -> i32 {
    if *level.get_material(x, y, z) != *material { -1 } else { level.get_data(x, y, z) }
}

/// `updateLiquid`: lava with water beside or above it hardens, to obsidian where it is a source and to cobblestone
/// where it is shallow (depth 1-4); deeper flowing lava stays but fizzes all the same.
pub fn liquid_update_liquid<B: Block + ?Sized>(b: &B, level: &mut Level, x: i32, y: i32, z: i32) {
    if level.get_tile(x, y, z) != b.props().id || *b.props().material != material::LAVA {
        return;
    }
    let water = *level.get_material(x, y, z - 1) == material::WATER
        || *level.get_material(x, y, z + 1) == material::WATER
        || *level.get_material(x - 1, y, z) == material::WATER
        || *level.get_material(x + 1, y, z) == material::WATER
        || *level.get_material(x, y + 1, z) == material::WATER;
    if water {
        let data = level.get_data(x, y, z);
        if data == 0 {
            level.set_tile(x, y, z, tile::OBSIDIAN);
        } else if data <= 4 {
            level.set_tile(x, y, z, tile::STONE_BRICK);
        }
        liquid_fizz(level, x, y, z);
    }
}

/// `fizz`: a hiss and smoke. The smoke's places come from `Math.random()`, which PrimeCraft left unseeded even in
/// exact runs: here a generator of its own, so the shared one ([`pc_core::randoms::random`]) draws what Java's would.
pub fn liquid_fizz(level: &mut Level, x: i32, y: i32, z: i32) {
    let pitch = 2.6f32 + (level.random.next_float() - level.random.next_float()) * 0.8;
    level.play_sound(
        (x as f32 + 0.5) as f64,
        (y as f32 + 0.5) as f64,
        (z as f32 + 0.5) as f64,
        "random.fizz",
        0.5,
        pitch,
    );
    for _ in 0..8 {
        let px = x as f64 + math_random();
        let pz = z as f64 + math_random();
        level.add_particle("largesmoke", px, y as f64 + 1.2, pz, 0.0, 0.0, 0.0);
    }
}

/// `Math.random()` where PrimeCraft kept it: a generator seeded from the clock.
fn math_random() -> f64 {
    thread_local! {
        static MATH_RANDOM: std::cell::RefCell<JavaRandom> = std::cell::RefCell::new(JavaRandom::from_entropy());
    }
    MATH_RANDOM.with(|r| r.borrow_mut().next_double())
}

/// `LiquidTile.animateTick`: now and then flowing water gurgles, and lava under open air spits.
pub fn liquid_animate_tick<B: Block + ?Sized>(
    b: &B,
    level: &mut Level,
    x: i32,
    y: i32,
    z: i32,
    random: &mut JavaRandom,
) {
    let material = b.props().material;
    if *material == material::WATER && random.next_int_bounded(64) == 0 {
        let d = level.get_data(x, y, z);
        if d > 0 && d < 8 {
            let volume = random.next_float() * 0.25 + 0.75;
            let pitch = random.next_float() * 1.0 + 0.5;
            let (sx, sy, sz) = ((x as f32 + 0.5) as f64, (y as f32 + 0.5) as f64, (z as f32 + 0.5) as f64);
            level.play_sound(sx, sy, sz, "liquid.water", volume, pitch);
        }
    }
    if *material == material::LAVA
        && *level.get_material(x, y + 1, z) == material::AIR
        && !level.is_solid_render_tile(x, y + 1, z)
        && random.next_int_bounded(100) == 0
    {
        // `x + nextFloat()` is a float sum; `y + yy1` a double one.
        let xx = (x as f32 + random.next_float()) as f64;
        let yy = y as f64 + b.get_default_shape().y1;
        let zz = (z as f32 + random.next_float()) as f64;
        level.add_particle("lava", xx, yy, zz, 0.0, 0.0, 0.0);
    }
}
