//! The light on the world (Java: `client.renderer.WorldLight`). Every surface carries its sky and block light (see
//! `pc_world::light::light_color`) and, if it has one, the way it faces; the shaders light it from those
//! (`assets/shaders/include/lighting.wgsl`): the whole sky from above, the sun or the moon from its direction where the
//! sky is open enough to see it, and the warm light of torches, fire and lava, all coloured for the time of day, the
//! weather and the moon. This works out, once a frame, what the shaders light by ([`WorldLight::update`]), and gives
//! the same light to the few things the game colours itself: the fog in caves, the murk under water, an entity's
//! shadow ([`WorldLight::color_at`]).
//!
//! The Java kept the instance in a static for its static helpers (`colorOf`, `luminance`); here they are methods.
//! What the Java read through `mc` (the level, the camera entity, the Brightness option) comes as [`LightView`] and
//! the `nether` argument of [`WorldLight::update`].

use crate::gpu::{FrameUniforms, RenderSystem};
use crate::sky::WorldLightColor;
use crate::sky::atmosphere::Atmosphere;
use crate::sky::sky_math::{luminance, mix, set, smooth};
use pc_world::block::blocks;
use pc_world::light::light_color;

/// How much of the sky's light on an upward face at noon comes from the whole sky; the rest is the sun's.
const AMBIENT_SHARE: f32 = 0.62;
const DIRECT_SHARE: f32 = 1.0 - AMBIENT_SHARE;

/// What [`WorldLight::update`] reads of the game besides the atmosphere: the Brightness option and what the camera
/// entity is in (the Java read `mc.options.gamma` and `cameraTargetPlayer.isUnderLiquid`). The client fills it in;
/// until it has a player (WP13) it is the defaults: no brightness lift, in the open air.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct LightView {
    /// `options.gamma`, 0 to 1.
    pub gamma: f32,
    /// `isUnderLiquid(Material.water)`.
    pub under_water: bool,
    /// `isUnderLiquid(Material.lava)`.
    pub under_lava: bool,
}

/// What [`WorldLight::update`] reads of the atmosphere once it is prepared for the frame: the sun's height and
/// direction, the moon's light, the rain, the sky's light and colour overhead, how far the sky light is dimmed, and the
/// torches' flicker.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct AtmosphereLight {
    pub sun_height: f32,
    pub sun_x: f32,
    pub sun_y: f32,
    pub sun_z: f32,
    pub moon_light: f32,
    pub rain: f32,
    pub sky_light: [f32; 3],
    pub zenith: [f32; 3],
    pub sky_darken: f32,
    pub flicker: f32,
}

impl AtmosphereLight {
    pub fn of(atmosphere: &Atmosphere) -> Self {
        Self {
            sun_height: atmosphere.sun_height,
            sun_x: atmosphere.sun_x,
            sun_y: atmosphere.sun_y,
            sun_z: atmosphere.sun_z,
            moon_light: atmosphere.moon_light,
            rain: atmosphere.rain,
            sky_light: atmosphere.sky_light,
            zenith: atmosphere.zenith,
            sky_darken: atmosphere.sky_darken,
            flicker: atmosphere.get_flicker(),
        }
    }
}

/// See the module documentation.
#[derive(Clone, Debug, PartialEq)]
pub struct WorldLight {
    /// What the frame is lit for, beyond the atmosphere: set by the client before [`Self::update`].
    pub view: LightView,
    sky_ambient: [f32; 3],
    sun_light: [f32; 3],
    ambient_floor: [f32; 3],
    tint: [f32; 3],
    light_x: f32,
    light_y: f32,
    light_z: f32,
    darken: f32,
    flicker: f32,
    nether: bool,
    gamma: f32,
}

impl Default for WorldLight {
    fn default() -> Self {
        Self::new()
    }
}

impl WorldLight {
    /// The light as the Java constructor left it: white sky light, no sun, lit from straight up, until the first
    /// [`Self::update`].
    pub fn new() -> Self {
        Self {
            view: LightView::default(),
            sky_ambient: [1.0, 1.0, 1.0],
            sun_light: [0.0; 3],
            ambient_floor: [0.04, 0.045, 0.06],
            tint: [1.0, 1.0, 1.0],
            light_x: 0.0,
            light_y: 1.0,
            light_z: 0.0,
            darken: 0.0,
            flicker: 1.0,
            nether: false,
            gamma: 0.0,
        }
    }

    // ------------------------------------------------------------------------------------------------ the frame

