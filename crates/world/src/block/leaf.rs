//! `world.level.tile.LeafTile`: leaves of oak, spruce and birch, drawn opaque (fast graphics) or cut out (fancy).
//! A leaf marked for a check (data bit 8) decays unless a log is within four steps of it through leaves.
//!
//! Java switched every leaf block in the game between the two with `setFancy`, a static change seen by the
//! integrated server too. Here the block always answers as fast graphics, the server's view ([`Block::get_texture_data`]
//! gives the `_opaque` textures and [`Block::is_solid_render`] is `true`), and the renderer asks for the fancy forms
//! explicitly ([`LeafBlock::get_texture_fancy`], [`LeafBlock::is_solid_render_fancy`]).
//!
//! `lastConnected` is the level's ([`crate::level::BlockRuntime::leaf_last_connected`]). The search's scratch arrays
//! (`seen`, `queue`, `stamp`) only sped Java up and change nothing seen, so each search has its own here.

use super::transparent::transparent_should_render_face;
use super::{Block, BlockProps, Icon};
use crate::entity::Entity;
use crate::ids::{block as tile, item};
use crate::item::ItemStack;
use crate::level::Level;
use crate::level::LevelSource;
use crate::material;
use pc_core::Aabb;
use pc_core::JavaRandom;

/// `LeafTile.TYPE_NAMES`.
pub const TYPE_NAMES: [&str; 3] = ["oak", "spruce", "birch"];

const FANCY: [&str; 3] = ["leaves_oak", "leaves_spruce", "leaves_birch"];
const FAST: [&str; 3] = ["leaves_oak_opaque", "leaves_spruce_opaque", "leaves_birch_opaque"];

/// `FoliageColor.getEvergreenColor()`, `getBirchColor()` and `getDefaultColor()`: fixed colours, not from the
/// colour map (which is WP14's, `pc_render::colormap`).
pub const FOLIAGE_EVERGREEN: i32 = 6396257;
pub const FOLIAGE_BIRCH: i32 = 8431445;
pub const FOLIAGE_DEFAULT: i32 = 4764952;

pub struct LeafBlock {
    props: BlockProps,
}

impl LeafBlock {
    /// `super(id, Material.leaves, false)` and ticking. `TransparentTile`'s `allowSame` is `false` while the `Tile`
    /// constructor runs, so `isSolidRender()` is `true` there: `Tile.solid[18]` is `true`.
    pub fn new(id: i32) -> Self {
        LeafBlock { props: BlockProps::new(id, &material::LEAVES, true).set_ticking(true) }
    }

    fn type_of(data: i32) -> usize {
        let type_ = (data & 3) as usize;
        if type_ >= TYPE_NAMES.len() { 0 } else { type_ }
    }

    /// `getTexture(face, data)` with fancy graphics.
    pub fn get_texture_fancy(&self, data: i32) -> Icon {
        Icon::new(FANCY[Self::type_of(data)])
    }

    /// `isSolidRender()` with fancy graphics.
    pub fn is_solid_render_fancy(&self) -> bool {
        false
    }

    /// `shouldRenderFace` with fancy graphics (`allowSame` true): faces between leaves are drawn.
    pub fn should_render_face_fancy(
        &self,
        level: &dyn LevelSource,
        x: i32,
        y: i32,
        z: i32,
        face: i32,
        shape: &Aabb,
    ) -> bool {
        transparent_should_render_face(self, true, level, x, y, z, face, shape)
    }

    /// `reachesTrunk`: whether a log is at most four steps from the leaf at `(x, y, z)`, every step but the last onto
    /// leaves. PrimeCraft searches outwards from the leaf, nearest first, and stops at the first log: the same answer
    /// as b1.7.3's four passes over the 9x9x9 cube round it.
    fn reaches_trunk(&self, level: &Level, x: i32, y: i32, z: i32) -> bool {
        let mut seen = [false; 9 * 9 * 9];
        let mut queue = [0u16; 9 * 9 * 9];
        let centre = 4 * 81 + 4 * 9 + 4;
        seen[centre] = true;
        queue[0] = centre as u16;
        let mut head = 0;
        let mut tail = 1;
        // Leaves up to three steps out are searched, so a log beside one is at most four steps from the centre.
        for depth in 0..=3 {
            let end = tail;
            while head < end {
                let c = queue[head] as i32;
                head += 1;
                let (cx, cy, cz) = (c / 81, c / 9 % 9, c % 9);
                for face in 0..6 {
                    let nx = cx
                        + if face == 0 {
                            -1
                        } else if face == 1 {
                            1
                        } else {
                            0
                        };
                    let ny = cy
                        + if face == 2 {
                            -1
                        } else if face == 3 {
                            1
                        } else {
                            0
                        };
                    let nz = cz
                        + if face == 4 {
                            -1
                        } else if face == 5 {
                            1
                        } else {
                            0
                        };
                    let n = (nx * 81 + ny * 9 + nz) as usize;
                    if !seen[n] {
                        seen[n] = true;
                        let t = level.get_tile(x + nx - 4, y + ny - 4, z + nz - 4);
                        if t == tile::TREE_TRUNK {
                            return true;
                        }
                        if t == tile::LEAVES && depth < 3 {
                            queue[tail] = n as u16;
                            tail += 1;
                        }
                    }
                }
            }
        }
        false
    }

