//! Drops block ids that no block has, from a chunk just read or made (Java: `world.level.chunk.ChunkTileFixer`,
//! called by `LevelChunk.fixTiles`).
//!
//! A save from a game with more blocks can hold ids this one does not know; b1.7.3 turned them into air on load, so
//! that nothing looks up a block that is not there. Data, light and block entities stay as they were.

use pc_world::block::blocks;
use pc_world::chunk::LevelChunk;
use std::sync::LazyLock;

/// The highest id up to which every id has a block: a chunk with no higher id needs no fixing, which a quick maximum
/// tells.
static ALL_KNOWN_UP_TO: LazyLock<u8> = LazyLock::new(|| {
    let fixed = &*FIXED_IDS;
    (1..=255u8).take_while(|&id| fixed[id as usize] == id).last().unwrap_or(0)
});

/// `fixedIds`: each id, or 0 where no block has it.
static FIXED_IDS: LazyLock<[u8; 256]> = LazyLock::new(|| {
    let registry = blocks();
    let mut ids = [0u8; 256];
    for (i, id) in ids.iter_mut().enumerate() {
        if i != 0 && registry.get(i as i32).is_some() {
            *id = i as u8;
        }
    }
    ids
});

/// `ChunkTileFixer.fix(blocks)`: the flat block array, fixed in place.
pub fn fix(blocks: &mut [u8]) {
    if max_id(blocks) <= *ALL_KNOWN_UP_TO {
        return;
    }
    let fixed = &*FIXED_IDS;
    for b in blocks {
        *b = fixed[*b as usize];
    }
}

/// `LevelChunk.fixTiles()` on a chunk already built, such as one a level source has just made (the client's chunk
/// cache fixes those too).
pub fn fix_chunk(chunk: &mut LevelChunk) {
    let fixed = &*FIXED_IDS;
    for s in 0..pc_world::chunk::level_chunk::SECTIONS {
        if chunk.section(s).is_none_or(|section| section.non_air_count() == 0) {
            continue;
        }
        let section = chunk.section_mut(s);
        for i in 0..4096 {
            let id = section.get_block_index(i);
            if fixed[id as usize] as i32 != id {
                section.set_block_index(i, 0);
            }
        }
    }
}

/// The highest id, in a form the compiler vectorises.
fn max_id(blocks: &[u8]) -> u8 {
    blocks.iter().fold(0, |m, &b| m.max(b))
}

/// Whether every id in `blocks` has a block (or is air), so that fixing changes nothing.
pub fn is_fixed(blocks: &[u8]) -> bool {
    if max_id(blocks) <= *ALL_KNOWN_UP_TO {
        return true;
    }
    let fixed = &*FIXED_IDS;
    blocks.iter().all(|&b| fixed[b as usize] == b)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn unknown_ids_become_air() {
        // 1 is stone; 36 (the piston's moving block) and PrimeCraft's 97 (cream brick) exist.
        let unknown = (1..=255u8).filter(|&i| blocks().get(i as i32).is_none()).collect::<Vec<_>>();
        assert!(unknown.contains(&255) && !unknown.contains(&97) && !unknown.contains(&36));
        let mut ids = vec![0, 1, 36, 97, unknown[0], 255, 2];
        assert!(!is_fixed(&ids));
        fix(&mut ids);
        assert_eq!(ids, vec![0, 1, 36, 97, 0, 0, 2]);
        assert!(is_fixed(&ids));
    }

    #[test]
    fn fixes_a_built_chunk() {
        let mut chunk = LevelChunk::new(0, 0);
        chunk.set_block_raw(1, 70, 2, 255);
        chunk.set_block_raw(1, 71, 2, 1);
        fix_chunk(&mut chunk);
        assert_eq!(chunk.get_tile(1, 70, 2), 0);
        assert_eq!(chunk.get_tile(1, 71, 2), 1);
    }
}
