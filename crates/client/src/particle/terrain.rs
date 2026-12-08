//! A chip of a block, broken off it or knocked off it by a blow (Java: `client.particle.TerrainParticle`).
//!
//! A flat square facing the camera, as the game's chips always have been, that shows a square of the block's texture
//! where it came from, in the tint of the face there ([`super::block_surface`]): a quarter of it each way, or as much
//! less as the stuff of the block is narrower there, and then the chip is as much narrower; where its square is
//! see-through, the solid texels of the face nearest there. What it is made of decides how it flies ([`weigh`]): a
//! chip of stone flies its arc and bounces, a clod of earth lands with a thud, a scrap of leaf flutters down.

use super::block_surface::{Piece, SEEN_ALPHA, SQUARE};
use super::{
    Particle, ParticleBase, ParticleView, SpriteRef, interpolated, max_d, particle_tick, springiness, use_light,
};
use crate::{particle_deref, particle_entity};
use pc_core::{EntityId, mth};
use pc_render::tesselator::Tesselator;
use pc_render::texture::{AtlasSprite, Icon, TextureAtlas};
use pc_world::block::{Block, blocks};
use pc_world::entity::entity::entity_get_light_color;
use pc_world::ids::block as tile;
use pc_world::level::Level;
use pc_world::light::light_color;
use pc_world::material::{self, Material};
use std::sync::Arc;

/// How hard a break throws its chips, in blocks a tick: each out from the middle of the block at once to three times
/// this (1.2 to 3.6 metres a second), and up besides at [`TOSS`], as the game's chips have always been thrown.
pub const THROW: f32 = 0.06;
/// How fast every chip is tossed up besides, in blocks a tick: 2 metres a second.
pub const TOSS: f32 = 0.1;
/// The share of a break's throw a blow knocks a chip off with, tossed up as high: a fifth.
pub const KNOCK: f32 = 0.2;
/// How long at most a chip flies on past its life while it is still in the air: five seconds.
const FLIES_ON: i32 = 100;
/// Half the width of a chip broken off a block, which keeps it clear of the blocks beside it: its box is 0.2 wide.
pub const HALF_WIDTH: f32 = 0.1;
/// How many ticks a chip takes to go from lit as the face it came from to lit as the lump it is, tumbling.
const TUMBLE_TICKS: f32 = 2.0;

#[derive(Clone, Debug)]
pub struct TerrainParticle {
    p: ParticleBase,
    /// The block it is a chip of, by id.
    tile: i32,
    sprite_icon: Arc<AtlasSprite>,
    /// The square of its texture the chip shows: its top left corner's sixteenths across and down, and for each
    /// sixteenth of the square, row by row, the one it shows, `s | t << 4`, where some show another.
    square_s: i32,
    square_t: i32,
    /// How many sixteenths of its texture the chip shows each way, 1 to [`SQUARE`].
    side: i32,
    texels: Option<Vec<u8>>,
    /// The share of a whole chip's width the chip is.
    width: f32,
    /// What is drawn over that texture where the chip came from (the grass's fringe), its square and its colour.
    over: Option<Arc<AtlasSprite>>,
    over_s: i32,
    over_t: i32,
    over_r: f32,
    over_g: f32,
    over_b: f32,
    /// How strongly the chip glows, 0 to 15.
    glow: i32,
    /// The normal of the face it came from, which its light follows as it breaks off; none for a plant's or a torch's.
    lit_x: f32,
    lit_y: f32,
    lit_z: f32,
    /// How far it has gone, now and a tick ago, from lit as that face (0) to lit as a tumbling lump (1).
    tumbled: f32,
    tumbled_o: f32,
    /// The ticks the chip has flown on past its life, still in the air.
    flown_on: i32,
    /// For the test harness: where the chip was made, and the highest it has been since.
    from_x: f64,
    from_y: f64,
    from_z: f64,
    top_y: f64,
}

particle_deref!(TerrainParticle, p);
particle_entity!(TerrainParticle);

