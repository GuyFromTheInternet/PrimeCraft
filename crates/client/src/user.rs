//! `client.User`: who plays (the name the server knows), and the blocks creative mode hands out.

use pc_world::ids::block as tile;

/// See the module docs. b1.7.3 also kept a session id and a multiplayer password for minecraft.net's login, which this
/// game never asks.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct User {
    pub name: String,
}

impl User {
    pub fn new(name: impl Into<String>) -> Self {
        User { name: name.into() }
    }
}

/// `allowedTiles`: the blocks creative mode fills the hotbar with, in order.
pub const ALLOWED_TILES: [i32; 28] = [
    tile::ROCK,
    tile::STONE_BRICK,
    tile::RED_BRICK,
    tile::DIRT,
    tile::WOOD,
    tile::TREE_TRUNK,
    tile::LEAVES,
    tile::TORCH,
    tile::STONE_SLAB_HALF,
    tile::GLASS,
    tile::MOSS_STONE,
    tile::SAPLING,
    tile::FLOWER,
    tile::ROSE,
    tile::MUSHROOM1,
    tile::MUSHROOM2,
    tile::SAND,
    tile::GRAVEL,
    tile::SPONGE,
    tile::CLOTH,
    tile::COAL_ORE,
    tile::IRON_ORE,
    tile::GOLD_ORE,
    tile::IRON_BLOCK,
    tile::GOLD_BLOCK,
    tile::BOOKSHELF,
    tile::TNT,
    tile::OBSIDIAN,
];
