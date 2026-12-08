//! `world.level.tile.Sapling`: saplings of oak, spruce and birch, which grow into trees in the light.

use super::bush::{
    BUSH_RENDER_SHAPE, bush_check_alive, bush_may_place_on, bush_methods, bush_props, bush_shape_methods,
};
use super::{Block, BlockProps, Icon};
use crate::biome::TreeKind;
use crate::level::Level;

/// `Sapling.TYPE_NAMES`.
pub const TYPE_NAMES: [&str; 3] = ["oak", "spruce", "birch"];

const ICONS: [&str; 3] = ["sapling_oak", "sapling_spruce", "sapling_birch"];

/// Places a sapling's tree: `feature.place(level, random, x, y, z)` with the feature `kind` names, returning whether
/// it placed one. The features are pc-worldgen's, which pc-world cannot call, so the server installs this on the level
/// ([`Level::tree_grower`], WP09). Java's `random` was `level.random` itself: the tree draws from it.
pub type TreeGrower = fn(level: &mut Level, kind: TreeKind, x: i32, y: i32, z: i32) -> bool;

pub struct SaplingBlock {
    props: BlockProps,
}

impl SaplingBlock {
    pub fn new(id: i32) -> Self {
        let ss = 0.4f32;
        SaplingBlock { props: bush_props(id).set_shape(0.5 - ss, 0.0, 0.5 - ss, 0.5 + ss, ss * 2.0, 0.5 + ss) }
    }

    /// `growTree(level, x, y, z, level.random)`: the sapling goes and a tree of its type takes its place: spruce,
    /// birch, or for oak (and type 3) a big tree one time in ten. Where the tree does not fit the sapling comes back,
    /// with the grown bit (8) cleared. Bone meal (WP06) calls this.
    ///
    /// Without a [`TreeGrower`] on the level no tree fits, after the same draws.
    pub fn grow_tree(&self, level: &mut Level, x: i32, y: i32, z: i32) {
        let data = level.get_data(x, y, z) & 3;
        level.set_tile_no_update(x, y, z, 0);
        let kind = if data == 1 {
            TreeKind::Spruce
        } else if data == 2 {
            TreeKind::Birch
        } else if level.random.next_int_bounded(10) == 0 {
            TreeKind::BasicTree
        } else {
            TreeKind::Tree
        };
        let placed = match level.tree_grower {
            Some(grow) => grow(level, kind, x, y, z),
            None => false,
        };
        if !placed {
            level.set_tile_and_data_no_update(x, y, z, self.props.id, data);
        }
    }
}

impl Block for SaplingBlock {
    block_props!();
    bush_shape_methods!();
    bush_methods!(bush_may_place_on, own_tick);

    /// Checks its survival, then in light of 9 one time in thirty sets the grown bit, or grows if it was set. Java
    /// went on after a sapling that could not survive dropped, so the place it left can still get the bit or a tree.
    fn tick(&self, level: &mut Level, x: i32, y: i32, z: i32) {
        if !level.is_online {
            bush_check_alive(self, level, x, y, z);
            if level.get_raw_brightness(x, y + 1, z) >= 9 && level.random.next_int_bounded(30) == 0 {
                let data = level.get_data(x, y, z);
                if data & 8 == 0 {
                    level.set_data(x, y, z, data | 8);
                } else {
                    self.grow_tree(level, x, y, z);
                }
            }
        }
    }

    fn get_render_shape(&self) -> i32 {
        BUSH_RENDER_SHAPE
    }

    fn get_texture(&self, _face: i32) -> Icon {
        Icon::new(ICONS[0])
    }

    /// `data & 3`; type 3 has no texture of its own and shows `this.icon`, the oak.
    fn get_texture_data(&self, _face: i32, data: i32) -> Icon {
        let data = (data & 3) as usize;
        if data < ICONS.len() { Icon::new(ICONS[data]) } else { Icon::new(ICONS[0]) }
    }

    /// The sapling's type: `data & 3`.
    fn get_spawn_resources_aux_value(&self, data: i32) -> i32 {
        data & 3
    }
}