impl TerrainParticle {
    /// A chip of a block, at x, y, z in the world and so fast each way, showing what the piece of the block shows.
    #[allow(clippy::too_many_arguments)]
    pub fn new(
        id: EntityId,
        x: f64,
        y: f64,
        z: f64,
        xd: f64,
        yd: f64,
        zd: f64,
        tile: &'static dyn Block,
        piece: &Piece,
    ) -> Self {
        let mut p = ParticleBase::new(id, x, y, z, 0.0, 0.0, 0.0);
        p.xd = xd;
        p.yd = yd;
        p.zd = zd;
        p.sprite = Some(SpriteRef::Block(piece.sprite.clone()));
        p.r_col = (piece.tint >> 16 & 0xFF) as f32 / 255.0;
        p.g_col = (piece.tint >> 8 & 0xFF) as f32 / 255.0;
        p.b_col = (piece.tint & 0xFF) as f32 / 255.0;
        let lit = mth::sqrt(piece.lit_x * piece.lit_x + piece.lit_y * piece.lit_y + piece.lit_z * piece.lit_z);
        let (lit_x, lit_y, lit_z) =
            if lit > 0.5 { (piece.lit_x / lit, piece.lit_y / lit, piece.lit_z / lit) } else { (0.0, 0.0, 0.0) };
        p.gravity = tile.props().gravity;
        p.size /= 2.0;
        let mut chip = Self {
            p,
            tile: tile.props().id,
            sprite_icon: piece.sprite.clone(),
            square_s: piece.square_s,
            square_t: piece.square_t,
            side: piece.side,
            texels: piece.texels.clone(),
            width: 1.0,
            over: piece.over.clone(),
            over_s: piece.over_s,
            over_t: piece.over_t,
            over_r: (piece.over_tint >> 16 & 0xFF) as f32 / 255.0,
            over_g: (piece.over_tint >> 8 & 0xFF) as f32 / 255.0,
            over_b: (piece.over_tint & 0xFF) as f32 / 255.0,
            glow: piece.glow,
            lit_x,
            lit_y,
            lit_z,
            tumbled: 0.0,
            tumbled_o: 0.0,
            flown_on: 0,
            from_x: x,
            from_y: y,
            from_z: z,
            top_y: y,
        };
        // As narrow as the square it shows, so that its texels are drawn as big as every other chip's.
        chip.scale(chip.side as f32 / SQUARE as f32);
        chip.p.end_ticks = 4;
        chip
    }

    /// `weigh`: a piece of what the block is made of, as big as it is drawn, as a break leaves it: stone, earth and
    /// wood into solid chunks; plants, leaves, wool and fresh snow into torn tufts and clumps, mostly air; redstone
    /// into a pinch of dust, a cobweb into wisps of silk. A chunk bounces as springy as its stuff is.
    fn weigh(&mut self) {
        // Drawn a tenth of its size out from its middle each way.
        let side = 0.2 * self.p.size;
        let m = self.tile().material();
        self.p.bounce = 0.0;
        if self.tile == tile::RED_STONE_DUST {
            self.p.flake_of(0.01, side);
        } else if *m == material::WEB {
            self.p.flake_of(0.02, side);
        } else {
            self.p.chunk_of(density(m), side);
            self.p.bounce = springiness(m);
        }
    }

    /// For the test harness: 0 for a chip lit from all round from the start, 1 for one still lit partly as the face it
    /// came from, 2 for one lit as a tumbling lump.
    pub fn tumbling(&self) -> i32 {
        if self.lit_x == 0.0 && self.lit_y == 0.0 && self.lit_z == 0.0 {
            0
        } else if self.tumbled >= 1.0 {
            2
        } else {
            1
        }
    }

    /// For the test harness: how far the chip has gone across from where it was made, in blocks.
    pub fn spread(&self) -> f64 {
        let dx = self.p.x - self.from_x;
        let dz = self.p.z - self.from_z;
        (dx * dx + dz * dz).sqrt()
    }

    /// For the test harness: how high above where it was made the chip has been, in blocks.
    pub fn rise(&self) -> f64 {
        self.top_y - self.from_y
    }

    /// For the test harness: the texture the chip shows, and with a plus what is drawn over it.
    pub fn texture(&self) -> String {
        match &self.over {
            None => self.sprite_icon.get_name().to_owned(),
            Some(over) => format!("{}+{}", self.sprite_icon.get_name(), over.get_name()),
        }
    }

    /// For the test harness: how many sixteenths of its square the chip shows from elsewhere.
    pub fn filled(&self) -> i32 {
        let Some(texels) = &self.texels else { return 0 };
        texels.iter().enumerate().filter(|(k, t)| **t as i32 != self.own(*k as i32)).count() as i32
    }

