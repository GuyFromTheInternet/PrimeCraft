//! What the TCP encoding costs: chunks of real terrain (capture, compression at three levels, framing, decoding) and
//! a tick of a crowded server's entity packets, each next to b1.7.3's bytes.
//!
//! ```sh
//! cargo bench -p pc-protocol --bench codec
//! ```

#[path = "../tests/common/mod.rs"]
mod common;

use pc_core::EntityId;
use pc_protocol::chunk_data::ChunkSnapshot;
use pc_protocol::codec::{Decode, Reader, write_frame};
use pc_protocol::packet::{Delta, EntityData, Rotation};
use pc_protocol::{ClientboundPacket, PacketInfo};
use pc_world::chunk::LevelChunk;
use pc_world::dimension::{Dimension, DimensionKind};
use pc_world::entity::synched_entity_data::{DataItem, DataValue};
use std::hint::black_box;
use std::io::Write;
use std::sync::Arc;
use std::time::{Duration, Instant};

/// Runs `f` until about half a second has passed, and returns the mean time of one run.
fn time<T>(mut f: impl FnMut() -> T) -> Duration {
    for _ in 0..3 {
        black_box(f());
    }
    let started = Instant::now();
    let mut runs = 0u32;
    while started.elapsed() < Duration::from_millis(500) || runs < 5 {
        black_box(f());
        runs += 1;
    }
    started.elapsed() / runs
}

fn us(d: Duration) -> f64 {
    d.as_secs_f64() * 1e6
}

fn deflate(level: u32, raw: &[u8]) -> Vec<u8> {
    let mut e = flate2::write::DeflateEncoder::new(Vec::new(), flate2::Compression::new(level));
    e.write_all(raw).unwrap();
    e.finish().unwrap()
}

fn chunks() {
    const SEED: i64 = 42;
    let positions: Vec<(i32, i32)> = (0..64).map(|i| (i % 8 - 4, i / 8 - 4)).collect();
    let generator = pc_worldgen::level_source_for(&Dimension::new(DimensionKind::Normal, SEED), SEED);
    let level_chunks: Vec<LevelChunk> = positions
        .iter()
        .map(|&(x, z)| {
            let mut chunk = LevelChunk::from_blocks(x, z, &generator.generate(x, z)[..]);
            chunk.recalc_heightmap_columns(false);
            chunk
        })
        .collect();
    let b173: usize = common::terrain(SEED, &positions).iter().map(|(_, b)| b).sum();
    let n = level_chunks.len() as u32;

    let capture = time(|| level_chunks.iter().for_each(|c| drop(black_box(ChunkSnapshot::capture(c))))) / n;
    let snapshots: Vec<ChunkSnapshot> = level_chunks.iter().map(ChunkSnapshot::capture).collect();
    let raws: Vec<Vec<u8>> = snapshots
        .iter()
        .map(|s| {
            let mut raw = Vec::new();
            s.write_uncompressed(&mut raw);
            raw
        })
        .collect();
    let raw_len: usize = raws.iter().map(Vec::len).sum();

    println!("Chunks: {n} of real terrain (seed {SEED}), per chunk");
    println!("  capture from a LevelChunk        {:8.1} us", us(capture));
    println!("  raw sections                     {:8} bytes (b1.7.3's raw: 81920)", raw_len / n as usize);
    println!("  b1.7.3's packet (zlib, level 6)  {:8} bytes", b173 / n as usize);
    for level in [1, 6, 9] {
        let t = time(|| raws.iter().map(|r| deflate(level, r).len()).sum::<usize>()) / n;
        let size: usize = raws.iter().map(|r| deflate(level, r).len()).sum();
        let marker = if level == 6 { "  <- used" } else { "" };
        println!("  deflate level {level}                  {:8.1} us, {:6} bytes{marker}", us(t), size / n as usize);
    }

    let packets: Vec<ClientboundPacket> =
        level_chunks.iter().map(|c| ClientboundPacket::ChunkData(Arc::new(ChunkSnapshot::capture(c)))).collect();
    for p in &packets {
        if let ClientboundPacket::ChunkData(c) = p {
            c.compressed();
        }
    }
    let mut scratch = Vec::new();
    let mut out = Vec::new();
    let encode = time(|| {
        out.clear();
        for p in &packets {
            write_frame(p, &mut scratch, &mut out);
        }
        out.len()
    });
    let framed = out.clone();
    println!(
        "  frame, compressed already        {:8.0} ns ({:.0} MB/s)",
        (encode / n).as_nanos(),
        framed.len() as f64 / encode.as_secs_f64() / 1e6
    );
    let frames = split(&framed);
    let decode = time(|| frames.iter().for_each(|f| drop(black_box(ClientboundPacket::decode(f).unwrap()))));
    println!("  decode (inflate, read sections)  {:8.1} us", us(decode / n));
    let to_chunk = time(|| snapshots.iter().for_each(|s| drop(black_box(s.to_level_chunk()))));
    println!("  to a LevelChunk                  {:8.1} us", us(to_chunk / n));
    println!("  on the wire                      {:8} bytes", framed.len() / n as usize);
    println!();
}

