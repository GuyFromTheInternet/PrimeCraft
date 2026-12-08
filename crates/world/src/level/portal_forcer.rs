//! Where an entity arrives through a nether portal: the nearest portal within 128 blocks, or a new one built near it
//! (Java: `net.minecraft.world.level.PortalForcer`).
//!
//! The server calls [`PortalForcer::force`] on the level the player arrives in, once the player stands there at the
//! scaled place (×8 or ÷8), as b1.7.3's `ServerPlayers.toggleDimension` and singleplayer's
//! `Minecraft.toggleDimension` did with a new `PortalForcer` each time.
//!
//! - **Finding** scans the 257 × 257 columns round the entity, top to bottom, for the portal block nearest the
//!   entity (the lowest block of each column of portal). The first found of equal distances wins. The entity goes to
//!   its middle, pulled half a block toward a portal block beside it, keeps its turn and looks level, and stops.
//! - **Building**, when there is none, looks within 16 blocks for the nearest empty place over solid ground with room
//!   for a portal and the ground in front of it, trying the four directions from a random one; failing that, room for
//!   the portal alone, in two directions. With no room at all it builds at the entity's place, clamped to y 70 to
//!   118, on an obsidian platform with the air cleared above. The frame is 4 wide and 5 high, with the portal blocks
//!   placed without neighbour updates and then updated, four times over. Then it finds the new portal.
//!
//! # Kept quirks
//!
//! - In the first building search one direction with no room ends the search at that height: later directions are
//!   not tried (`continue label296` leaves the direction loop).
//! - The building search goes down through every empty block below the first empty one it meets, so it scores the
//!   lowest empty place of each run of air, scanning on below it.
//! - The frame is built four times.
//!
//! # Where Java read chunks that were not loaded
//!
//! The finding scan reads the 17 × 17 chunks (18 where the square straddles) whose blocks lie within 128 of the
//! entity, column by column from the lowest `x`, each column from the lowest `z`. b1.7.3's singleplayer `ChunkCache`,
//! and its server while finding a portal, loaded or made each chunk the first time the scan read it, in that order.
//! This level reads a chunk that is not loaded as air, so the server must have them in the level first
//! ([`PortalForcer::chunks_read`] gives the square).

use super::Level;
use crate::entity::EntityBase;
use crate::ids::block as tile;
use pc_core::{JavaRandom, mth, randoms};

/// The salt of a portal forcer's random in exact runs (`Randoms.next(0x50L)`).
const RANDOM_KIND: i64 = 0x50;

/// See the module docs. Its random picks the first direction a new portal faces.
pub struct PortalForcer {
    random: JavaRandom,
}

impl Default for PortalForcer {
    fn default() -> Self {
        Self::new()
    }
}

impl PortalForcer {
    /// `new PortalForcer()`: clock-seeded, or in exact runs the next of `Randoms.next(0x50)`'s sequence.
    pub fn new() -> Self {
        PortalForcer { random: randoms::next(RANDOM_KIND) }
    }

    /// `force(level, e)`: puts `e` at the nearest portal, building one first if there is none.
    pub fn force(&mut self, level: &mut Level, e: &mut EntityBase) {
        if !self.find_portal(level, e) {
            self.create_portal(level, e);
            self.find_portal(level, e);
        }
    }

    /// The chunks the finding scan reads round an entity at `(x, z)`, as `(xc0, zc0, xc1, zc1)`, inclusive.
    pub fn chunks_read(x: f64, z: f64) -> (i32, i32, i32, i32) {
        let xc = mth::floor_f64(x);
        let zc = mth::floor_f64(z);
        ((xc - 128) >> 4, (zc - 128) >> 4, (xc + 128) >> 4, (zc + 128) >> 4)
    }