    /// The k-th sixteenth of the chip's square, row by row, as `s | t << 4`.
    fn own(&self, k: i32) -> i32 {
        (self.square_s + k % self.side) | ((self.square_t + k / self.side) << 4)
    }

    /// The sixteenth of its texture the k-th of the chip's square shows, row by row, as `s | t << 4` (`shown`).
    fn shown(&self, k: i32) -> i32 {
        match &self.texels {
            Some(t) => t[k as usize] as i32,
            None => self.own(k),
        }
    }

    /// For the test harness (`showsHole`): whether the chip shows a hole, a texel of its square too see-through to be
    /// drawn, where what is drawn over it is no less so.
    pub fn shows_hole(&self, atlas: &TextureAtlas) -> bool {
        for k in 0..self.side * self.side {
            let from = self.shown(k);
            let s = from & 15;
            let t = from >> 4;
            let least = |sprite: &AtlasSprite, s: i32, t: i32| {
                atlas.least_alpha_in(sprite, s as f64, t as f64, (s + 1) as f64, (t + 1) as f64)
            };
            if least(&self.sprite_icon, s, t) >= SEEN_ALPHA {
                continue;
            }
            let os = self.over_s + s - self.square_s;
            let ot = self.over_t + t - self.square_t;
            match &self.over {
                Some(over) if least(over, os, ot) >= SEEN_ALPHA => {}
                _ => return true,
            }
        }
        false
    }

    /// For the test harness: how many sixteenths of its texture the chip shows each way.
    pub fn square_side(&self) -> i32 {
        self.side
    }

    /// The square it shows: its corner's sixteenths across and down, and its side.
    pub fn square(&self) -> (i32, i32, i32) {
        (self.square_s, self.square_t, self.side)
    }

    /// What the chip shows from elsewhere in its square, sixteenth by sixteenth (`s | t << 4`), if it does.
    pub fn texels(&self) -> Option<&[u8]> {
        self.texels.as_deref()
    }

    /// What is drawn over it (the grass's fringe): its texture's name and the corner of its square.
    pub fn over(&self) -> Option<(&str, i32, i32)> {
        self.over.as_ref().map(|o| (o.get_name(), self.over_s, self.over_t))
    }

    /// The corner of the square of what is drawn over it, as kept (0, 0 where nothing is).
    pub fn over_square(&self) -> (i32, i32) {
        (self.over_s, self.over_t)
    }

    /// The texture it shows, by name.
    pub fn sprite_name(&self) -> &str {
        self.sprite_icon.get_name()
    }

    /// How strongly it glows, 0 to 15.
    pub fn glow(&self) -> i32 {
        self.glow
    }

    /// The normal its light follows as it breaks off.
    pub fn lit(&self) -> [f32; 3] {
        [self.lit_x, self.lit_y, self.lit_z]
    }

    /// How far it has gone from lit as its face to lit as a tumbling lump, 0 to 1.
    pub fn tumbled(&self) -> f32 {
        self.tumbled
    }

    /// The block it is a chip of.
    pub fn tile(&self) -> &'static dyn Block {
        blocks().block(self.tile)
    }

    /// Draws the chip's square, r out from its middle each way, facing the camera.
    #[allow(clippy::too_many_arguments)]
    fn draw_square(&self, t: &mut Tesselator, v: &ParticleView<'_>, x: f32, y: f32, z: f32, r: f32) {
        let n = self.side;
        let Some(texels) = &self.texels else {
            square(
                t,
                v,
                &*self.sprite_icon,
                self.square_s,
                self.square_t,
                n,
                [self.p.r_col, self.p.g_col, self.p.b_col],
                x,
                y,
                z,
                r,
            );
            if let Some(over) = &self.over {
                square(t, v, &**over, self.over_s, self.over_t, n, [self.over_r, self.over_g, self.over_b], x, y, z, r);
            }
            return;
        };
        // Some of its square shows texels from elsewhere: texel by texel, each in its place in the square.
        let step = 2.0 / n as f32;
        for k in 0..n * n {
            let from = texels[k as usize] as i32;
            let s = from & 15;
            let tt = from >> 4;
            let a0 = -1.0 + (k % n) as f32 * step;
            let b1 = 1.0 - (k / n) as f32 * step;
            let rgb = [self.p.r_col, self.p.g_col, self.p.b_col];
            texel(t, v, &*self.sprite_icon, s, tt, rgb, x, y, z, r, [a0, a0 + step, b1 - step, b1]);
            if let Some(over) = &self.over {
                let os = (self.over_s + s - self.square_s).clamp(0, 15);
                let ot = (self.over_t + tt - self.square_t).clamp(0, 15);
                let rgb = [self.over_r, self.over_g, self.over_b];
                texel(t, v, &**over, os, ot, rgb, x, y, z, r, [a0, a0 + step, b1 - step, b1]);
            }
        }
    }
}