/// The payloads of a run of frames.
fn split(bytes: &[u8]) -> Vec<&[u8]> {
    let mut frames = Vec::new();
    let mut r = Reader::new(bytes);
    while r.remaining() > 0 {
        let len = r.count(usize::MAX).unwrap();
        frames.push(r.take(len).unwrap());
    }
    frames
}

/// One tick of a crowded server: 1000 tracked entities that all moved and turned, a quarter that also changed speed,
/// one in twenty teleported (b1.7.3's tracker did that every 400 ticks, and for big moves) and one in fifty with new
/// data.
fn entity_tick() {
    let mut rng = common::Rng::new(1);
    let mut packets = Vec::new();
    let mut b173 = 0;
    for i in 0..1000 {
        let entity = EntityId(1000 + i);
        let angle = |rng: &mut common::Rng| ((rng.below(255) as i32 - 127) * 360) as f32 / 256.0;
        let delta = Delta {
            xa: (rng.below(17) as i32 - 8) as f64 / 32.0,
            ya: (rng.below(9) as i32 - 4) as f64 / 32.0,
            za: (rng.below(17) as i32 - 8) as f64 / 32.0,
        };
        let rot = Rotation { y_rot: angle(&mut rng), x_rot: angle(&mut rng) };
        packets.push(ClientboundPacket::MoveEntity { entity, delta: Some(delta), rot: Some(rot) });
        b173 += 10;
        if i % 4 == 0 {
            let m = |rng: &mut common::Rng| (rng.below(3000) as i32 - 1500) as f64 / 8000.0;
            packets.push(ClientboundPacket::SetEntityMotion {
                entity,
                xd: m(&mut rng),
                yd: m(&mut rng),
                zd: m(&mut rng),
            });
            b173 += 11;
        }
        if i % 20 == 0 {
            let p = |rng: &mut common::Rng| (rng.below(64_000) as i32 - 32_000) as f64 / 32.0;
            packets.push(ClientboundPacket::TeleportEntity {
                entity,
                x: p(&mut rng),
                y: 64.0 + rng.below(32) as f64 / 32.0,
                z: p(&mut rng),
                y_rot: angle(&mut rng),
                x_rot: angle(&mut rng),
            });
            b173 += 19;
        }
        if i % 50 == 0 {
            let data = EntityData(vec![DataItem::new(0, DataValue::Byte(rng.below(4) as i8))]);
            packets.push(ClientboundPacket::SetEntityData { entity, data });
            b173 += 8;
        }
    }
    let n = packets.len();
    let mut scratch = Vec::new();
    let mut out = Vec::new();
    let encode = time(|| {
        out.clear();
        for p in &packets {
            write_frame(p, &mut scratch, &mut out);
        }
        out.len()
    });
    let framed = out.clone();
    let frames = split(&framed);
    let decode = time(|| frames.iter().for_each(|f| drop(black_box(ClientboundPacket::decode(f).unwrap()))));
    let estimated: usize = packets.iter().map(PacketInfo::estimated_size).sum();
    println!("Entity tick: {n} packets for 1000 entities");
    println!(
        "  encode   {:8.1} us ({:.0} ns a packet, {:.1} M packets/s)",
        us(encode),
        encode.as_nanos() as f64 / n as f64,
        n as f64 / encode.as_secs_f64() / 1e6
    );
    println!(
        "  decode   {:8.1} us ({:.0} ns a packet, {:.1} M packets/s)",
        us(decode),
        decode.as_nanos() as f64 / n as f64,
        n as f64 / decode.as_secs_f64() / 1e6
    );
    println!("  bytes    {:8} (b1.7.3: {b173}; estimated for the backlog: {estimated})", framed.len());
    println!();
}

/// What the tick thread pays for a TCP send: the packet goes on a queue, compression goes to the pool.
fn send_cost() {
    use pc_protocol::tcp::{self, TcpConfig};
    let listener = std::net::TcpListener::bind("127.0.0.1:0").unwrap();
    let client = tcp::connect(listener.local_addr().unwrap()).unwrap();
    let server = tcp::accept_link(listener.accept().unwrap().0, &TcpConfig::server()).unwrap();
    let mut rng = common::Rng::new(3);
    let packets: Vec<ClientboundPacket> =
        (0..2000).map(|i| common::clientbound(&mut rng, [30, 32, 17, 35][i % 4])).collect();
    let started = Instant::now();
    for p in &packets {
        server.send(p.clone()).unwrap();
    }
    server.flush();
    let send = started.elapsed();
    let mut got = 0;
    while got < packets.len() {
        if client.try_recv().unwrap().is_some() {
            got += 1;
        }
    }
    let round = started.elapsed();
    println!("TCP link, localhost: 2000 small packets");
    println!("  send on the owner's thread  {:8.1} us ({:.0} ns a packet)", us(send), send.as_nanos() as f64 / 2000.0);
    println!("  all received                {:8.1} us", us(round));
}

fn main() {
    chunks();
    entity_tick();
    send_cost();
}
