//! `client.multiplayer.MultiPlayerChunkCache`: the chunks the server has sent, kept in the client level's chunk map.
//!
//! b1.7.3's `hasChunk` answered true for every chunk (`if (this != null) return true`), and `getChunk` handed out an
//! empty chunk that kept nothing where no chunk was. The level sees that through [`Level::entities_everywhere`], for
//! entities only; blocks, light and drawing see the chunks there are, and read air where there are none, as the
//! empty chunk answered.

use pc_world::chunk::LevelChunk;
use pc_world::chunk::level_chunk::SECTIONS;
use pc_world::chunk::section::Section;
use pc_world::level::Level;
use pc_world::light::LightState;

/// `create(x, z)`: an empty chunk, all air under the full sky, loaded, in place of any there was.
pub fn create(level: &mut Level, x: i32, z: i32) {
    let mut chunk = LevelChunk::new(x, z);
    for s in 0..SECTIONS {
        *chunk.section_mut(s) = Section::new(15);
    }
    chunk.compact();
    // Air lit by the sky is settled light: nothing for the light engine to work out.
    chunk.light_state = LightState::Joined;
    chunk.loaded = true;
    level.insert_chunk(Box::new(chunk));
}

/// `drop(x, z)`: the chunk unloads (its entities leave at the next entity tick, its block entities are marked removed)
/// and is forgotten.
pub fn drop(level: &mut Level, x: i32, z: i32) {
    level.unload_chunk(x, z);
    level.remove_chunk(x, z);
}