/// `density`: how dense the stuff of a block is, in kilograms a cubic metre, in the chunks a break leaves; for what
/// tears rather than cracks, the tuft, sprig or clump as a whole, air and all.
fn density(m: &Material) -> f32 {
    if *m == material::METAL {
        7800.0
    } else if *m == material::STONE {
        2600.0
    } else if *m == material::GLASS {
        2500.0
    } else if *m == material::PISTON {
        2000.0
    } else if *m == material::CLAY {
        1800.0
    } else if *m == material::SAND {
        1600.0
    } else if *m == material::DIRT || *m == material::GRASS {
        1300.0
    } else if *m == material::EXPLOSIVE {
        1200.0
    } else if *m == material::CACTUS {
        950.0
    } else if *m == material::ICE {
        920.0
    } else if *m == material::VEGETABLE {
        800.0
    } else if *m == material::WOOD {
        600.0
    } else if *m == material::CAKE {
        400.0
    } else if *m == material::SNOW {
        // Snow packed hard into a block.
        350.0
    } else if *m == material::TOP_SNOW || *m == material::CLOTH {
        // A clump of fresh snow; a tuft torn off a block of felted wool.
        100.0
    } else if *m == material::SPONGE || *m == material::PLANT {
        // A torn tuft of fresh blades and stems, loosely bunched: about 60 grams a litre.
        60.0
    } else if *m == material::LEAVES {
        // A sprig of leaves on its twig, more air between them than a tuft of grass.
        40.0
    } else {
        // Torches, rails, levers and the like: wood and iron and stone.
        1000.0
    }
}

/// `square`: draws a square of a texture side sixteenths each way from s, t on the chip: short of its far edges by a
/// hair, that they never read the texel past them.
#[allow(clippy::too_many_arguments)]
fn square(
    t: &mut Tesselator,
    v: &ParticleView<'_>,
    icon: &dyn Icon,
    s: i32,
    tt: i32,
    side: i32,
    rgb: [f32; 3],
    x: f32,
    y: f32,
    z: f32,
    r: f32,
) {
    let st = [s as f32, (s + side) as f32 - 0.004, tt as f32, (tt + side) as f32 - 0.004];
    part(t, v, icon, st, rgb, x, y, z, r, [-1.0, 1.0, -1.0, 1.0]);
}

/// `texel`: draws the sixteenth s, t of a texture on part of the chip, within half a pixel of its edges, so that
/// beside a sixteenth from elsewhere it does not take on the colour of the one beside it in the texture.
#[allow(clippy::too_many_arguments)]
fn texel(
    t: &mut Tesselator,
    v: &ParticleView<'_>,
    icon: &dyn Icon,
    s: i32,
    tt: i32,
    rgb: [f32; 3],
    x: f32,
    y: f32,
    z: f32,
    r: f32,
    ab: [f32; 4],
) {
    let hs = 8.0 / icon.get_width().max(1) as f32;
    let ht = 8.0 / icon.get_height().max(1) as f32;
    let st = [s as f32 + hs, (s + 1) as f32 - hs, tt as f32 + ht, (tt + 1) as f32 - ht];
    part(t, v, icon, st, rgb, x, y, z, r, ab);
}

