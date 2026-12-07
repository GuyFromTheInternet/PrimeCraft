//! `client.renderer.terrain.SectionVisibility`: which faces of a section can be seen from which through it. These are
//! the pairs of its six faces that some region of its blocks that do not block the view (anything but whole opaque
//! cubes) touches both of. A line of sight through the section passes through such blocks only, so it enters and
//! leaves through faces of one region; where no region touches two faces, nothing can be seen through from one to the
//! other. The terrain's occlusion culling goes through sections only where they connect so.
//!
//! The faces, as the game numbers them: 0 down (-y), 1 up (+y), 2 north (-z), 3 south (+z), 4 west (-x), 5 east (+x);
//! each face's opposite is its number with the lowest bit flipped. A visibility has bit `from * 6 + to` set where
//! `from` and `to` connect (both ways).

pub const FACES: u32 = 6;
/// Every face connected to every other: what is assumed of a section whose blocks are not known.
pub const ALL: u64 = (1u64 << (FACES * FACES)) - 1;
/// A wall between two faces takes a whole layer of the section (256 blocks); with fewer solid blocks than that every
/// face sees every other.
const WALL: usize = 256;

/// The flood fill's scratch. One is used by one thread at a time.
pub struct SectionVisibility {
    solid: Box<[bool; 4096]>,
    seen: Box<[bool; 4096]>,
    stack: Vec<u16>,
}

impl Default for SectionVisibility {
    fn default() -> Self {
        Self::new()
    }
}

/// The cell of block x, y, z within the section (each 0 to 15).
#[inline]
pub fn cell(x: i32, y: i32, z: i32) -> usize {
    (y << 8 | z << 4 | x) as usize
}

impl SectionVisibility {
    pub fn new() -> Self {
        Self { solid: Box::new([false; 4096]), seen: Box::new([false; 4096]), stack: Vec::with_capacity(4096) }
    }

    /// Works out a section from which of its cells (by [`cell`]) block the view, as `blocks(x, y, z)` tells.
    pub fn compute(&mut self, mut blocks: impl FnMut(i32, i32, i32) -> bool) -> u64 {
        let mut count = 0;
        for y in 0..16 {
            for z in 0..16 {
                for x in 0..16 {
                    let b = blocks(x, y, z);
                    self.solid[cell(x, y, z)] = b;
                    if b {
                        count += 1;
                    }
                }
            }
        }
        self.resolve(count)
    }

    /// The same, from which cells block the view: for tests.
    pub fn compute_cells(&mut self, blocking: &[bool; 4096]) -> u64 {
        self.solid.copy_from_slice(blocking);
        let count = blocking.iter().filter(|b| **b).count();
        self.resolve(count)
    }

    fn resolve(&mut self, count: usize) -> u64 {
        if count < WALL {
            return ALL;
        }
        if count == 4096 {
            return 0;
        }
        self.seen.fill(false);
        let mut connected = 0u64;
        for i in 0..4096 {
            if !self.solid[i] && !self.seen[i] && faces(i) != 0 {
                let faces = self.flood(i);
                for a in 0..FACES {
                    if (faces >> a & 1) != 0 {
                        for b in 0..FACES {
                            if (faces >> b & 1) != 0 {
                                connected |= 1u64 << (a * FACES + b);
                            }
                        }
                    }
                }
            }
        }
        connected
    }

    /// Fills the region of cells not blocking the view from cell `start`; returns the faces it touches.
    fn flood(&mut self, start: usize) -> u32 {
        self.stack.clear();
        self.stack.push(start as u16);
        self.seen[start] = true;
        let mut faces_seen = 0;
        while let Some(i) = self.stack.pop() {
            let i = i as usize;
            faces_seen |= faces(i);
            let x = i & 15;
            let z = i >> 4 & 15;
            let y = i >> 8;
            if x > 0 {
                self.push(i - 1);
            }
            if x < 15 {
                self.push(i + 1);
            }
            if z > 0 {
                self.push(i - 16);
            }
            if z < 15 {
                self.push(i + 16);
            }
            if y > 0 {
                self.push(i - 256);
            }
            if y < 15 {
                self.push(i + 256);
            }
        }
        faces_seen
    }

    #[inline]
    fn push(&mut self, i: usize) {
        if !self.solid[i] && !self.seen[i] {
            self.seen[i] = true;
            self.stack.push(i as u16);
        }
    }
}

/// The faces a cell lies on, as bits.
fn faces(i: usize) -> u32 {
    let x = i & 15;
    let z = i >> 4 & 15;
    let y = i >> 8;
    let mut faces = 0;
    if y == 0 {
        faces |= 1;
    } else if y == 15 {
        faces |= 2;
    }
    if z == 0 {
        faces |= 4;
    } else if z == 15 {
        faces |= 8;
    }
    if x == 0 {
        faces |= 16;
    } else if x == 15 {
        faces |= 32;
    }
    faces
}

/// `exits`: the faces a line of sight entering through any of the faces given (bits) can leave by.
pub fn exits(visibility: u64, entries: u32) -> u32 {
    let mut exits = 0;
    for from in 0..FACES {
        if (entries >> from & 1) != 0 {
            exits |= (visibility >> (from * FACES)) as u32 & ((1 << FACES) - 1);
        }
    }
    exits
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_floor_cuts_down_from_up() {
        let mut blocking = [false; 4096];
        for z in 0..16 {
            for x in 0..16 {
                blocking[cell(x, 7, z)] = true;
            }
        }
        let v = SectionVisibility::new().compute_cells(&blocking);
        assert_eq!(v >> 6 & 1, 0, "down to up");
        assert_ne!(v >> (2 * 6 + 3) & 1, 0, "north to south");
        assert_eq!(exits(v, 1) & 2, 0);
    }

    #[test]
    fn few_solid_blocks_see_all() {
        assert_eq!(SectionVisibility::new().compute_cells(&[false; 4096]), ALL);
        assert_eq!(SectionVisibility::new().compute_cells(&[true; 4096]), 0);
    }
}
