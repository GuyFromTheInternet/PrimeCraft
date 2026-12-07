//! `world.level.tile.PortalTile`: the Nether portal, a thin pane along whichever axis its neighbours run. Fire in an
//! obsidian frame lights it; it breaks when its frame does, and sends what stands in it to the other dimension.

use super::half_transparent::half_transparent_props;
use super::{Block, BlockProps, shape};
use crate::level::LevelSource;
use crate::material;
use pc_core::Aabb;
use crate::entity::Entity;
use crate::ids::block as tile;
use crate::level::Level;
use pc_core::JavaRandom;

pub struct PortalBlock {
    props: BlockProps,
}

impl PortalBlock {
    pub fn new(id: i32) -> Self {
        PortalBlock { props: half_transparent_props(id, &material::PORTAL) }
    }

    /// `trySpawnPortal`: fills the 2x3 inside of an obsidian frame around `(x, y, z)` with portal, if the frame is
    /// whole (corners aside) and the inside holds only air or fire. Fire calls this when it is placed.
    pub fn try_spawn_portal(&self, level: &mut Level, x: i32, y: i32, z: i32) -> bool {
        let (mut x, mut z) = (x, z);
        let mut xd = 0;
        let mut zd = 0;
        if level.get_tile(x - 1, y, z) == tile::OBSIDIAN || level.get_tile(x + 1, y, z) == tile::OBSIDIAN {
            xd = 1;
        }
        if level.get_tile(x, y, z - 1) == tile::OBSIDIAN || level.get_tile(x, y, z + 1) == tile::OBSIDIAN {
            zd = 1;
        }
        if xd == zd {
            return false;
        }
        if level.get_tile(x - xd, y, z - zd) == 0 {
            x -= xd;
            z -= zd;
        }
        for i in -1..=2 {
            for j in -1..=3 {
                let edge = i == -1 || i == 2 || j == -1 || j == 3;
                if i != -1 && i != 2 || j != -1 && j != 3 {
                    let t = level.get_tile(x + xd * i, y + j, z + zd * i);
                    if edge {
                        if t != tile::OBSIDIAN {
                            return false;
                        }
                    } else if t != 0 && t != tile::FIRE {
                        return false;
                    }
                }
            }
        }
        level.no_neighbor_update = true;
        for i in 0..2 {
            for j in 0..3 {
                level.set_tile(x + xd * i, y + j, z + zd * i, tile::PORTAL_TILE);
            }
        }
        level.no_neighbor_update = false;
        true
    }
}

impl Block for PortalBlock {
    block_props!();

    /// The portal breaks when its column does not stand on obsidian, is not three high under obsidian, or loses the
    /// frame or portal on either side along its axis.
    fn neighbor_changed(&self, level: &mut Level, x: i32, y: i32, z: i32, _type: i32) {
        let id = self.props.id;
        let mut xd = 0;
        let mut zd = 1;
        if level.get_tile(x - 1, y, z) == id || level.get_tile(x + 1, y, z) == id {
            xd = 1;
            zd = 0;
        }
        let mut y_bottom = y;
        while level.get_tile(x, y_bottom - 1, z) == id {
            y_bottom -= 1;
        }
        if level.get_tile(x, y_bottom - 1, z) != tile::OBSIDIAN {
            level.set_tile(x, y, z, 0);
            return;
        }
        let mut height = 1;
        while height < 4 && level.get_tile(x, y_bottom + height, z) == id {
            height += 1;
        }
        if height == 3 && level.get_tile(x, y_bottom + height, z) == tile::OBSIDIAN {
            let we = level.get_tile(x - 1, y, z) == id || level.get_tile(x + 1, y, z) == id;
            let ns = level.get_tile(x, y, z - 1) == id || level.get_tile(x, y, z + 1) == id;
            if we && ns {
                level.set_tile(x, y, z, 0);
            } else if (level.get_tile(x + xd, y, z + zd) != tile::OBSIDIAN || level.get_tile(x - xd, y, z - zd) != id)
                && (level.get_tile(x - xd, y, z - zd) != tile::OBSIDIAN || level.get_tile(x + xd, y, z + zd) != id)
            {
                level.set_tile(x, y, z, 0);
            }
        } else {
            level.set_tile(x, y, z, 0);
        }
    }

