//! `world.level.tile.FireTile`: fire, and the odds that it catches on (`flameOdds`) and burns up (`burnOdds`) each
//! block. It ages, spreads to the air beside flammable blocks, burns them up, goes out in rain, and burns forever on
//! netherrack.

use super::blocks;
use super::portal::PortalBlock;
use super::{Block, BlockProps};
use crate::ids::block as ids;
use crate::level::Level;
use crate::level::LevelSource;
use crate::material;
use pc_core::Aabb;
use pc_core::JavaRandom;

pub struct FireBlock {
    props: BlockProps,
    flame_odds: [i32; 256],
    burn_odds: [i32; 256],
}

impl FireBlock {
    /// The constructor and `init()` together: Java filled the odds in `init`, which `Tile`'s static block called once
    /// every block existed. The ids are constants here, so the constructor can.
    pub fn new(id: i32) -> Self {
        let mut fire = FireBlock {
            props: BlockProps::new(id, &material::FIRE, false).set_ticking(true),
            flame_odds: [0; 256],
            burn_odds: [0; 256],
        };
        fire.set_flammable(ids::WOOD, 5, 20);
        fire.set_flammable(ids::FENCE, 5, 20);
        fire.set_flammable(ids::STAIRS_WOOD, 5, 20);
        fire.set_flammable(ids::TREE_TRUNK, 5, 5);
        fire.set_flammable(ids::LEAVES, 30, 60);
        fire.set_flammable(ids::BOOKSHELF, 30, 20);
        fire.set_flammable(ids::TNT, 15, 100);
        fire.set_flammable(ids::TALLGRASS, 60, 100);
        fire.set_flammable(ids::CLOTH, 30, 60);
        fire
    }

    fn set_flammable(&mut self, id: i32, flame_odds: i32, burn_odds: i32) {
        self.flame_odds[id as usize] = flame_odds;
        self.burn_odds[id as usize] = burn_odds;
    }

    /// `flameOdds`: how readily fire catches on to a block, by id.
    pub fn flame_odds(&self, id: i32) -> i32 {
        self.flame_odds[id as usize & 255]
    }

    /// `burnOdds`: how readily fire burns a block up, by id.
    pub fn burn_odds(&self, id: i32) -> i32 {
        self.burn_odds[id as usize & 255]
    }

    /// `textureName + "_layer_" + layer`: the two flame textures the renderer layers.
    pub const LAYERS: [&str; 2] = ["fire_layer_0", "fire_layer_1"];

    /// `canBurn`: fire catches on to the block here.
    pub fn can_burn(&self, level: &dyn LevelSource, x: i32, y: i32, z: i32) -> bool {
        self.flame_odds(level.get_tile(x, y, z)) > 0
    }

    /// `getFlammability`: the larger of `odds` and the block's flame odds.
    pub fn get_flammability(&self, level: &Level, x: i32, y: i32, z: i32, odds: i32) -> i32 {
        let f = self.flame_odds(level.get_tile(x, y, z));
        if f > odds { f } else { odds }
    }

    /// `checkBurn`: with odds of `burnOdds / chance` the block here burns: it catches fire (odds 5 in `age + 10`,
    /// not in rain) or is gone. TNT that burns goes off.
    fn check_burn(&self, level: &mut Level, x: i32, y: i32, z: i32, chance: i32, age: i32) {
        let odds = self.burn_odds(level.get_tile(x, y, z));
        if level.random.next_int_bounded(chance) < odds {
            let was_tnt = level.get_tile(x, y, z) == ids::TNT;
            if level.random.next_int_bounded(age + 10) < 5 && !level.is_raining_on(x, y, z) {
                let mut data = age + level.random.next_int_bounded(5) / 4;
                if data > 15 {
                    data = 15;
                }
                level.set_tile_and_data(x, y, z, self.props.id, data);
            } else {
                level.set_tile(x, y, z, 0);
            }
            if was_tnt {
                blocks().block(ids::TNT).destroy(level, x, y, z, 1);
            }
        }
    }

    /// `isValidFireLocation`: something flammable beside it.
    fn is_valid_fire_location(&self, level: &Level, x: i32, y: i32, z: i32) -> bool {
        self.can_burn(level, x + 1, y, z)
            || self.can_burn(level, x - 1, y, z)
            || self.can_burn(level, x, y - 1, z)
            || self.can_burn(level, x, y + 1, z)
            || self.can_burn(level, x, y, z - 1)
            || self.can_burn(level, x, y, z + 1)
    }