    /// Works out the light for the frame about to be drawn and writes it into the frame's uniforms (`update`): the
    /// atmosphere must be prepared for the frame already. `nether` is the level's `dimension.hasCeiling`. The Java
    /// did nothing without a level or a camera entity; the caller then leaves this out.
    pub fn update(&mut self, atmosphere: &Atmosphere, nether: bool, frame: &mut FrameUniforms) {
        self.update_from(&AtmosphereLight::of(atmosphere), nether, frame);
    }

    /// [`Self::update`] from what it reads of the atmosphere.
    pub fn update_from(&mut self, atmosphere: &AtmosphereLight, nether: bool, frame: &mut FrameUniforms) {
        self.nether = nether;
        self.flicker = 1.0 + atmosphere.flicker * 0.1;
        self.darken = atmosphere.sky_darken;
        self.gamma = self.view.gamma;
        set(
            &mut self.ambient_floor,
            if self.nether { 0.13 } else { 0.04 },
            if self.nether { 0.06 } else { 0.045 },
            if self.nether { 0.045 } else { 0.06 },
        );
        set(&mut self.tint, 1.0, 1.0, 1.0);
        if self.view.under_water {
            set(&mut self.tint, 0.72, 0.9, 1.0);
        } else if self.view.under_lava {
            set(&mut self.tint, 1.0, 0.7, 0.5);
        }

        // The sun lights the world from its direction until it touches the horizon, then the moon takes over, weaker
        // and weaker with its phase; clouds hide both, and what they hide comes back softly from the whole sky.
        let h = atmosphere.sun_height;
        let (direct, sign) = if h >= 0.0 {
            (smooth(-0.02, 0.08, h), 1.0)
        } else {
            (smooth(-0.02, 0.08, -h) * atmosphere.moon_light * 0.5, -1.0)
        };
        self.light_x = atmosphere.sun_x * sign;
        self.light_y = atmosphere.sun_y * sign;
        self.light_z = atmosphere.sun_z * sign;
        let clear = 1.0 - atmosphere.rain * 0.9;
        let sky = atmosphere.sky_light;
        // The shade is a little bluer than the sunlight, the sky being blue.
        let sky_lum = luminance(&atmosphere.zenith).max(0.02);
        let ambient = AMBIENT_SHARE + DIRECT_SHARE * (1.0 - clear) * 0.7;
        for i in 0..3 {
            let sky_tint = mix(1.0, (atmosphere.zenith[i] / sky_lum).min(1.6), 0.22);
            self.sky_ambient[i] = sky[i] * sky_tint * ambient;
        }

        set(&mut self.sun_light, sky[0] * 1.04, sky[1], sky[2] * 0.93);
        let sun = DIRECT_SHARE * direct * clear;
        for c in &mut self.sun_light {
            *c *= sun;
        }

        frame.set_rgb(FrameUniforms::SKY_AMBIENT, self.sky_ambient, self.darken);
        frame.set_rgb(FrameUniforms::SUN_LIGHT, self.sun_light, self.flicker);
        frame.set(
            FrameUniforms::LIGHT_DIR,
            self.light_x,
            self.light_y,
            self.light_z,
            if self.nether { 1.0 } else { 0.0 },
        );
        frame.set_rgb(FrameUniforms::AMBIENT_FLOOR, self.ambient_floor, self.gamma);
        frame.set_rgb(FrameUniforms::TINT, self.tint, 0.0);
    }

    /// The colour of light at a sky and block light level, 0 to 15 each with fractions, on something lit from all
    /// round, as the shaders work it out (lighting.wgsl's `worldLight` with no normal): for the fog, the water and
    /// anything else coloured by the light where the camera is (`colorAt`).
    pub fn color_at(&self, sky: f32, block: f32) -> [f32; 3] {
        let sky_br = curve(clamp((sky - self.darken) / 15.0));
        let direct = 0.5 + 0.5 * self.light_y.max(0.0);
        let t = clamp((sky - 11.5) / 3.5);
        let sun_seen = t * t * (3.0 - 2.0 * t);
        let b = clamp(block / 15.0);
        let near = b * b;
        let block_br = curve(b) * self.flicker;
        let block_light = if self.nether {
            [block_br * 1.05, block_br * (0.62 + 0.28 * near), block_br * (0.36 + 0.36 * near)]
        } else {
            [block_br, block_br * (0.7 + 0.22 * near), block_br * (0.42 + 0.38 * near)]
        };

        let mut color = [0.0; 3];
        for i in 0..3 {
            let s = (sky_br * (self.sky_ambient[i] + self.sun_light[i] * direct * sun_seen)).min(1.0);
            let mut c = 1.0 - (1.0 - s) * (1.0 - block_light[i].min(1.0));
            c += self.ambient_floor[i] * (1.0 - c);
            c *= self.tint[i];
            if self.gamma > 0.0 {
                c = brightness_lift(c, self.gamma);
            }
            color[i] = c;
        }
        color
    }