/// `part`: draws part of the chip, a square facing the camera r out from its middle each way: from a0 to a1 across it
/// and b0 to b1 up it, each -1 to 1, showing a texture from s0 to s1 sixteenths across and t0 to t1 down, upright.
#[allow(clippy::too_many_arguments)]
fn part(
    t: &mut Tesselator,
    v: &ParticleView<'_>,
    icon: &dyn Icon,
    st: [f32; 4],
    rgb: [f32; 3],
    x: f32,
    y: f32,
    z: f32,
    r: f32,
    ab: [f32; 4],
) {
    let [s0, s1, t0, t1] = st;
    let [a0, a1, b0, b1] = ab;
    let u0 = icon.get_u(s0 as f64);
    let u1 = icon.get_u(s1 as f64);
    let v0 = icon.get_v(t0 as f64);
    let v1 = icon.get_v(t1 as f64);
    let (xa, ya, za, xa2, za2) = (v.xa, v.ya, v.za, v.xa2, v.za2);
    t.color_f(rgb[0], rgb[1], rgb[2]);
    let mut corner = |a: f32, b: f32, u: f32, vv: f32| {
        t.vertex_uv(
            (x + (a * xa + b * xa2) * r) as f64,
            (y + b * ya * r) as f64,
            (z + (a * za + b * za2) * r) as f64,
            u as f64,
            vv as f64,
        )
    };
    corner(a0, b0, u0, v1);
    corner(a0, b1, u0, v0);
    corner(a1, b1, u1, v0);
    corner(a1, b0, u1, v1);
}

impl Particle for TerrainParticle {
    fn particle(&self) -> &ParticleBase {
        &self.p
    }

    fn particle_mut(&mut self) -> &mut ParticleBase {
        &mut self.p
    }

    /// `scale`: smaller by the share given, on what it is already: its box too, round its middle where it is, so that
    /// a small one lies on what it falls on; and it weighs as little as it is big.
    fn scale(&mut self, scale: f32) {
        self.width *= scale;
        self.p.size *= scale;
        let w = 0.2 * self.width;
        self.p.set_size(w, w);
        self.p.height_offset = self.p.bb_height / 2.0;
        let (x, y, z) = (self.p.x, self.p.y, self.p.z);
        self.p.set_pos(x, y, z);
        self.weigh();
    }

    /// A chip lasts its life and then goes, shrinking away; but one still flying when its life is up flies on until
    /// it comes down on something (no longer than [`FLIES_ON`]).
    fn tick(&mut self, level: &mut Level) {
        if self.p.age >= self.p.lifetime && self.flown_on < FLIES_ON && !self.p.is_ending() && !self.p.lying() {
            self.p.lifetime = self.p.age + 1;
            self.flown_on += 1;
        }
        particle_tick(self, level);
        self.tumbled_o = self.tumbled;
        self.tumbled = super::min_f(self.tumbled + 1.0 / TUMBLE_TICKS, 1.0);
        self.top_y = max_d(self.top_y, self.p.y);
    }

    /// The light the chip is drawn in where it is; glowing as the face it came from did, where its square shines.
    fn get_light_color(&self, level: &Level, _a: f32) -> i32 {
        let light = entity_get_light_color(&self.p, level);
        if self.glow > 0 { light_color::glowing(light, self.glow) } else { light }
    }

    fn get_particle_texture(&self) -> i32 {
        1
    }

    fn render(&mut self, t: &mut Tesselator, view: &ParticleView<'_>, a: f32) {
        let r = 0.1 * self.p.size * self.shrink(a);
        let (x, y, z) = interpolated(&self.p, view, a);
        use_light(self, t, view.level, a);
        // Lit as the face it came from, going over to lit from all round as it tumbles: a normal as much shorter, down
        // to half, says how much (facedBy in frame.wgsl). What is drawn after it, lit from all round again.
        let tumbled = self.tumbled_o + (self.tumbled - self.tumbled_o) * a;
        let faced = if tumbled >= 1.0 { 0.0 } else { 0.5 + 0.45 * (1.0 - tumbled) };
        t.normal(self.lit_x * faced, self.lit_y * faced, self.lit_z * faced);
        self.draw_square(t, view, x, y, z, r);
        t.normal(0.0, 0.0, 0.0);
    }

    fn kind_name(&self) -> String {
        let name = match &self.tile().props().description_id {
            Some(n) => n.strip_prefix("tile.").unwrap_or(n).to_owned(),
            None => format!("#{}", self.tile),
        };
        format!("TerrainParticle {name}")
    }

    fn as_terrain(&self) -> Option<&TerrainParticle> {
        Some(self)
    }
}