    /// `getFireOdds`: for an empty place, the highest flame odds beside it.
    fn get_fire_odds(&self, level: &Level, x: i32, y: i32, z: i32) -> i32 {
        if !level.is_empty_tile(x, y, z) {
            return 0;
        }
        let mut odds = 0;
        odds = self.get_flammability(level, x + 1, y, z, odds);
        odds = self.get_flammability(level, x - 1, y, z, odds);
        odds = self.get_flammability(level, x, y - 1, z, odds);
        odds = self.get_flammability(level, x, y + 1, z, odds);
        odds = self.get_flammability(level, x, y, z - 1, odds);
        self.get_flammability(level, x, y, z + 1, odds)
    }
}

impl Block for FireBlock {
    block_props!();

    fn get_resource_count(&self, _random: &mut JavaRandom) -> i32 {
        0
    }

    /// Every 40 ticks: out in rain (unless on netherrack), older, out when nothing flammable is beside it (or it is old
    /// over air), and otherwise burns the blocks beside it and spreads to the air within one block across, one down and
    /// four up, less readily the higher. b1.7.3 checked the rain west of each spread target at the fire's own `z`.
    fn tick(&self, level: &mut Level, x: i32, y: i32, z: i32) {
        let infini_burn = level.get_tile(x, y - 1, z) == ids::HELL_ROCK;
        if !self.may_place(level, x, y, z) {
            level.set_tile(x, y, z, 0);
        }
        if infini_burn
            || !level.is_raining()
            || !level.is_raining_on(x, y, z)
                && !level.is_raining_on(x - 1, y, z)
                && !level.is_raining_on(x + 1, y, z)
                && !level.is_raining_on(x, y, z - 1)
                && !level.is_raining_on(x, y, z + 1)
        {
            let age = level.get_data(x, y, z);
            if age < 15 {
                let grown = age + level.random.next_int_bounded(3) / 2;
                level.set_data_no_update(x, y, z, grown);
            }
            level.add_to_tick_next_tick(x, y, z, self.props.id, self.get_tick_delay());
            if !infini_burn && !self.is_valid_fire_location(level, x, y, z) {
                if !level.is_solid_tile(x, y - 1, z) || age > 3 {
                    level.set_tile(x, y, z, 0);
                }
            } else if !infini_burn
                && !self.can_burn(level, x, y - 1, z)
                && age == 15
                && level.random.next_int_bounded(4) == 0
            {
                level.set_tile(x, y, z, 0);
            } else {
                self.check_burn(level, x + 1, y, z, 300, age);
                self.check_burn(level, x - 1, y, z, 300, age);
                self.check_burn(level, x, y - 1, z, 250, age);
                self.check_burn(level, x, y + 1, z, 250, age);
                self.check_burn(level, x, y, z - 1, 300, age);
                self.check_burn(level, x, y, z + 1, 300, age);
                for xx in x - 1..=x + 1 {
                    for zz in z - 1..=z + 1 {
                        for yy in y - 1..=y + 4 {
                            if xx != x || yy != y || zz != z {
                                let mut rate = 100;
                                if yy > y + 1 {
                                    rate += (yy - (y + 1)) * 100;
                                }
                                let odds = self.get_fire_odds(level, xx, yy, zz);
                                if odds > 0 {
                                    let burn_odds = (odds + 40) / (age + 30);
                                    if burn_odds > 0
                                        && level.random.next_int_bounded(rate) <= burn_odds
                                        && (!level.is_raining() || !level.is_raining_on(xx, yy, zz))
                                        && !level.is_raining_on(xx - 1, yy, z)
                                        && !level.is_raining_on(xx + 1, yy, zz)
                                        && !level.is_raining_on(xx, yy, zz - 1)
                                        && !level.is_raining_on(xx, yy, zz + 1)
                                    {
                                        let mut data = age + level.random.next_int_bounded(5) / 4;
                                        if data > 15 {
                                            data = 15;
                                        }
                                        level.set_tile_and_data(xx, yy, zz, self.props.id, data);
                                    }
                                }
                            }
                        }
                    }
                }
            }
        } else {
            level.set_tile(x, y, z, 0);
        }
    }

    /// On a solid block or beside a flammable one.
    fn may_place(&self, level: &Level, x: i32, y: i32, z: i32) -> bool {
        level.is_solid_tile(x, y - 1, z) || self.is_valid_fire_location(level, x, y, z)
    }

