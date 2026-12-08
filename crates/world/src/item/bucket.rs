//! `world.item.BucketItem`: the empty bucket (content 0), water and lava buckets (the flowing liquid's block id) and
//! the milk bucket (-1). An empty bucket takes up a still liquid; a full one pours it out.

use super::block::relative_to_face;
use super::{Item, ItemProps, ItemStack, item_props};
use crate::entity::Entity;
use crate::entity::entity::EntityBase;
use crate::ids::{block as tile, item};
use crate::level::Level;
use crate::material;
use pc_core::{HitResult, JavaRandom, Vec3, mth};

pub struct BucketItem {
    props: ItemProps,
    /// The block it pours: 0 for empty, -1 for milk.
    pub content: i32,
}

impl BucketItem {
    /// Stacks of one.
    pub fn new(n: i32, content: i32) -> Self {
        BucketItem { props: ItemProps::new(n).set_max_stack_size(1), content }
    }
}

/// The ray the boat and the bucket cast: five blocks from the player's eyes the way it looks. Java worked it out with
/// the partial tick `a` fixed at 1, so `xo + (x - xo) * a` and the rest are kept as written.
pub(crate) fn use_ray(player: &EntityBase) -> (Vec3, Vec3) {
    let a = 1.0f32;
    let x_rot = player.x_rot_o + (player.x_rot - player.x_rot_o) * a;
    let y_rot = player.y_rot_o + (player.y_rot - player.y_rot_o) * a;
    let x = player.xo + (player.x - player.xo) * a as f64;
    let y = player.yo + (player.y - player.yo) * a as f64 + 1.62 - player.height_offset as f64;
    let z = player.zo + (player.z - player.zo) * a as f64;
    let from = Vec3::new(x, y, z);
    let rad = (std::f64::consts::PI / 180.0) as f32;
    let y_cos = mth::cos(-y_rot * rad - std::f32::consts::PI);
    let y_sin = mth::sin(-y_rot * rad - std::f32::consts::PI);
    let x_cos = -mth::cos(-x_rot * rad);
    let x_sin = mth::sin(-x_rot * rad);
    let xa = y_sin * x_cos;
    let ya = x_sin;
    let za = y_cos * x_cos;
    let range = 5.0;
    let to = Vec3::new(from.x + xa as f64 * range, from.y + ya as f64 * range, from.z + za as f64 * range);
    (from, to)
}

impl Item for BucketItem {
    item_props!();

    /// `use`: casts the ray (stopping at liquids for an empty bucket). An empty bucket takes a still liquid's source
    /// block; a milk bucket is emptied by hitting any block; a full one pours into the place across the face if it is
    /// empty or not solid, except that water in the Nether fizzes away. The fizz sounds half a block off the player's
    /// eyes, not at the place, as Java wrote it.
    ///
    /// Java's last branch, milking a cow the ray hit, is dead: `Level.clip` meets only blocks.
    fn use_(&self, stack: ItemStack, level: &mut Level, player: &mut dyn Entity) -> ItemStack {
        let (from, to) = use_ray(player.base());
        let Some(HitResult::Tile { x: mut xt, y: mut yt, z: mut zt, face, .. }) =
            level.clip(from, to, self.content == 0, false)
        else {
            return stack;
        };
        if !level.may_interact(player, xt, yt, zt) {
            return stack;
        }
        if self.content == 0 {
            if *level.get_material(xt, yt, zt) == material::WATER && level.get_data(xt, yt, zt) == 0 {
                level.set_tile(xt, yt, zt, 0);
                return ItemStack::new(item::BUCKET_WATER, 1, 0);
            }
            if *level.get_material(xt, yt, zt) == material::LAVA && level.get_data(xt, yt, zt) == 0 {
                level.set_tile(xt, yt, zt, 0);
                return ItemStack::new(item::BUCKET_LAVA, 1, 0);
            }
        } else {
            if self.content < 0 {
                return ItemStack::new(item::BUCKET_EMPTY, 1, 0);
            }
            (xt, yt, zt) = relative_to_face(face, xt, yt, zt);
            if level.is_empty_tile(xt, yt, zt) || !level.get_material(xt, yt, zt).is_solid() {
                if level.dimension.ultra_warm && self.content == tile::WATER {
                    let pitch = 2.6 + (level.random.next_float() - level.random.next_float()) * 0.8;
                    level.play_sound(from.x + 0.5, from.y + 0.5, from.z + 0.5, "random.fizz", 0.5, pitch);
                    // Java's Math.random: not the exact runs' shared generator, so a generator of its own.
                    let mut random = JavaRandom::from_entropy();
                    for _ in 0..8 {
                        let (rx, ry, rz) = (random.next_double(), random.next_double(), random.next_double());
                        level.add_particle("largesmoke", xt as f64 + rx, yt as f64 + ry, zt as f64 + rz, 0.0, 0.0, 0.0);
                    }
                } else {
                    level.set_tile_and_data(xt, yt, zt, self.content, 0);
                }
                return ItemStack::new(item::BUCKET_EMPTY, 1, 0);
            }
        }
        stack
    }
}
