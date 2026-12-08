//! `world.level.tile.CropTile`: wheat, in eight stages, which grows faster on wet farmland and in rows.

use super::bush::{bush_check_alive, bush_methods, bush_props, bush_shape_methods};
use super::{Block, BlockProps, Icon, tile_spawn_resources_odds};
use crate::entity::item::ItemEntity;
use crate::ids::{block as tile, item};
use crate::item::ItemStack;
use crate::level::Level;
use pc_core::JavaRandom;

/// `CropTile.STAGES`.
pub const STAGES: i32 = 8;

const ICONS: [&str; 8] = [
    "wheat_stage_0",
    "wheat_stage_1",
    "wheat_stage_2",
    "wheat_stage_3",
    "wheat_stage_4",
    "wheat_stage_5",
    "wheat_stage_6",
    "wheat_stage_7",
];

pub struct CropBlock {
    props: BlockProps,
}

impl CropBlock {
    pub fn new(id: i32) -> Self {
        let ss = 0.5f32;
        CropBlock {
            props: bush_props(id).set_ticking(true).set_shape(0.5 - ss, 0.0, 0.5 - ss, 0.5 + ss, 0.25, 0.5 + ss),
        }
    }
}

impl CropBlock {
    /// `growCropsToMax`: ripe at once. Bone meal (WP06) calls this.
    pub fn grow_crops_to_max(&self, level: &mut Level, x: i32, y: i32, z: i32) {
        level.set_data(x, y, z, 7);
    }

    /// `getGrowthSpeed`: 1, plus 1 for dry and 3 for wet farmland under it and a quarter of that for each under the
    /// eight around, halved when wheat grows diagonally next to it or on two crossing sides.
    fn get_growth_speed(&self, level: &Level, x: i32, y: i32, z: i32) -> f32 {
        let id = self.props.id;
        let mut speed = 1.0f32;
        let n = level.get_tile(x, y, z - 1);
        let s = level.get_tile(x, y, z + 1);
        let w = level.get_tile(x - 1, y, z);
        let e = level.get_tile(x + 1, y, z);
        let d0 = level.get_tile(x - 1, y, z - 1);
        let d1 = level.get_tile(x + 1, y, z - 1);
        let d2 = level.get_tile(x + 1, y, z + 1);
        let d3 = level.get_tile(x - 1, y, z + 1);
        let horizontal = w == id || e == id;
        let vertical = n == id || s == id;
        let diagonal = d0 == id || d1 == id || d2 == id || d3 == id;
        for xx in x - 1..=x + 1 {
            for zz in z - 1..=z + 1 {
                let t = level.get_tile(xx, y - 1, zz);
                let mut tile_speed = 0.0f32;
                if t == tile::FARMLAND {
                    tile_speed = 1.0;
                    if level.get_data(xx, y - 1, zz) > 0 {
                        tile_speed = 3.0;
                    }
                }
                if xx != x || zz != z {
                    tile_speed /= 4.0;
                }
                speed += tile_speed;
            }
        }
        if diagonal || horizontal && vertical {
            speed /= 2.0;
        }
        speed
    }
}

/// `CropTile.mayPlaceOn`: farmland.
fn crop_may_place_on(tile: i32) -> bool {
    tile == tile::FARMLAND
}

impl Block for CropBlock {
    block_props!();
    bush_shape_methods!();
    bush_methods!(crop_may_place_on, own_tick);

    /// Checks its survival, then in light of 9 grows a stage with odds of one in `100 / speed`.
    fn tick(&self, level: &mut Level, x: i32, y: i32, z: i32) {
        bush_check_alive(self, level, x, y, z);
        if level.get_raw_brightness(x, y + 1, z) >= 9 {
            let age = level.get_data(x, y, z);
            if age < 7 {
                let growth_speed = self.get_growth_speed(level, x, y, z);
                if level.random.next_int_bounded((100.0f32 / growth_speed) as i32) == 0 {
                    level.set_data(x, y, z, age + 1);
                }
            }
        }
    }

    /// Wheat when ripe, and up to three seeds, each with odds of `(data + 1) / 15`. The seeds ignore `odds`.
    fn spawn_resources_odds(&self, level: &mut Level, x: i32, y: i32, z: i32, data: i32, odds: f32) {
        tile_spawn_resources_odds(self, level, x, y, z, data, odds);
        if !level.is_online {
            for _ in 0..3 {
                if level.random.next_int_bounded(15) <= data {
                    let s = 0.7f32;
                    let xo = level.random.next_float() * s + (1.0 - s) * 0.5;
                    let yo = level.random.next_float() * s + (1.0 - s) * 0.5;
                    let zo = level.random.next_float() * s + (1.0 - s) * 0.5;
                    // `x + xo` is a float sum.
                    let mut e = ItemEntity::new(
                        level,
                        (x as f32 + xo) as f64,
                        (y as f32 + yo) as f64,
                        (z as f32 + zo) as f64,
                        ItemStack::new(item::SEEDS, 1, 0),
                    );
                    e.throw_time = 10;
                    level.add_entity(Box::new(e));
                }
            }
        }
    }

    fn get_resource(&self, data: i32, _random: &mut JavaRandom) -> i32 {
        if data == 7 { item::WHEAT } else { -1 }
    }

    fn get_resource_count(&self, _random: &mut JavaRandom) -> i32 {
        1
    }

    fn get_render_shape(&self) -> i32 {
        6
    }

    fn get_texture(&self, _face: i32) -> Icon {
        Icon::new(ICONS[0])
    }

    fn get_texture_data(&self, _face: i32, data: i32) -> Icon {
        let data = if !(0..STAGES).contains(&data) { STAGES - 1 } else { data };
        Icon::new(ICONS[data as usize])
    }
}
