//! The harness's `worldhash`: digests of what the simulation computed, taken byte for byte as PrimeCraft's Java
//! harness takes them (`TickBenchCommands.worldhash`), so that an exact run here and the same script in the Java game
//! can be compared by their hashes.
//!
//! **What goes in.** The blocks digest covers every loaded chunk within `radius` chunks of the origin, `x` outer and
//! `z` inner: its place and whether it is populated, then its blocks, data, sky light, block light and heightmap in
//! b1.7.3's flat layout. The things digest covers those chunks' block entities (each one's saved tag, by place), then
//! every entity in the level's list order (its Java class, id, whether it is removed, and its saved tag without the
//! id), then the level's random as Java serializes it, then the clock. The hash is the digest of the two digests.
//! Each is printed as its first eight bytes in hex.
//!
//! **Players** are written as the Java game's single-player `LocalPlayer`, the only player its harness has: its `y`
//! was its eyes, 1.62 above its feet, and it saved its `Score`. The server's player keeps its feet in `y` and saved no
//! score, as b1.7.3's `ServerPlayer` did.

use pc_core::JavaRandom;
use pc_nbt::CompoundTag;
use pc_world::entity::{Entity, EntityBase, EntityKind};
use pc_world::level::Level;
use std::fmt;

/// What `worldhash` prints, in the Java harness's terms.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct WorldHash {
    pub all: String,
    pub blocks: String,
    pub things: String,
    pub chunks: i32,
    pub tile_entities: i32,
    pub entities: usize,
    pub time: i64,
}

impl fmt::Display for WorldHash {
    /// The Java harness's line.
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(
            f,
            "WORLDHASH {} blocks={} things={} chunks={} tileEntities={} entities={} time={}",
            self.all, self.blocks, self.things, self.chunks, self.tile_entities, self.entities, self.time
        )
    }
}

/// `worldhash radius=<radius>` with the origin at block `(origin_x, origin_z)`.
pub fn world_hash(level: &Level, origin_x: i32, origin_z: i32, radius: i32) -> WorldHash {
    let (cx, cz) = (origin_x >> 4, origin_z >> 4);
    let mut blocks = Sha256::new();
    let mut things = Sha256::new();
    let (mut chunks, mut tile_entities) = (0, 0);
    for x in cx - radius..=cx + radius {
        for z in cz - radius..=cz + radius {
            let Some(c) = level.get_chunk(x, z) else { continue };
            chunks += 1;
            blocks.update(&int_bytes(x, z, c.terrain_populated as i32));
            let flat = c.to_flat();
            blocks.update(&flat.blocks);
            blocks.update(&flat.data);
            blocks.update(&flat.sky_light);
            blocks.update(&flat.block_light);
            blocks.update(&c.heightmap);
            let mut tes: Vec<_> = c.block_entities.iter().map(|(_, te)| te).collect();
            tes.sort_by_key(|te| (te.base().x, te.base().y, te.base().z));
            for te in tes {
                let mut tag = CompoundTag::new();
                te.save(&mut tag);
                things.update(&nbt(&tag));
                tile_entities += 1;
            }
        }
    }
    for &id in &level.entities.order {
        let Some(e) = level.entities.get(id) else { continue };
        things.update(java_class(e.kind()).as_bytes());
        things.update(&int_bytes(e.base().id.0, e.base().removed as i32, 0));
        things.update(&nbt(&saved(e)));
    }
    things.update(&serialized(&level.random));
    things.update(&level.get_time().to_be_bytes());
    let (b, t) = (blocks.finish(), things.finish());
    let mut all = Sha256::new();
    all.update(&b);
    all.update(&t);
    WorldHash {
        all: hex(&all.finish()),
        blocks: hex(&b),
        things: hex(&t),
        chunks,
        tile_entities,
        entities: level.entities.order.len(),
        time: level.get_time(),
    }
}

/// `saveWithoutId`, with a player written as the single-player game's `LocalPlayer` (see the module docs).
fn saved(e: &dyn Entity) -> CompoundTag {
    let mut tag = CompoundTag::new();
    e.save_without_id(&mut tag);
    if let Some(p) = e.as_player() {
        let b = e.base();
        let eyes = b.y + 1.62f32 as f64 + b.y_slide_offset as f64;
        tag.put_list("Pos", EntityBase::new_double_list(&[b.x, eyes, b.z]));
        tag.put_int("Score", p.player().score);
    }
    tag
}

