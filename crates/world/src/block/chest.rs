//! `world.level.tile.ChestTile`: the chest, single or double, facing away from solid blocks. Its random for spilling
//! its contents lives in the level's [`crate::level::BlockRuntime`].

use super::entity::{drop_container_items, entity_tile_methods, entity_tile_on_remove, entity_tile_props};
use super::{Block, BlockProps, Icon, blocks};
use crate::block_entity::ChestBlockEntity;
use crate::entity::Entity;
use crate::inventory::{CompoundContainer, ContainerRef};
use crate::level::{Level, LevelSource};
use crate::material;

pub struct ChestBlock {
    props: BlockProps,
}

const TOP: Icon = Icon::new("chest_top");
const SIDE: Icon = Icon::new("chest_side");
const FRONT: Icon = Icon::new("chest_front");

impl ChestBlock {
    pub fn new(id: i32) -> Self {
        ChestBlock { props: entity_tile_props(id, &material::WOOD, true) }
    }

    /// `isFullChest`: a chest with a chest beside it.
    fn is_full_chest(&self, level: &Level, x: i32, y: i32, z: i32) -> bool {
        let id = self.props.id;
        if level.get_tile(x, y, z) != id {
            false
        } else {
            level.get_tile(x - 1, y, z) == id
                || level.get_tile(x + 1, y, z) == id
                || level.get_tile(x, y, z - 1) == id
                || level.get_tile(x, y, z + 1) == id
        }
    }

    /// What `use` opens: the chest, or Java's nest of `CompoundContainer`s named "Large chest", a chest beside it
    /// going before (-x, -z) or after (+x, +z) what was there. The block entities are got as Java's `getTileEntity`
    /// got them, in the same order, so a missing one is made the same way.
    pub fn container(&self, level: &mut Level, x: i32, y: i32, z: i32) -> ContainerRef {
        let id = self.props.id;
        let _ = level.get_tile_entity_mut(x, y, z);
        let mut container = ContainerRef::Block { x, y, z };
        let large = |c1, c2| ContainerRef::Compound(Box::new(CompoundContainer::new("Large chest", c1, c2)));
        if level.get_tile(x - 1, y, z) == id {
            let _ = level.get_tile_entity_mut(x - 1, y, z);
            container = large(ContainerRef::Block { x: x - 1, y, z }, container);
        }
        if level.get_tile(x + 1, y, z) == id {
            let _ = level.get_tile_entity_mut(x + 1, y, z);
            container = large(container, ContainerRef::Block { x: x + 1, y, z });
        }
        if level.get_tile(x, y, z - 1) == id {
            let _ = level.get_tile_entity_mut(x, y, z - 1);
            container = large(ContainerRef::Block { x, y, z: z - 1 }, container);
        }
        if level.get_tile(x, y, z + 1) == id {
            let _ = level.get_tile_entity_mut(x, y, z + 1);
            container = large(container, ContainerRef::Block { x, y, z: z + 1 });
        }
        container
    }

    fn get_double_icon(front: bool, left: bool) -> Icon {
        match (front, left) {
            (true, true) => Icon::new("chest_double_front_left"),
            (true, false) => Icon::new("chest_double_front_right"),
            (false, true) => Icon::new("chest_double_back_left"),
            (false, false) => Icon::new("chest_double_back_right"),
        }
    }
}

impl Block for ChestBlock {
    block_props!();
    entity_tile_methods!("Chest", keep_on_remove);

    /// Not beside two chests, nor beside a double chest.
    fn may_place(&self, level: &Level, x: i32, y: i32, z: i32) -> bool {
        let id = self.props.id;
        let mut chest_count = 0;
        if level.get_tile(x - 1, y, z) == id {
            chest_count += 1;
        }
        if level.get_tile(x + 1, y, z) == id {
            chest_count += 1;
        }
        if level.get_tile(x, y, z - 1) == id {
            chest_count += 1;
        }
        if level.get_tile(x, y, z + 1) == id {
            chest_count += 1;
        }
        if chest_count > 1 {
            false
        } else {
            !self.is_full_chest(level, x - 1, y, z)
                && !self.is_full_chest(level, x + 1, y, z)
                && !self.is_full_chest(level, x, y, z - 1)
                && !self.is_full_chest(level, x, y, z + 1)
        }
    }