    fn neighbor_changed(&self, level: &mut Level, x: i32, y: i32, z: i32, _type: i32) {
        if !level.is_solid_tile(x, y - 1, z) && !self.is_valid_fire_location(level, x, y, z) {
            level.set_tile(x, y, z, 0);
        }
    }

    /// On obsidian it first tries to light a portal; otherwise it goes out where it cannot burn, or starts ticking.
    fn on_place(&self, level: &mut Level, x: i32, y: i32, z: i32) {
        let portal = blocks().block(ids::PORTAL_TILE).downcast_ref::<PortalBlock>().expect("the portal");
        if level.get_tile(x, y - 1, z) != ids::OBSIDIAN || !portal.try_spawn_portal(level, x, y, z) {
            if !level.is_solid_tile(x, y - 1, z) && !self.is_valid_fire_location(level, x, y, z) {
                level.set_tile(x, y, z, 0);
            } else {
                level.add_to_tick_next_tick(x, y, z, self.props.id, self.get_tick_delay());
            }
        }
    }

    /// Its crackle now and then, and smoke: rising from the faces of the flammable blocks it clings to, or over the
    /// fire when it stands on something. Java worked the positions out in float.
    fn animate_tick(&self, level: &mut Level, x: i32, y: i32, z: i32, random: &mut JavaRandom) {
        if random.next_int_bounded(24) == 0 {
            let volume = 1.0 + random.next_float();
            let pitch = random.next_float() * 0.7 + 0.3;
            let (sx, sy, sz) = ((x as f32 + 0.5) as f64, (y as f32 + 0.5) as f64, (z as f32 + 0.5) as f64);
            level.play_sound(sx, sy, sz, "fire.fire", volume, pitch);
        }
        let (fx, fy, fz) = (x as f32, y as f32, z as f32);
        let smoke = |level: &mut Level, xx: f32, yy: f32, zz: f32| {
            level.add_particle("largesmoke", xx as f64, yy as f64, zz as f64, 0.0, 0.0, 0.0);
        };
        if !level.is_solid_tile(x, y - 1, z) && !self.can_burn(level, x, y - 1, z) {
            if self.can_burn(level, x - 1, y, z) {
                for _ in 0..2 {
                    let xx = fx + random.next_float() * 0.1;
                    let yy = fy + random.next_float();
                    let zz = fz + random.next_float();
                    smoke(level, xx, yy, zz);
                }
            }
            if self.can_burn(level, x + 1, y, z) {
                for _ in 0..2 {
                    let xx = (x + 1) as f32 - random.next_float() * 0.1;
                    let yy = fy + random.next_float();
                    let zz = fz + random.next_float();
                    smoke(level, xx, yy, zz);
                }
            }
            if self.can_burn(level, x, y, z - 1) {
                for _ in 0..2 {
                    let xx = fx + random.next_float();
                    let yy = fy + random.next_float();
                    let zz = fz + random.next_float() * 0.1;
                    smoke(level, xx, yy, zz);
                }
            }
            if self.can_burn(level, x, y, z + 1) {
                for _ in 0..2 {
                    let xx = fx + random.next_float();
                    let yy = fy + random.next_float();
                    let zz = (z + 1) as f32 - random.next_float() * 0.1;
                    smoke(level, xx, yy, zz);
                }
            }
            if self.can_burn(level, x, y + 1, z) {
                for _ in 0..2 {
                    let xx = fx + random.next_float();
                    let yy = (y + 1) as f32 - random.next_float() * 0.1;
                    let zz = fz + random.next_float();
                    smoke(level, xx, yy, zz);
                }
            }
        } else {
            for _ in 0..3 {
                let xx = fx + random.next_float();
                let yy = fy + random.next_float() * 0.5 + 0.5;
                let zz = fz + random.next_float();
                smoke(level, xx, yy, zz);
            }
        }
    }

    /// `this.icon` is the first layer.
    fn get_texture(&self, _face: i32) -> super::Icon {
        super::Icon::new(Self::LAYERS[0])
    }

    fn get_aabb(&self, _level: &dyn LevelSource, _x: i32, _y: i32, _z: i32) -> Option<Aabb> {
        None
    }

    fn is_solid_render(&self) -> bool {
        false
    }

    fn is_cube_shaped(&self) -> bool {
        false
    }

    fn get_render_shape(&self) -> i32 {
        3
    }

    fn get_tick_delay(&self) -> i32 {
        40
    }

    fn may_pick(&self) -> bool {
        false
    }
}