/// `e.getClass().getName()` in the Java game.
fn java_class(kind: EntityKind) -> &'static str {
    use EntityKind as K;
    match kind {
        K::Item => "net.minecraft.world.entity.item.ItemEntity",
        K::Painting => "net.minecraft.world.entity.Painting",
        K::Arrow => "net.minecraft.world.entity.projectile.Arrow",
        K::Snowball => "net.minecraft.world.entity.projectile.Snowball",
        K::ThrownEgg => "net.minecraft.world.entity.projectile.ThrownEgg",
        K::Fireball => "net.minecraft.world.entity.projectile.Fireball",
        K::FishingHook => "net.minecraft.world.entity.projectile.FishingHook",
        K::PrimedTnt => "net.minecraft.world.entity.item.PrimedTnt",
        K::FallingBlock => "net.minecraft.world.entity.item.FallingTile",
        K::Minecart => "net.minecraft.world.entity.item.Minecart",
        K::Boat => "net.minecraft.world.entity.item.Boat",
        K::Lightning => "net.minecraft.world.entity.Lightning",
        K::Mob => "net.minecraft.world.entity.Mob",
        K::Monster => "net.minecraft.world.entity.monster.Monster",
        K::Creeper => "net.minecraft.world.entity.monster.Creeper",
        K::Skeleton => "net.minecraft.world.entity.monster.Skeleton",
        K::Spider => "net.minecraft.world.entity.monster.Spider",
        K::Giant => "net.minecraft.world.entity.monster.Giant",
        K::Zombie => "net.minecraft.world.entity.monster.Zombie",
        K::PigZombie => "net.minecraft.world.entity.monster.PigZombie",
        K::Slime => "net.minecraft.world.entity.monster.Slime",
        K::Ghast => "net.minecraft.world.entity.monster.Ghast",
        K::Pig => "net.minecraft.world.entity.animal.Pig",
        K::Sheep => "net.minecraft.world.entity.animal.Sheep",
        K::Cow => "net.minecraft.world.entity.animal.Cow",
        K::Chicken => "net.minecraft.world.entity.animal.Chicken",
        K::Wolf => "net.minecraft.world.entity.animal.Wolf",
        K::Squid => "net.minecraft.world.entity.animal.Squid",
        K::Player => "net.minecraft.client.player.LocalPlayer",
        K::Other => "",
    }
}

/// `NbtIo.write(tag, dos)`: the root compound, named "".
fn nbt(tag: &CompoundTag) -> Vec<u8> {
    pc_nbt::write("", tag).expect("a saved tag is never too deep")
}

/// `new ObjectOutputStream(out).writeObject(random)`: Java's serial form of `java.util.Random`, a fixed class
/// description, then `writeObject`'s three fields in the order of their names, then the end of its block data.
fn serialized(random: &JavaRandom) -> Vec<u8> {
    const CLASS: &str = "aced0005737200106a6176612e7574696c2e52616e646f6d363296344bf00a53\
                         0300035a0014686176654e6578744e657874476175737369616e\
                         4400106e6578744e657874476175737369616e\
                         4a0004736565647870";
    let mut out: Vec<u8> =
        (0..CLASS.len()).step_by(2).map(|i| u8::from_str_radix(&CLASS[i..i + 2], 16).unwrap()).collect();
    let (seed, next_next_gaussian, have_next_next_gaussian) = random.state();
    out.push(have_next_next_gaussian as u8);
    out.extend_from_slice(&next_next_gaussian.to_bits().to_be_bytes());
    out.extend_from_slice(&seed.to_be_bytes());
    out.push(0x78);
    out
}

fn int_bytes(a: i32, b: i32, c: i32) -> [u8; 12] {
    let mut out = [0; 12];
    out[0..4].copy_from_slice(&a.to_be_bytes());
    out[4..8].copy_from_slice(&b.to_be_bytes());
    out[8..12].copy_from_slice(&c.to_be_bytes());
    out
}

/// The first eight bytes, as the harness prints a digest.
fn hex(digest: &[u8; 32]) -> String {
    digest[..8].iter().map(|b| format!("{b:02x}")).collect()
}

/// SHA-256 (FIPS 180-4), as `MessageDigest.getInstance("SHA-256")` computes it.
struct Sha256 {
    state: [u32; 8],
    block: [u8; 64],
    filled: usize,
    length: u64,
}

const K: [u32; 64] = [
    0x428a2f98, 0x71374491, 0xb5c0fbcf, 0xe9b5dba5, 0x3956c25b, 0x59f111f1, 0x923f82a4, 0xab1c5ed5, 0xd807aa98,
    0x12835b01, 0x243185be, 0x550c7dc3, 0x72be5d74, 0x80deb1fe, 0x9bdc06a7, 0xc19bf174, 0xe49b69c1, 0xefbe4786,
    0x0fc19dc6, 0x240ca1cc, 0x2de92c6f, 0x4a7484aa, 0x5cb0a9dc, 0x76f988da, 0x983e5152, 0xa831c66d, 0xb00327c8,
    0xbf597fc7, 0xc6e00bf3, 0xd5a79147, 0x06ca6351, 0x14292967, 0x27b70a85, 0x2e1b2138, 0x4d2c6dfc, 0x53380d13,
    0x650a7354, 0x766a0abb, 0x81c2c92e, 0x92722c85, 0xa2bfe8a1, 0xa81a664b, 0xc24b8b70, 0xc76c51a3, 0xd192e819,
    0xd6990624, 0xf40e3585, 0x106aa070, 0x19a4c116, 0x1e376c08, 0x2748774c, 0x34b0bcb5, 0x391c0cb3, 0x4ed8aa4a,
    0x5b9cca4f, 0x682e6ff3, 0x748f82ee, 0x78a5636f, 0x84c87814, 0x8cc70208, 0x90befffa, 0xa4506ceb, 0xbef9a3f7,
    0xc67178f2,
];