    /// `die`: drops and goes.
    fn die(&self, level: &mut Level, x: i32, y: i32, z: i32) {
        let data = level.get_data(x, y, z);
        self.spawn_resources(level, x, y, z, data);
        level.set_tile(x, y, z, 0);
    }
}

impl Block for LeafBlock {
    block_props!();

    /// Now and then a leaf falls from the underside of the leaves, where nothing solid lies below them: as often as in
    /// later versions on a still day, more in the rain's wind, and most in a storm's; a sprig of needles from the
    /// spruce more rarely.
    fn animate_tick(&self, level: &mut Level, x: i32, y: i32, z: i32, random: &mut JavaRandom) {
        let mut chance = 0.01f32 + 0.015f32 * level.get_rain_level(1.0) + 0.025f32 * level.get_thunder_level(1.0);
        if (level.get_data(x, y, z) & 3) == 1 {
            chance *= 0.3;
        }
        if random.next_float() < chance && !level.get_material(x, y - 1, z).blocks_motion() {
            let px = x as f64 + 0.1 + random.next_float() as f64 * 0.8;
            let pz = z as f64 + 0.1 + random.next_float() as f64 * 0.8;
            level.add_particle("leaf", px, y as f64 - 0.03, pz, 0.0, 0.0, 0.0);
        }
    }

    /// Marks the leaves around it for a check.
    fn on_remove(&self, level: &mut Level, x: i32, y: i32, z: i32) {
        let r = 1;
        let r2 = r + 1;
        if level.has_chunks_at(x - r2, y - r2, z - r2, x + r2, y + r2, z + r2) {
            for xo in -r..=r {
                for yo in -r..=r {
                    for zo in -r..=r {
                        let t = level.get_tile(x + xo, y + yo, z + zo);
                        if t == tile::LEAVES {
                            let current_data = level.get_data(x + xo, y + yo, z + zo);
                            level.set_data_no_update(x + xo, y + yo, z + zo, current_data | 8);
                        }
                    }
                }
            }
        }
    }

    /// A marked leaf is checked: still connected clears the mark, otherwise it decays. Where the chunks within 5
    /// blocks are not all loaded it takes the last check's answer, as b1.7.3 did.
    fn tick(&self, level: &mut Level, x: i32, y: i32, z: i32) {
        if level.is_online {
            return;
        }
        let current_data = level.get_data(x, y, z);
        if (current_data & 8) != 0 {
            let connected = if level.has_chunks_at(x - 5, y - 5, z - 5, x + 5, y + 5, z + 5) {
                let connected = self.reaches_trunk(level, x, y, z);
                level.block_runtime.leaf_last_connected = connected;
                connected
            } else {
                level.block_runtime.leaf_last_connected
            };
            if connected {
                level.set_data_no_update(x, y, z, current_data & -9);
            } else {
                self.die(level, x, y, z);
            }
        }
    }

    /// A sapling one time in twenty.
    fn get_resource_count(&self, random: &mut JavaRandom) -> i32 {
        if random.next_int_bounded(20) == 0 { 1 } else { 0 }
    }

    fn get_resource(&self, _data: i32, _random: &mut JavaRandom) -> i32 {
        tile::SAPLING
    }

    /// Shears take the leaves themselves.
    fn player_destroy(&self, level: &mut Level, player: &mut dyn Entity, x: i32, y: i32, z: i32, data: i32) {
        let shears =
            player.as_player().and_then(|p| p.player().get_selected_item()).is_some_and(|item| item.id == item::SHEARS);
        if !level.is_online && shears {
            crate::stats::award(player, crate::stats::PlayerStat::BlockMined(self.props().id), 1);
            self.pop_resource(level, x, y, z, ItemStack::new(tile::LEAVES, 1, data & 3));
        } else {
            crate::stats::award(player, crate::stats::PlayerStat::BlockMined(self.props().id), 1);
            self.spawn_resources(level, x, y, z, data);
        }
    }

    /// The leaves' type: `data & 3`.
    fn get_spawn_resources_aux_value(&self, data: i32) -> i32 {
        data & 3
    }

    fn is_solid_render(&self) -> bool {
        true
    }

    fn should_render_face(&self, level: &dyn LevelSource, x: i32, y: i32, z: i32, face: i32, shape: &Aabb) -> bool {
        transparent_should_render_face(self, false, level, x, y, z, face, shape)
    }

    fn get_texture(&self, _face: i32) -> Icon {
        Icon::new(FAST[0])
    }

    fn get_texture_data(&self, _face: i32, data: i32) -> Icon {
        Icon::new(FAST[Self::type_of(data)])
    }

    fn get_color(&self, data: i32) -> i32 {
        if (data & 1) == 1 {
            FOLIAGE_EVERGREEN
        } else if (data & 2) == 2 {
            FOLIAGE_BIRCH
        } else {
            FOLIAGE_DEFAULT
        }
    }

    fn get_color_at(&self, level: &dyn LevelSource, x: i32, y: i32, z: i32) -> i32 {
        let data = level.get_data(x, y, z);
        if (data & 1) == 1 {
            return FOLIAGE_EVERGREEN;
        }
        if (data & 2) == 2 {
            return FOLIAGE_BIRCH;
        }
        level.get_foliage_color(x, z)
    }
}