    fn get_resource_count(&self, _random: &mut JavaRandom) -> i32 {
        0
    }

    /// An entity riding nothing and ridden by nothing starts its way to the other dimension.
    fn entity_inside(&self, level: &mut Level, _x: i32, _y: i32, _z: i32, entity: &mut dyn Entity) {
        if entity.base().riding.is_none() && entity.base().rider.is_none() {
            entity.handle_inside_portal(level);
        }
    }

    /// Now and then its hum, and four particles drifting out of the pane.
    fn animate_tick(&self, level: &mut Level, x: i32, y: i32, z: i32, random: &mut JavaRandom) {
        if random.next_int_bounded(100) == 0 {
            let pitch = random.next_float() * 0.4 + 0.8;
            level.play_sound(x as f64 + 0.5, y as f64 + 0.5, z as f64 + 0.5, "portal.portal", 1.0, pitch);
        }
        for _ in 0..4 {
            // `x + nextFloat()` is a float sum.
            let mut xp = (x as f32 + random.next_float()) as f64;
            let yp = (y as f32 + random.next_float()) as f64;
            let mut zp = (z as f32 + random.next_float()) as f64;
            let flip = random.next_int_bounded(2) * 2 - 1;
            let mut xd = (random.next_float() as f64 - 0.5) * 0.5;
            let yd = (random.next_float() as f64 - 0.5) * 0.5;
            let mut zd = (random.next_float() as f64 - 0.5) * 0.5;
            if level.get_tile(x - 1, y, z) != self.props.id && level.get_tile(x + 1, y, z) != self.props.id {
                xp = x as f64 + 0.5 + 0.25 * flip as f64;
                xd = (random.next_float() * 2.0 * flip as f32) as f64;
            } else {
                zp = z as f64 + 0.5 + 0.25 * flip as f64;
                zd = (random.next_float() * 2.0 * flip as f32) as f64;
            }
            level.add_particle("portal", xp, yp, zp, xd, yd, zd);
        }
    }

    fn get_aabb(&self, _level: &dyn LevelSource, _x: i32, _y: i32, _z: i32) -> Option<Aabb> {
        None
    }

    fn get_shape(&self, level: &dyn LevelSource, x: i32, y: i32, z: i32) -> Aabb {
        let id = self.props.id;
        if level.get_tile(x - 1, y, z) != id && level.get_tile(x + 1, y, z) != id {
            let xr = 0.125f32;
            let zr = 0.5f32;
            shape(0.5 - xr, 0.0, 0.5 - zr, 0.5 + xr, 1.0, 0.5 + zr)
        } else {
            let xr = 0.5f32;
            let zr = 0.125f32;
            shape(0.5 - xr, 0.0, 0.5 - zr, 0.5 + xr, 1.0, 0.5 + zr)
        }
    }

    fn is_solid_render(&self) -> bool {
        false
    }

    fn is_cube_shaped(&self) -> bool {
        false
    }

    fn should_render_face(&self, level: &dyn LevelSource, x: i32, y: i32, z: i32, face: i32, _shape: &Aabb) -> bool {
        let id = self.props.id;
        if level.get_tile(x, y, z) == id {
            return false;
        }
        let w = level.get_tile(x - 1, y, z) == id && level.get_tile(x - 2, y, z) != id;
        let e = level.get_tile(x + 1, y, z) == id && level.get_tile(x + 2, y, z) != id;
        let n = level.get_tile(x, y, z - 1) == id && level.get_tile(x, y, z - 2) != id;
        let s = level.get_tile(x, y, z + 1) == id && level.get_tile(x, y, z + 2) != id;
        let we = w || e;
        let ns = n || s;
        (we && (face == 4 || face == 5)) || (ns && (face == 2 || face == 3))
    }

    fn get_render_layer(&self) -> i32 {
        1
    }
}