impl Sha256 {
    fn new() -> Self {
        Sha256 {
            state: [0x6a09e667, 0xbb67ae85, 0x3c6ef372, 0xa54ff53a, 0x510e527f, 0x9b05688c, 0x1f83d9ab, 0x5be0cd19],
            block: [0; 64],
            filled: 0,
            length: 0,
        }
    }

    fn update(&mut self, mut bytes: &[u8]) {
        self.length += bytes.len() as u64;
        while !bytes.is_empty() {
            let n = (64 - self.filled).min(bytes.len());
            self.block[self.filled..self.filled + n].copy_from_slice(&bytes[..n]);
            self.filled += n;
            bytes = &bytes[n..];
            if self.filled == 64 {
                self.compress();
                self.filled = 0;
            }
        }
    }

    fn finish(mut self) -> [u8; 32] {
        let bits = self.length.wrapping_mul(8);
        self.update(&[0x80]);
        while self.filled != 56 {
            self.update(&[0]);
        }
        self.update(&bits.to_be_bytes());
        let mut out = [0; 32];
        for (i, word) in self.state.iter().enumerate() {
            out[i * 4..i * 4 + 4].copy_from_slice(&word.to_be_bytes());
        }
        out
    }

    fn compress(&mut self) {
        let mut w = [0u32; 64];
        for (i, word) in w.iter_mut().take(16).enumerate() {
            *word = u32::from_be_bytes(self.block[i * 4..i * 4 + 4].try_into().unwrap());
        }
        for i in 16..64 {
            let s0 = w[i - 15].rotate_right(7) ^ w[i - 15].rotate_right(18) ^ (w[i - 15] >> 3);
            let s1 = w[i - 2].rotate_right(17) ^ w[i - 2].rotate_right(19) ^ (w[i - 2] >> 10);
            w[i] = w[i - 16].wrapping_add(s0).wrapping_add(w[i - 7]).wrapping_add(s1);
        }
        let [mut a, mut b, mut c, mut d, mut e, mut f, mut g, mut h] = self.state;
        for i in 0..64 {
            let s1 = e.rotate_right(6) ^ e.rotate_right(11) ^ e.rotate_right(25);
            let ch = (e & f) ^ (!e & g);
            let t1 = h.wrapping_add(s1).wrapping_add(ch).wrapping_add(K[i]).wrapping_add(w[i]);
            let s0 = a.rotate_right(2) ^ a.rotate_right(13) ^ a.rotate_right(22);
            let maj = (a & b) ^ (a & c) ^ (b & c);
            let t2 = s0.wrapping_add(maj);
            (h, g, f, e, d, c, b, a) = (g, f, e, d.wrapping_add(t1), c, b, a, t1.wrapping_add(t2));
        }
        for (s, v) in self.state.iter_mut().zip([a, b, c, d, e, f, g, h]) {
            *s = s.wrapping_add(v);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn sha256_hex(bytes: &[u8]) -> String {
        let mut s = Sha256::new();
        s.update(bytes);
        s.finish().iter().map(|b| format!("{b:02x}")).collect()
    }

    #[test]
    fn sha256_gives_the_standard_digests() {
        assert_eq!(sha256_hex(b""), "e3b0c44298fc1c149afbf4c8996fb92427ae41e4649b934ca495991b7852b855");
        assert_eq!(sha256_hex(b"abc"), "ba7816bf8f01cfea414140de5dae2223b00361a396177a9cb410ff61f20015ad");
        assert_eq!(
            sha256_hex(b"abcdbcdecdefdefgefghfghighijhijkijkljklmklmnlmnomnopnopq"),
            "248d6a61d20638b8e5c026930c3e6039a33ce45964ff2167f6ecedd419db06c1"
        );
        let million = vec![b'a'; 1_000_000];
        assert_eq!(sha256_hex(&million), "cdc76e5c9914fb9281a1c7e284d73e67f1809a48a497200e046d39ccc7112cd0");
    }

    /// The bytes Java's `ObjectOutputStream` wrote for `new Random(42)` after one `nextGaussian()`.
    #[test]
    fn a_random_serializes_as_java_did() {
        let mut r = JavaRandom::new(42);
        r.next_gaussian();
        let hex: String = serialized(&r).iter().map(|b| format!("{b:02x}")).collect();
        assert_eq!(
            hex,
            "aced0005737200106a6176612e7574696c2e52616e646f6d363296344bf00a530300035a0014686176654e6578744e6578744761\
             75737369616e4400106e6578744e657874476175737369616e4a0004736565647870013fed6bca3812084700000c45c02870bb78"
        );
    }
}