    /// `findPortal(level, e)`: moves `e` to the nearest portal within 128 blocks; false if there is none.
    pub fn find_portal(&mut self, level: &Level, e: &mut EntityBase) -> bool {
        let r = 128;
        let mut closest = -1.0;
        let mut x_target = 0;
        let mut y_target = 0;
        let mut z_target = 0;
        let xc = mth::floor_f64(e.x);
        let zc = mth::floor_f64(e.z);
        for x in xc - r..=xc + r {
            let xd = x as f64 + 0.5 - e.x;
            for z in zc - r..=zc + r {
                let zd = z as f64 + 0.5 - e.z;
                let mut y = 127;
                while y >= 0 {
                    if level.get_tile(x, y, z) == tile::PORTAL_TILE {
                        while level.get_tile(x, y - 1, z) == tile::PORTAL_TILE {
                            y -= 1;
                        }
                        let yd = y as f64 + 0.5 - e.y;
                        let dist = xd * xd + yd * yd + zd * zd;
                        if closest < 0.0 || dist < closest {
                            closest = dist;
                            x_target = x;
                            y_target = y;
                            z_target = z;
                        }
                    }
                    y -= 1;
                }
            }
        }

        if closest >= 0.0 {
            let (x, y, z) = (x_target, y_target, z_target);
            let mut xt = x as f64 + 0.5;
            let yt = y as f64 + 0.5;
            let mut zt = z as f64 + 0.5;
            if level.get_tile(x - 1, y, z) == tile::PORTAL_TILE {
                xt -= 0.5;
            }
            if level.get_tile(x + 1, y, z) == tile::PORTAL_TILE {
                xt += 0.5;
            }
            if level.get_tile(x, y, z - 1) == tile::PORTAL_TILE {
                zt -= 0.5;
            }
            if level.get_tile(x, y, z + 1) == tile::PORTAL_TILE {
                zt += 0.5;
            }
            let y_rot = e.y_rot;
            e.move_to(xt, yt, zt, y_rot, 0.0);
            e.xd = 0.0;
            e.yd = 0.0;
            e.zd = 0.0;
            true
        } else {
            false
        }
    }