    fn on_remove(&self, level: &mut Level, x: i32, y: i32, z: i32) {
        let items: Vec<_> = level
            .get_tile_entity_mut(x, y, z)
            .and_then(|e| e.downcast_mut::<ChestBlockEntity>())
            .map(|c| (0..c.get_container_size()).filter_map(|i| c.get_item(i).cloned()).collect())
            .unwrap_or_default();
        drop_container_items(level, |r| &mut r.chest_random, x, y, z, items);
        entity_tile_on_remove(self, level, x, y, z);
    }

    /// Opens the chest, or the double chest, unless a solid block sits on it or on its other half.
    fn use_(&self, level: &mut Level, x: i32, y: i32, z: i32, player: &mut dyn Entity) -> bool {
        let id = self.props.id;
        let _ = level.get_tile_entity_mut(x, y, z);
        if level.is_solid_tile(x, y + 1, z) {
            return true;
        }
        if level.get_tile(x - 1, y, z) == id && level.is_solid_tile(x - 1, y + 1, z) {
            return true;
        }
        if level.get_tile(x + 1, y, z) == id && level.is_solid_tile(x + 1, y + 1, z) {
            return true;
        }
        if level.get_tile(x, y, z - 1) == id && level.is_solid_tile(x, y + 1, z - 1) {
            return true;
        }
        if level.get_tile(x, y, z + 1) == id && level.is_solid_tile(x, y + 1, z + 1) {
            return true;
        }
        let container = self.container(level, x, y, z);
        if level.is_online {
            return true;
        }
        if let Some(p) = player.as_player_mut() {
            let name = container.get_name(level);
            let size = container.get_container_size(level);
            p.open_container(level, &name, size, container);
        }
        true
    }

    fn get_texture_at(&self, level: &dyn LevelSource, x: i32, y: i32, z: i32, face: i32) -> Icon {
        if face == 1 || face == 0 {
            return TOP;
        }
        let solid = |t: i32| blocks().solid[(t & 255) as usize];
        let id = self.props.id;
        let tile = level.get_tile(x, y, z - 1);
        let s = level.get_tile(x, y, z + 1);
        let w = level.get_tile(x - 1, y, z);
        let e = level.get_tile(x + 1, y, z);
        if tile != id && s != id {
            if w != id && e != id {
                let mut facing = 3;
                if solid(tile) && !solid(s) {
                    facing = 3;
                }
                if solid(s) && !solid(tile) {
                    facing = 2;
                }
                if solid(w) && !solid(e) {
                    facing = 5;
                }
                if solid(e) && !solid(w) {
                    facing = 4;
                }
                if face == facing { FRONT } else { SIDE }
            } else if face != 4 && face != 5 {
                let mut offs = 0;
                if w == id {
                    offs = -1;
                }
                let n2 = level.get_tile(if w == id { x - 1 } else { x + 1 }, y, z - 1);
                let s2 = level.get_tile(if w == id { x - 1 } else { x + 1 }, y, z + 1);
                if face == 3 {
                    offs = -1 - offs;
                }
                let mut facing = 3;
                if (solid(tile) || solid(n2)) && !solid(s) && !solid(s2) {
                    facing = 3;
                }
                if (solid(s) || solid(s2)) && !solid(tile) && !solid(n2) {
                    facing = 2;
                }
                Self::get_double_icon(face == facing, offs == -1)
            } else {
                SIDE
            }
        } else if face != 2 && face != 3 {
            let mut offs = 0;
            if tile == id {
                offs = -1;
            }
            let w2 = level.get_tile(x - 1, y, if tile == id { z - 1 } else { z + 1 });
            let e2 = level.get_tile(x + 1, y, if tile == id { z - 1 } else { z + 1 });
            if face == 4 {
                offs = -1 - offs;
            }
            let mut facing = 5;
            if (solid(w) || solid(w2)) && !solid(e) && !solid(e2) {
                facing = 5;
            }
            if (solid(e) || solid(e2)) && !solid(w) && !solid(w2) {
                facing = 4;
            }
            Self::get_double_icon(face == facing, offs == -1)
        } else {
            SIDE
        }
    }

    fn get_texture(&self, face: i32) -> Icon {
        if face == 1 || face == 0 {
            TOP
        } else if face == 3 {
            FRONT
        } else {
            SIDE
        }
    }
}