    /// The colour of a light, a packed `LightColor`, on something lit from all round, this frame (`colorOf`).
    pub fn color_of(&self, light: i32) -> [f32; 3] {
        self.color_at((light >> 16 & 0xFF) as f32 / 16.0, (light & 0xFF) as f32 / 16.0)
    }

    /// How bright a light looks, 0 to 1, for things that fade with the light rather than take its colour (an entity's
    /// shadow, the screen's edges in the dark) (`luminance`).
    pub fn luminance(&self, light: i32) -> f32 {
        let c = self.color_of(light);
        (c[0] * 0.3 + c[1] * 0.59 + c[2] * 0.11).min(1.0)
    }

    // ------------------------------------------------------------------------------------------------ drawing in it

    /// Lights what is drawn next by the world's light, until [`Self::turn_off`]: the world, entities, particles, the
    /// held item (`turnOn`).
    pub fn turn_on(rs: &mut RenderSystem) {
        rs.set_world_lighting(true);
        rs.set_light(light_color::FULL_BRIGHT);
    }

    pub fn turn_off(rs: &mut RenderSystem) {
        rs.set_world_lighting(false);
    }

    /// Stops lighting by the world's light, for something that shines by itself (lightning, a name tag, a flashing
    /// TNT block), and tells whether it was on, to hand to [`Self::resume`] afterwards (`suspend`).
    pub fn suspend(rs: &mut RenderSystem) -> bool {
        let was_on = rs.is_world_lighting();
        if was_on {
            rs.set_world_lighting(false);
        }
        was_on
    }

    pub fn resume(rs: &mut RenderSystem, was_on: bool) {
        if was_on {
            rs.set_world_lighting(true);
        }
    }

    /// Whether things drawn now are lit by the world's light (`isOn`).
    pub fn is_on(rs: &RenderSystem) -> bool {
        rs.is_world_lighting()
    }

    /// The light that what is drawn next without a light of its own is lit by (an entity, the held item): a packed
    /// `LightColor`. Set it again before each such thing (`setLight`).
    pub fn set_light(rs: &mut RenderSystem, light: i32) {
        rs.set_light(light);
    }

    /// The light set by [`Self::set_light`] (`getLight`).
    pub fn get_light(rs: &RenderSystem) -> i32 {
        rs.get_light()
    }

    /// The light to draw an item in as a flat sprite, held or lying on the ground: the given light, shining by itself
    /// if the item is a block that gives off light (a torch shines in its flame, as its texture's emission map says).
    /// `item` is the stack's id, if there is a stack (`forItem`). An item drawn as a block finds the faces that shine
    /// itself (`BlockRenderer::render_tile`).
    pub fn for_item(light: i32, item: Option<i32>) -> i32 {
        match item {
            Some(id) if (0..256).contains(&id) && blocks().light_emission[id as usize] > 0 => {
                light_color::glowing(light, blocks().light_emission[id as usize])
            }
            _ => light,
        }
    }

    /// Sets up the light an entity is drawn in: the light where it is (`entity.getLightColor(a)`), and its own fire's
    /// if it is burning (`forEntity`).
    pub fn for_entity(rs: &mut RenderSystem, entity_light: i32, on_fire: bool) {
        let mut light = entity_light;
        if on_fire {
            light = light_color::max(light, light_color::pack(0, 15));
        }
        rs.set_light(light);
    }
}

impl WorldLightColor for WorldLight {
    fn color_at(&self, sky: f32, block: f32) -> [f32; 3] {
        WorldLight::color_at(self, sky, block)
    }
}

/// How bright a light level looks, 0 to 1 for levels 0 to 15: the shape of b1.7.3's light, without its floor.
fn curve(f: f32) -> f32 {
    f / ((1.0 - f) * 3.0 + 1.0)
}

fn clamp(v: f32) -> f32 {
    if v < 0.0 {
        0.0
    } else if v > 1.0 {
        1.0
    } else {
        v
    }
}

/// The Brightness option: 0 leaves a colour as it is, 1 lifts the dark as far as it goes.
fn brightness_lift(c: f32, g: f32) -> f32 {
    let inv = 1.0 - c.min(1.0);
    c * (1.0 - g) + (1.0 - inv * inv * inv * inv) * g
}