    /// `createPortal(level, e)`: builds a portal near `e` (see the module docs). Always true, as Java's.
    pub fn create_portal(&mut self, level: &mut Level, e: &EntityBase) -> bool {
        let r = 16;
        let mut closest = -1.0;
        let xc = mth::floor_f64(e.x);
        let yc = mth::floor_f64(e.y);
        let zc = mth::floor_f64(e.z);
        let mut x_target = xc;
        let mut y_target = yc;
        let mut z_target = zc;
        let mut dir_target = 0;
        let dir_offs = self.random.next_int_bounded(4);

        for x in xc - r..=xc + r {
            let xd = x as f64 + 0.5 - e.x;
            for z in zc - r..=zc + r {
                let zd = z as f64 + 0.5 - e.z;
                let mut y = 127;
                while y >= 0 {
                    if level.is_empty_tile(x, y, z) {
                        while y > 0 && level.is_empty_tile(x, y - 1, z) {
                            y -= 1;
                        }
                        for i in dir_offs..dir_offs + 4 {
                            let mut xa = i % 2;
                            let mut za = 1 - xa;
                            if i % 4 >= 2 {
                                xa = -xa;
                                za = -za;
                            }
                            // `continue label296`: no room this way ends the search at this height.
                            if !Self::room_with_ground(level, x, y, z, xa, za) {
                                break;
                            }
                            let yd = y as f64 + 0.5 - e.y;
                            let dist = xd * xd + yd * yd + zd * zd;
                            if closest < 0.0 || dist < closest {
                                closest = dist;
                                x_target = x;
                                y_target = y;
                                z_target = z;
                                dir_target = i % 4;
                            }
                        }
                    }
                    y -= 1;
                }
            }
        }

        if closest < 0.0 {
            for x in xc - r..=xc + r {
                let xd = x as f64 + 0.5 - e.x;
                for z in zc - r..=zc + r {
                    let zd = z as f64 + 0.5 - e.z;
                    let mut y = 127;
                    while y >= 0 {
                        if level.is_empty_tile(x, y, z) {
                            // Java has no `y > 0` here, and loops for ever on a column empty to the bottom (no
                            // bedrock): every block below 0 reads as air. Here the drop stops at 0, which then fails
                            // the solid ground test, as the first search's does.
                            while y > 0 && level.is_empty_tile(x, y - 1, z) {
                                y -= 1;
                            }
                            for i in dir_offs..dir_offs + 2 {
                                let xa = i % 2;
                                let za = 1 - xa;
                                // `continue label233`, as above.
                                if !Self::room(level, x, y, z, xa, za) {
                                    break;
                                }
                                let yd = y as f64 + 0.5 - e.y;
                                let dist = xd * xd + yd * yd + zd * zd;
                                if closest < 0.0 || dist < closest {
                                    closest = dist;
                                    x_target = x;
                                    y_target = y;
                                    z_target = z;
                                    dir_target = i % 2;
                                }
                            }
                        }
                        y -= 1;
                    }
                }
            }
        }

        let dir = dir_target;
        let x0 = x_target;
        let mut y0 = y_target;
        let z0 = z_target;
        let mut xa = dir % 2;
        let mut za = 1 - xa;
        if dir % 4 >= 2 {
            xa = -xa;
            za = -za;
        }

        if closest < 0.0 {
            y_target = y_target.clamp(70, 118);
            y0 = y_target;
            for i in -1..=1 {
                for j in 1..3 {
                    for k in -1..3 {
                        let x = x0 + (j - 1) * xa + i * za;
                        let y = y0 + k;
                        let z = z0 + (j - 1) * za - i * xa;
                        let border = k < 0;
                        level.set_tile(x, y, z, if border { tile::OBSIDIAN } else { 0 });
                    }
                }
            }
        }

        for _ in 0..4 {
            level.no_neighbor_update = true;
            for j in 0..4 {
                for k in -1..4 {
                    let x = x0 + (j - 1) * xa;
                    let y = y0 + k;
                    let z = z0 + (j - 1) * za;
                    let border = j == 0 || j == 3 || k == -1 || k == 3;
                    level.set_tile(x, y, z, if border { tile::OBSIDIAN } else { tile::PORTAL_TILE });
                }
            }
            level.no_neighbor_update = false;
            for j in 0..4 {
                for k in -1..4 {
                    let x = x0 + (j - 1) * xa;
                    let y = y0 + k;
                    let z = z0 + (j - 1) * za;
                    let t = level.get_tile(x, y, z);
                    level.update_neighbors_at(x, y, z, t);
                }
            }
        }
        true
    }

    /// The first search's test: a 3-deep, 4-wide, 4-high space of empty blocks from `(x, y, z)`, the portal's plane
    /// along `(xa, za)` and the rest in front of it, on solid ground.
    fn room_with_ground(level: &Level, x: i32, y: i32, z: i32, xa: i32, za: i32) -> bool {
        for j in 0..3 {
            for k in 0..4 {
                for l in -1..4 {
                    let xt = x + (k - 1) * xa + j * za;
                    let yt = y + l;
                    let zt = z + (k - 1) * za - j * xa;
                    if l < 0 && !level.get_material(xt, yt, zt).is_solid() || l >= 0 && !level.is_empty_tile(xt, yt, zt)
                    {
                        return false;
                    }
                }
            }
        }
        true
    }

    /// The second search's test: the portal's plane alone, 4 wide and 4 high, on solid ground.
    fn room(level: &Level, x: i32, y: i32, z: i32, xa: i32, za: i32) -> bool {
        for j in 0..4 {
            for k in -1..4 {
                let xt = x + (j - 1) * xa;
                let yt = y + k;
                let zt = z + (j - 1) * za;
                if k < 0 && !level.get_material(xt, yt, zt).is_solid() || k >= 0 && !level.is_empty_tile(xt, yt, zt) {
                    return false;
                }
            }
        }
        true
    }
}
