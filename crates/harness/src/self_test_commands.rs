//! The self tests (Java: `SelfTestCommands`): the renderer's machinery checked against the plain old way on the world
//! as it is, and the renderer's switches for comparing pictures.
//!
//! The drawn world is the client's level: the tests are of drawing, and the client's level is what is drawn. The old
//! way is b1.7.3's `Chunk.rebuild`: the level through a `Region` a block wider than the section, every block of the
//! layer handed to the block renderer. With fancy graphics Java switched the leaves themselves so that they no longer
//! hid the faces next to them; the old way's world here answers for them instead, as the snapshot does.

use crate::args::Args;
use crate::command_registry::CommandRegistry;
use crate::harness_command::{CommandResult, Pending, done, pending};
use crate::harness_exception::{HResult, HarnessException};
use crate::reply::Reply;
use crate::test_harness::TestHarness;
use crate::{fmt_fixed, out};
use pc_core::java::JavaRandom;
use pc_core::java::{double_to_string, float_to_string};
use pc_core::mth;
use pc_core::phys::Aabb;
use pc_render::gpu::vertex_layout::Vertex;
use pc_render::terrain::biome_cache::BiomeCache;
use pc_render::terrain::block_icons::BlockIcons;
use pc_render::terrain::block_renderer::{BlockRenderer, MeshSettings};
use pc_render::terrain::buffer_arena::BufferArena;
use pc_render::terrain::quad_slicer::{self, QuadSlicer};
use pc_render::terrain::section_mesh::{LAYERS, SectionMesh};
use pc_render::terrain::section_mesher::{SectionMesher, is_solid_cube};
use pc_render::terrain::section_snapshot::SectionSnapshot;
use pc_render::terrain::section_visibility::SectionVisibility;
use pc_render::tesselator::Tesselator;
use pc_world::block::blocks;
use pc_world::block_entity::BlockEntity;
use pc_world::ids::block as ids;
use pc_world::level::region::Region;
use pc_world::level::{Level, LevelSource, colormap};
use std::collections::{HashSet, VecDeque};
use std::panic::{AssertUnwindSafe, catch_unwind};
use std::sync::atomic::{AtomicUsize, Ordering};
use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant};

/// Bytes a vertex takes, as the graphics card reads it.
const STRIDE: usize = 32;

/// The groups the quad slicer lays a solid layer out in, as this test reckons them, in order.
const GROUPS: [&str; 14] = [
    "no shadow",
    "solid +x",
    "other +x",
    "other -x",
    "solid -x",
    "solid -y",
    "other -y",
    "other +y",
    "solid +y",
    "unaligned",
    "solid +z",
    "other +z",
    "other -z",
    "solid -z",
];
const WAYS: [&str; 6] = ["+x", "-x", "+y", "-y", "+z", "-z"];

/// Whether the game keeps the shadow map's faces edge on to the light, as it starts (`TerrainRenderer`'s default).
const DEFAULT_EDGE_ON: bool = true;

pub fn register(r: &mut CommandRegistry) {
    r.group("self-tests");
    r.add(
        "selftest",
        "mesher [radius=<sections>] [threads=<n>] [repeat=<n>] | biomes [radius=<chunks>] | scramble <x y z> <size> \
         [seed=<n>] [exclude=<id>,<id>...] | arena [ops=<n>] [seed=<n>] | slices [radius=<chunks>] | faceculling \
         on|off|exact [world|shadow] | occlusion on|off | visibility [radius=<chunks>] [random=<n>] [seed=<n>] | \
         shadowlight | terrain | quads <x y z> [within=<blocks>] | memory",
        "Test the renderer's machinery against the plain old way on the world as it is; fails on the first difference. \
         'mesher' builds every section within 'radius' chunks (default 4) of the camera both ways and compares the \
         vertices to the byte, then on 'threads' threads at once (default 4), 'repeat' times each (default 3), while \
         the game keeps drawing. 'biomes' compares grass and leaf colours from the cache with the world's. 'scramble' \
         fills a box with every kind of block in every state, at random (raw placement), for 'mesher' to chew on; \
         settle before testing. 'slices' sorts every section's solid quads into groups by the way they face and checks \
         them against a plain reckoning of each quad. 'faceculling' switches leaving out the groups that cannot show on \
         or off, for comparing pictures ('exact' keeps the faces edge on to the light in the shadow map, which then \
         comes out the same to the bit). 'shadowlight' checks the way the shadow pass took the light to lie against \
         the shadow map's own.",
        self_test,
    );
}

fn self_test(h: &mut TestHarness, a: &mut Args, out: &mut Reply) -> CommandResult {
    let what = a.next("test")?;
    match what.to_lowercase().as_str() {
        "mesher" => {
            let radius = a.option_int("radius", 4)?;
            let threads = a.option_int("threads", 4)?;
            let repeat = a.option_int("repeat", 3)?;
            a.end()?;
            mesher(h, out, radius, threads, repeat)
        }
        "biomes" => {
            let radius = a.option_int("radius", 8)?;
            a.end()?;
            biomes(h, out, radius)?;
            done()
        }
        "arena" => {
            let ops = a.option_int("ops", 100000)?;
            let seed = a.option_int("seed", 1)?;
            a.end()?;
            arena(out, ops, seed);
            done()
        }
        "scramble" => {
            let p = a.next_block_pos()?;
            let size = a.next_int("size")?;
            let seed = a.option_int("seed", 1)?;
            let exclude = a.option("exclude");
            a.end()?;
            scramble(h, out, p, size, seed, exclude.as_deref())?;
            done()
        }
        "slices" => {
            let radius = a.option_int("radius", 4)?;
            a.end()?;
            slices(h, out, radius)?;
            done()
        }
        "faceculling" => {
            let state = a.next("on, off or exact")?.to_lowercase();
            let pass = if a.has_next() { a.next("world or shadow")?.to_lowercase() } else { "both".to_string() };
            a.end()?;
            if state != "on" && state != "off" && state != "exact" {
                return Err(a.bad("on, off or exact", &state));
            }
            if pass != "both" && pass != "world" && pass != "shadow" {
                return Err(a.bad("world or shadow", &pass));
            }
            let on = state != "off";
            let terrain = h.client.drawing_mut().renderer.terrain_mut();
            if pass != "shadow" {
                terrain.face_culling = on;
            }
            if pass != "world" {
                terrain.shadow_culling = on;
                // 'on' leaves out what the game leaves out; 'exact' keeps the faces edge on to the light whatever the
                // game does.
                if state == "exact" {
                    terrain.shadow_edge_on = true;
                } else if state == "on" {
                    terrain.shadow_edge_on = DEFAULT_EDGE_ON;
                }
            }
            let shadow = if !terrain.shadow_culling {
                "off"
            } else if terrain.shadow_edge_on {
                "on, edge on kept"
            } else {
                "on"
            };
            out!(
                out,
                "face culling by groups: world's pass {}, shadow map's {shadow}",
                if terrain.face_culling { "on" } else { "off" }
            );
            done()
        }
        "shadowlight" => {
            a.end()?;
            shadow_light(h, out);
            done()
        }
        "terrain" => {
            a.end()?;
            out.line(h.client.drawing().renderer.terrain().gather_build_stats());
            done()
        }
        "quads" => {
            let p = a.next_block_pos()?;
            let within = a.option_double("within", 1.0)? as f32;
            a.end()?;
            quads(h, out, p, within)?;
            done()
        }
        "memory" => {
            a.end()?;
            // Java collected its garbage three times and printed the heap. Memory here is given back as it is let go
            // of, so there is no heap to collect; the terrain's buffer, the largest part, is what the renderer says.
            out!(
                out,
                "no garbage collector here: memory is given back as it is let go of; {}",
                h.client.drawing().renderer.terrain().gather_build_stats()
            );
            done()
        }
        "occlusion" => {
            let state = a.next("on or off")?.to_lowercase();
            a.end()?;
            if state != "on" && state != "off" {
                return Err(a.bad("on or off", &state));
            }
            h.client.drawing_mut().renderer.terrain_mut().occlusion_culling = state == "on";
            out!(out, "occlusion culling {state}");
            done()
        }
        "visibility" => {
            let radius = a.option_int("radius", 4)?;
            let random = a.option_int("random", 2000)?;
            let seed = a.option_int("seed", 1)?;
            a.end()?;
            visibility(h, out, radius, random, seed)?;
            done()
        }
        _ => Err(a.bad(
            "test (mesher, biomes, scramble, arena, slices, faceculling, occlusion, visibility, shadowlight or terrain)",
            &what,
        )),
    }
}

/// The client's level, which is what is drawn.
fn client_level(h: &TestHarness) -> HResult<&Level> {
    h.require_level()?;
    h.client.play.level.as_ref().map(|cl| &cl.level).ok_or_else(|| HarnessException::new("No world loaded"))
}

/// What the terrain draws with now: the block icons and the settings.
fn look(h: &TestHarness) -> (Arc<BlockIcons>, MeshSettings) {
    let terrain = h.client.drawing().renderer.terrain();
    (terrain.icons().clone(), terrain.settings())
}

/// The chunk the camera stands in.
fn camera_chunk(h: &TestHarness) -> HResult<(i32, i32)> {
    let pose = h.view_pose()?;
    Ok((mth::floor_f64(pose[0]) >> 4, mth::floor_f64(pose[2]) >> 4))
}

/// Java's `Math.signum(float)`: nought and NaN stay as they are.
fn signum(v: f32) -> f32 {
    if v == 0.0 || v.is_nan() { v } else { v.signum() }
}

/// Java's `Float.compare(a, b) == 0`.
fn float_same(a: f32, b: f32) -> bool {
    a.to_bits() == b.to_bits() || (a.is_nan() && b.is_nan())
}

// ---- slices ------------------------------------------------------------------------------------------------------------

/// Sorts the solid layer of every section round the camera into groups, and checks the result against this test's own
/// reckoning of each quad: the same quads, each in its group, in the order built within each, the groups where they
/// should start, each way's nearest plane, and which quads solid blocks built (by the blocks the mesher was handed).
fn slices(h: &mut TestHarness, out: &mut Reply, radius: i32) -> HResult<()> {
    if quad_slicer::SLOTS != GROUPS.len() {
        out.fail(format!("QuadSlicer has {} groups, this test knows {}", quad_slicer::SLOTS, GROUPS.len()));
        return Ok(());
    }
    let (icons, settings) = look(h);
    let sections = sections_around(h, radius)?;
    let level = client_level(h)?;
    let biomes = Arc::new(BiomeCache::new(level.get_biome_source().clone()));
    let mut mesher = SectionMesher::new();
    let mut slicer = QuadSlicer::new();
    let mut snapshot = SectionSnapshot::new();
    let steps: Arc<Mutex<Vec<Step>>> = Arc::default();
    let sink = steps.clone();
    mesher.trace = Some(Box::new(move |x, y, z, id, layer, before, after| {
        sink.lock().unwrap_or_else(|e| e.into_inner()).push(Step { x, y, z, id, layer, before, after });
    }));
    let mut by_group = [0u64; GROUPS.len()];
    let mut count_sections = 0;
    let mut quads = 0u64;
    let mut mesh = SectionMesh::new(0, 0, 0, 0);
    let registry = blocks();
    for s in sections {
        steps.lock().unwrap_or_else(|e| e.into_inner()).clear();
        snapshot.capture(level, s[0] >> 4, s[1] >> 4, s[2] >> 4, &biomes, settings.fancy);
        mesher.build(&snapshot, &icons, settings, 0, &mut mesh);
        let place = format!("section at {} {} {}", s[0], s[1], s[2]);
        if mesh.layers[0].is_empty() {
            slicer.slice(&mut mesh);
            if mesh.slots.is_some() {
                out.fail(format!("{place}: an empty solid layer was sorted into groups"));
                return Ok(());
            }
            continue;
        }
        let n = mesh.layers[0].len() / 4;
        let before = mesh.layers[0].clone();
        // Which quads solid blocks built, by the blocks handed to the block renderer.
        let mut solid = vec![false; n];
        for step in steps.lock().unwrap_or_else(|e| e.into_inner()).iter() {
            if step.layer == 0 {
                // `getRenderShape() == 0 && isSolidRender()`, with fancy leaves not solid, as Java's switched leaves.
                let cube = registry.get(step.id).is_some_and(|t| is_solid_cube(t, settings));
                for q in step.before / 4..step.after / 4 {
                    solid[q] = cube;
                }
            }
        }
        if mesh.solid.len() != n {
            out.fail(format!("{place}: the mesher marked {} quads as solid or not, of {n}", mesh.solid.len()));
            return Ok(());
        }
        for q in 0..n {
            if mesh.solid[q] != solid[q] {
                let marked = if mesh.solid[q] { "solid" } else { "not solid" };
                out.fail(format!("{place}: quad {q} marked {marked} by the mesher"));
                return Ok(());
            }
        }

        slicer.slice(&mut mesh);
        let after = &mesh.layers[0];
        let mut group = vec![0usize; n];
        let mut count = [0u32; GROUPS.len()];
        let mut bounds: [f32; 6] = std::array::from_fn(|f| if f & 1 == 0 { f32::INFINITY } else { f32::NEG_INFINITY });
        for q in 0..n {
            let name = group_of(&before[q * 4..q * 4 + 4], solid[q]);
            group[q] = GROUPS.iter().position(|g| *g == name).unwrap_or(0);
            count[group[q]] += 1;
            if let Some(way) = way_of(name) {
                let plane = before[q * 4].position[way >> 1];
                bounds[way] = if way & 1 == 0 { bounds[way].min(plane) } else { bounds[way].max(plane) };
            }
        }
        let Some(slots) = mesh.slots else {
            out.fail(format!("{place}: the solid layer was not sorted into groups"));
            return Ok(());
        };
        let mut start = 0;
        for g in 0..GROUPS.len() {
            if slots[g] != start || slots[g + 1] - slots[g] != count[g] {
                out.fail(format!(
                    "{place}: group '{}' starts at {} with {} quads, expected at {start} with {}",
                    GROUPS[g],
                    slots[g],
                    slots[g + 1] - slots[g],
                    count[g]
                ));
                return Ok(());
            }
            start += count[g];
        }
        // The quads in their groups, in the order built within each.
        let mut to = 0;
        for g in 0..GROUPS.len() {
            for q in (0..n).filter(|&q| group[q] == g) {
                let (a, b) = (quad_bytes(&after[to * 4..to * 4 + 4]), quad_bytes(&before[q * 4..q * 4 + 4]));
                if let Some(byte) = (0..a.len()).find(|&i| a[i] != b[i]) {
                    out.fail(format!(
                        "{place}: place {to} of the sorted layer should hold quad {q} (group '{}'), differs at byte {byte}",
                        GROUPS[g]
                    ));
                    return Ok(());
                }
                to += 1;
            }
        }
        for f in 0..6 {
            if !float_same(mesh.bounds[f], bounds[f]) {
                out.fail(format!(
                    "{place}: the nearest plane of the {} group is {}, expected {}",
                    WAYS[f],
                    float_to_string(mesh.bounds[f]),
                    float_to_string(bounds[f])
                ));
                return Ok(());
            }
        }
        for g in 0..GROUPS.len() {
            by_group[g] += count[g] as u64;
        }
        count_sections += 1;
        quads += n as u64;
    }
    let spread: Vec<String> = (0..GROUPS.len())
        .map(|g| {
            let share = if quads == 0 { 0.0 } else { 100.0 * by_group[g] as f64 / quads as f64 };
            format!("{} {}%", GROUPS[g], fmt_fixed(share, 1))
        })
        .collect();
    out!(out, "ok: {count_sections} sections, {quads} solid quads, each in its group: {}", spread.join(", "));
    Ok(())
}

/// Which group a quad belongs in, reckoned plainly: no shadow when all four normals are short of half a unit (as the
/// shadow shader reads them); else one of the six ways when its corners all lie on one plane across an axis and each
/// of its two triangles (0 1 2, 2 3 0) either has two corners in one place or plainly faces the same way along it, as
/// a solid block's face or another's; else unaligned.
fn group_of(quad: &[Vertex], solid: bool) -> &'static str {
    let lit = quad.iter().all(|v| {
        let len: f32 = (0..3).map(|i| (v.normal[i] as f32 / 127.0).max(-1.0)).map(|c| c * c).sum();
        len < 0.25
    });
    if lit {
        return "no shadow";
    }
    let p: Vec<[f64; 3]> = quad.iter().map(|v| v.position.map(|c| c as f64)).collect();
    for axis in 0..3 {
        if p[0][axis] != p[1][axis] || p[0][axis] != p[2][axis] || p[0][axis] != p[3][axis] {
            continue;
        }
        let mut sign = 0;
        for t in [triangle_sign(p[0], p[1], p[2], axis), triangle_sign(p[2], p[3], p[0], axis)] {
            if t == 2 {
                return "unaligned";
            }
            if t != 0 {
                if sign != 0 && t != sign {
                    return "unaligned";
                }
                sign = t;
            }
        }
        if sign == 0 {
            return "unaligned";
        }
        let name = match (solid, sign > 0, axis) {
            (true, true, 0) => "solid +x",
            (false, true, 0) => "other +x",
            (false, false, 0) => "other -x",
            (true, false, 0) => "solid -x",
            (true, false, 1) => "solid -y",
            (false, false, 1) => "other -y",
            (false, true, 1) => "other +y",
            (true, true, 1) => "solid +y",
            (true, true, _) => "solid +z",
            (false, true, _) => "other +z",
            (false, false, _) => "other -z",
            (true, false, _) => "solid -z",
        };
        return name;
    }
    "unaligned"
}

/// A triangle's facing along an axis: 1 or -1, 0 if two corners are one point, 2 if too thin to tell.
fn triangle_sign(a: [f64; 3], b: [f64; 3], c: [f64; 3], axis: usize) -> i32 {
    if a == b || b == c || c == a {
        return 0;
    }
    // The normal's part along the axis, (b - a) x (c - a).
    let u = (axis + 1) % 3;
    let w = (axis + 2) % 3;
    let along = (b[u] - a[u]) * (c[w] - a[w]) - (b[w] - a[w]) * (c[u] - a[u]);
    if along.abs() < 1.0E-6 {
        return 2;
    }
    if along > 0.0 { 1 } else { -1 }
}

/// The way a group's name faces, as the quad slicer numbers them (+x 0, -x 1, +y 2, ...).
fn way_of(group: &str) -> Option<usize> {
    WAYS.iter().position(|w| group.ends_with(&format!(" {w}")))
}

// ---- shadowlight -------------------------------------------------------------------------------------------------------

/// Checks the way the last shadow pass took the light to lie (from its model-view) against the shadow map's own:
/// across the sun's path nought exactly, and along y and z the same way.
fn shadow_light(h: &mut TestHarness, out: &mut Reply) {
    let d = h.client.drawing();
    let l = d.renderer.terrain().last_shadow_light();
    let (ly, lz) = (d.shadow.light_y(), d.shadow.light_z());
    let took = format!(
        "{} {} {}, the map's 0 {} {}",
        float_to_string(l[0]),
        float_to_string(l[1]),
        float_to_string(l[2]),
        float_to_string(ly),
        float_to_string(lz)
    );
    if l[0] != 0.0 {
        out.fail(format!("the shadow pass took the light to lie {took}: not exactly across x"));
        return;
    }
    // The same way along y and z, but for a part of nought: then either may be a rounding off it (at noon the matrix
    // has the cosine of a right angle, 6e-17).
    if signum(l[1]) != signum(ly) && (l[1] - ly).abs() > 1.0E-6
        || signum(l[2]) != signum(lz) && (l[2] - lz).abs() > 1.0E-6
    {
        out.fail(format!("the shadow pass took the light to lie {took}: another way"));
        return;
    }
    if (l[1] - ly).abs() > 1.0E-4 || (l[2] - lz).abs() > 1.0E-4 {
        out.fail(format!("the shadow pass took the light to lie {took}: too far from it"));
        return;
    }
    out!(out, "ok: the light lies {took}");
}

// ---- quads -------------------------------------------------------------------------------------------------------------

/// Prints the quads the mesher builds, in the section holding block x, y, z, that have a corner within the given
/// distance of that block's least corner: their corners exactly (in blocks, from the world's corner), normals and
/// layer. For finding where faces fail to meet.
fn quads(h: &mut TestHarness, out: &mut Reply, p: [i32; 3], within: f32) -> HResult<()> {
    let (icons, settings) = look(h);
    let level = client_level(h)?;
    let [x, y, z] = p;
    let (x0, y0, z0) = (x & !15, y & !15, z & !15);
    let biomes = Arc::new(BiomeCache::new(level.get_biome_source().clone()));
    let mut snapshot = SectionSnapshot::new();
    snapshot.capture(level, x0 >> 4, y0 >> 4, z0 >> 4, &biomes, settings.fancy);
    let mut mesh = SectionMesh::new(x0, y0, z0, 0);
    SectionMesher::new().build(&snapshot, &icons, settings, 0, &mut mesh);
    let mut shown = 0;
    for (l, layer) in mesh.layers.iter().enumerate() {
        for (q, quad) in layer.chunks_exact(4).enumerate() {
            let mut near = false;
            let mut line = String::new();
            for v in quad {
                let vx = v.position[0] + x0 as f32;
                let vy = v.position[1] + y0 as f32;
                let vz = v.position[2] + z0 as f32;
                near |= (vx - x as f32).abs() <= within
                    && (vy - y as f32).abs() <= within
                    && (vz - z as f32).abs() <= within;
                line.push_str(&format!(" ({} {} {})", float_to_string(vx), float_to_string(vy), float_to_string(vz)));
            }
            if near {
                let n = quad[0].normal;
                out!(out, "layer {l} quad {q} normal {} {} {}:{line}", n[0], n[1], n[2]);
                shown += 1;
                if shown >= 60 {
                    out.line("(more not shown)");
                    return Ok(());
                }
            }
        }
    }
    Ok(())
}

// ---- visibility --------------------------------------------------------------------------------------------------------

/// Checks which faces of a section connect through it (`SectionVisibility`) against a plain reckoning, face pair by face
/// pair, by a search from all the open cells of one face for any open cell of the other: for every section round the
/// camera, then for random fills of every density and for walls, holes and corners made on purpose.
fn visibility(h: &mut TestHarness, out: &mut Reply, radius: i32, random: i32, seed: i32) -> HResult<()> {
    let mut fast = SectionVisibility::new();
    let sections = sections_around(h, radius)?;
    let level = client_level(h)?;
    let registry = blocks();
    let mut count = 0;
    for s in sections {
        let mut blocking = [false; 4096];
        for y in 0..16 {
            for z in 0..16 {
                for x in 0..16 {
                    let id = level.get_tile(s[0] + x, s[1] + y, s[2] + z);
                    blocking[(y << 8 | z << 4 | x) as usize] =
                        id > 0 && registry.get(id).is_some_and(|t| t.get_render_shape() == 0 && t.is_solid_render());
                }
            }
        }
        if let Some(diff) = compare_visibility(&mut fast, &blocking) {
            out.fail(format!("section at {} {} {}: {diff}", s[0], s[1], s[2]));
            return Ok(());
        }
        count += 1;
    }

    let mut r = JavaRandom::new(seed as i64);
    for n in 0..random {
        let mut blocking = [false; 4096];
        let kind = n % 4;
        if kind == 0 {
            // Noise of some density.
            let density = r.next_float();
            for b in blocking.iter_mut() {
                *b = r.next_float() < density;
            }
        } else if kind == 1 {
            // A full wall across an axis, with a few holes, or none.
            let axis = r.next_int_bounded(3);
            let at = r.next_int_bounded(16);
            for a in 0..16 {
                for b in 0..16 {
                    blocking[cell_on(axis, at, a, b)] = true;
                }
            }
            let holes = r.next_int_bounded(3);
            for _ in 0..holes {
                let (a, b) = (r.next_int_bounded(16), r.next_int_bounded(16));
                blocking[cell_on(axis, at, a, b)] = false;
            }
        } else if kind == 2 {
            // Two walls meeting at a corner (an L across the section), shutting one corner off.
            let a1 = r.next_int_bounded(3);
            let a2 = (a1 + 1 + r.next_int_bounded(2)) % 3;
            let at1 = r.next_int_bounded(16);
            let at2 = r.next_int_bounded(16);
            for u in 0..16 {
                for v in 0..16 {
                    blocking[cell_on(a1, at1, u, v)] = true;
                    blocking[cell_on(a2, at2, u, v)] = true;
                }
            }
            let mut k = r.next_int_bounded(2);
            while k > 0 {
                blocking[r.next_int_bounded(4096) as usize] = false;
                k -= 1;
            }
        } else {
            // A hollow box, open or shut, round random empty space.
            let x0 = r.next_int_bounded(12);
            let y0 = r.next_int_bounded(12);
            let z0 = r.next_int_bounded(12);
            let x1 = x0 + 2 + r.next_int_bounded(16 - x0 - 2);
            let y1 = y0 + 2 + r.next_int_bounded(16 - y0 - 2);
            let z1 = z0 + 2 + r.next_int_bounded(16 - z0 - 2);
            for y in 0..16 {
                for z in 0..16 {
                    for x in 0..16 {
                        let inside = x >= x0 && x <= x1 && y >= y0 && y <= y1 && z >= z0 && z <= z1;
                        let shell = inside && (x == x0 || x == x1 || y == y0 || y == y1 || z == z0 || z == z1);
                        let hollow = x > x0 && x < x1 && y > y0 && y < y1 && z > z0 && z < z1;
                        blocking[(y << 8 | z << 4 | x) as usize] = shell || r.next_float() < 0.6 && !hollow;
                    }
                }
            }
        }
        if let Some(diff) = compare_visibility(&mut fast, &blocking) {
            out.fail(format!("random section {n} (kind {kind}): {diff}"));
            return Ok(());
        }
    }
    out!(out, "ok: {count} sections of the world and {random} made up, every face pair as a plain search finds it");
    Ok(())
}

/// The cell at place `at` along an axis (0 x, 1 y, 2 z), `a` and `b` along the other two.
fn cell_on(axis: i32, at: i32, a: i32, b: i32) -> usize {
    let x = if axis == 0 { at } else { a };
    let y = if axis == 1 {
        at
    } else if axis == 0 {
        a
    } else {
        b
    };
    let z = if axis == 2 { at } else { b };
    (y << 8 | z << 4 | x) as usize
}

/// `None` if the fast reckoning of which faces connect matches the plain one, else the first pair that does not.
fn compare_visibility(fast: &mut SectionVisibility, blocking: &[bool; 4096]) -> Option<String> {
    let got = fast.compute_cells(blocking);
    let names = ["down", "up", "north", "south", "west", "east"];
    for a in 0..6 {
        let reached = reach_from_face(blocking, a);
        for b in 0..6 {
            let expected = (0..4096).any(|i| reached[i] && on_face(i, b));
            let actual = (got >> (a * 6 + b)) & 1 != 0;
            if actual != expected {
                return Some(format!(
                    "{} to {} is {}, a plain search finds {}",
                    names[a],
                    names[b],
                    if actual { "connected" } else { "not connected" },
                    if expected { "a way" } else { "none" }
                ));
            }
        }
    }
    None
}

/// The open cells reachable, through open cells side by side, from the open cells of one face.
fn reach_from_face(blocking: &[bool; 4096], face: usize) -> Vec<bool> {
    let mut reached = vec![false; 4096];
    let mut queue = VecDeque::new();
    for i in 0..4096 {
        if !blocking[i] && on_face(i, face) {
            reached[i] = true;
            queue.push_back(i);
        }
    }
    const STEPS: [[i32; 3]; 6] = [[1, 0, 0], [-1, 0, 0], [0, 1, 0], [0, -1, 0], [0, 0, 1], [0, 0, -1]];
    while let Some(i) = queue.pop_front() {
        let (x, z, y) = ((i & 15) as i32, (i >> 4 & 15) as i32, (i >> 8) as i32);
        for d in STEPS {
            let (nx, ny, nz) = (x + d[0], y + d[1], z + d[2]);
            if !(0..16).contains(&nx) || !(0..16).contains(&ny) || !(0..16).contains(&nz) {
                continue;
            }
            let j = (ny << 8 | nz << 4 | nx) as usize;
            if !blocking[j] && !reached[j] {
                reached[j] = true;
                queue.push_back(j);
            }
        }
    }
    reached
}

/// Whether a cell lies on a face: down, up, north, south, west, east.
fn on_face(i: usize, face: usize) -> bool {
    let (x, z, y) = (i & 15, i >> 4 & 15, i >> 8);
    match face {
        0 => y == 0,
        1 => y == 15,
        2 => z == 0,
        3 => z == 15,
        4 => x == 0,
        _ => x == 15,
    }
}

// ---- mesher ------------------------------------------------------------------------------------------------------------

/// The sections round the camera whose chunks the client has, as block corners.
fn sections_around(h: &TestHarness, radius: i32) -> HResult<Vec<[i32; 3]>> {
    let (cx, cz) = camera_chunk(h)?;
    let level = client_level(h)?;
    let mut sections = Vec::new();
    for x in cx - radius..=cx + radius {
        for z in cz - radius..=cz + radius {
            if !level.has_chunk_at(x << 4, 64, z << 4) {
                continue;
            }
            for y in 0..8 {
                sections.push([x << 4, y << 4, z << 4]);
            }
        }
    }
    Ok(sections)
}

/// One block handed to the block renderer while building, and the vertices built before and after it.
#[derive(Clone, Copy)]
struct Step {
    x: i32,
    y: i32,
    z: i32,
    id: i32,
    layer: usize,
    before: usize,
    after: usize,
}

/// The world as the old way read it: the level through a region, with the leaves answering for fancy graphics as
/// Java's switched leaves did.
struct OldWorld<'a> {
    region: Region<'a>,
    fancy: bool,
}

impl LevelSource for OldWorld<'_> {
    fn get_tile(&self, x: i32, y: i32, z: i32) -> i32 {
        self.region.get_tile(x, y, z)
    }

    fn get_tile_entity(&self, x: i32, y: i32, z: i32) -> Option<&dyn BlockEntity> {
        self.region.get_tile_entity(x, y, z)
    }

    fn get_brightness_min(&self, x: i32, y: i32, z: i32, min: i32) -> f32 {
        self.region.get_brightness_min(x, y, z, min)
    }

    fn get_brightness(&self, x: i32, y: i32, z: i32) -> f32 {
        self.region.get_brightness(x, y, z)
    }

    fn get_light_color(&self, x: i32, y: i32, z: i32, min_block: i32) -> i32 {
        self.region.get_light_color(x, y, z, min_block)
    }

    fn get_data(&self, x: i32, y: i32, z: i32) -> i32 {
        self.region.get_data(x, y, z)
    }

    fn is_solid_render_tile(&self, x: i32, y: i32, z: i32) -> bool {
        if self.fancy && self.region.get_tile(x, y, z) == ids::LEAVES {
            return false;
        }
        self.region.is_solid_render_tile(x, y, z)
    }

    fn is_solid_tile(&self, x: i32, y: i32, z: i32) -> bool {
        self.region.is_solid_tile(x, y, z)
    }

    fn get_grass_color(&self, x: i32, z: i32) -> i32 {
        self.region.get_grass_color(x, z)
    }

    fn get_foliage_color(&self, x: i32, z: i32) -> i32 {
        self.region.get_foliage_color(x, z)
    }
}

/// Builds a section exactly as `Chunk.rebuild` did: the world through a region a block wider than the section, every
/// block of the layer handed to the block renderer. `shape` is the shape left on the renderer before it starts, for
/// finding the blocks that draw with whatever shape was left.
fn build_old_way(
    level: &Level,
    icons: &BlockIcons,
    settings: MeshSettings,
    [x0, y0, z0]: [i32; 3],
    mut trace: Option<&mut Vec<Step>>,
    shape: Option<Aabb>,
) -> SectionMesh {
    let world = OldWorld {
        region: Region::new(level, x0 - 1, y0 - 1, z0 - 1, x0 + 17, y0 + 17, z0 + 17),
        fancy: settings.fancy,
    };
    let mut t = Tesselator::new();
    let mut mesh = SectionMesh::new(x0, y0, z0, 0);
    let registry = blocks();
    for l in 0..LAYERS {
        let (mut next_layer, mut rendered, mut started) = (false, false, false);
        {
            let mut renderer = BlockRenderer::new(&world, icons, settings, &mut t);
            if let Some(shape) = shape {
                renderer.shape = shape;
            }
            for y in y0..y0 + 16 {
                for z in z0..z0 + 16 {
                    for x in x0..x0 + 16 {
                        let id = world.get_tile(x, y, z);
                        if id <= 0 {
                            continue;
                        }
                        if !started {
                            started = true;
                            renderer.t.begin();
                            renderer.t.offset(-x0 as f64, -y0 as f64, -z0 as f64);
                        }
                        let Some(tile) = registry.get(id) else { continue };
                        if tile.get_render_layer() != l as i32 {
                            next_layer = true;
                        } else {
                            let before = renderer.t.vertex_count();
                            rendered |= renderer.tesselate_in_world(tile, x, y, z);
                            // Blocks with no shape draw nothing; the new way does not visit them at all.
                            if let Some(trace) = trace.as_deref_mut()
                                && tile.get_render_shape() != -1
                            {
                                let after = renderer.t.vertex_count();
                                trace.push(Step { x, y, z, id, layer: l, before, after });
                            }
                        }
                    }
                }
            }
        }
        if started {
            t.end_into(&mut mesh.layers[l]);
            t.offset(0.0, 0.0, 0.0);
        } else {
            rendered = false;
        }
        mesh.rendered[l] = rendered;
        if !next_layer {
            break;
        }
    }
    mesh
}

/// A vertex's bytes, as the graphics card reads them.
fn vertex_bytes(v: &Vertex) -> [u8; STRIDE] {
    let mut b = [0u8; STRIDE];
    for i in 0..3 {
        b[i * 4..i * 4 + 4].copy_from_slice(&v.position[i].to_ne_bytes());
    }
    b[12..16].copy_from_slice(&v.uv[0].to_ne_bytes());
    b[16..20].copy_from_slice(&v.uv[1].to_ne_bytes());
    b[20..24].copy_from_slice(&v.color);
    for i in 0..4 {
        b[24 + i] = v.normal[i] as u8;
    }
    b[28..30].copy_from_slice(&v.light[0].to_ne_bytes());
    b[30..32].copy_from_slice(&v.light[1].to_ne_bytes());
    b
}

fn quad_bytes(quad: &[Vertex]) -> Vec<u8> {
    quad.iter().flat_map(vertex_bytes).collect()
}

fn describe_vertex(v: &Vertex) -> String {
    let b = vertex_bytes(v);
    let int_at = |i: usize| u32::from_ne_bytes([b[i], b[i + 1], b[i + 2], b[i + 3]]);
    format!(
        "[pos {} {} {} uv {} {} rgba {:08x} normal {:06x} light {:08x}]",
        fmt_fixed(v.position[0] as f64, 5),
        fmt_fixed(v.position[1] as f64, 5),
        fmt_fixed(v.position[2] as f64, 5),
        fmt_fixed(v.uv[0] as f64, 6),
        fmt_fixed(v.uv[1] as f64, 6),
        int_at(20),
        int_at(24) & 0xFFFFFF,
        int_at(28)
    )
}

/// `None` if the two meshes are the same to the byte, else what differs first.
fn difference(expected: &SectionMesh, actual: &SectionMesh) -> Option<String> {
    if actual.misses != 0 {
        return Some(format!("{} reads beyond the snapshot", actual.misses));
    }
    for l in 0..LAYERS {
        if expected.rendered[l] != actual.rendered[l] {
            return Some(format!("layer {l} drawn {} vs {}", expected.rendered[l], actual.rendered[l]));
        }
        let (e, g) = (&expected.layers[l], &actual.layers[l]);
        if e.is_empty() || g.is_empty() {
            if e.len() != g.len() {
                let count = |v: &Vec<Vertex>| if v.is_empty() { "no".to_string() } else { v.len().to_string() };
                return Some(format!("layer {l}: {} vertices vs {}", count(e), count(g)));
            }
            continue;
        }
        if e.len() != g.len() {
            return Some(format!("layer {l}: {} vertices vs {}", e.len(), g.len()));
        }
        for (v, (ev, gv)) in e.iter().zip(g).enumerate() {
            let (eb, gb) = (vertex_bytes(ev), vertex_bytes(gv));
            if let Some(i) = (0..STRIDE).find(|&i| eb[i] != gb[i]) {
                return Some(format!(
                    "layer {l} vertex {v} (byte {i}): {} vs {}",
                    describe_vertex(ev),
                    describe_vertex(gv)
                ));
            }
        }
    }
    None
}

/// Makes the world round the camera stand still for a test: every chunk within radius chunks, and three more, made
/// and populated on the server (populating a chunk plants trees into its neighbours, which would else change sections
/// already tested) and sent, then the light worked out on both sides. Returns how many light updates the client's
/// level has left when it gave up (none).
fn steady(h: &mut TestHarness, radius: i32) -> HResult<usize> {
    let (cx, cz) = camera_chunk(h)?;
    let deadline = Instant::now() + Duration::from_secs(30);
    {
        let mut s = h.server.get().ok_or_else(|| HarnessException::new("No world loaded"))?;
        let li = h.level_index_of(&s);
        let sl = &mut s.levels[li];
        for _ in 0..2 {
            for x in cx - radius - 3..=cx + radius + 3 {
                for z in cz - radius - 3..=cz + radius + 3 {
                    if !sl.level.has_chunk(x, z) {
                        sl.cache.create(&mut sl.level, x, z);
                    }
                }
            }
        }
        while sl.level.update_lights() && Instant::now() < deadline {}
    }
    h.server.send_all_chunks();
    h.exchange();
    let cl = h.client.play.level.as_mut().ok_or_else(|| HarnessException::new("No world loaded"))?;
    while cl.level.update_lights() && Instant::now() < deadline {}
    Ok(cl.level.get_pending_light_updates())
}

fn mesher(h: &mut TestHarness, out: &mut Reply, radius: i32, threads: i32, repeat: i32) -> CommandResult {
    client_level(h)?;
    let unlit = steady(h, radius)?;
    if unlit > 0 {
        out.fail(format!("{unlit} light updates still queued after 30 s; the world is not steady enough to test"));
        return done();
    }
    let (icons, settings) = look(h);
    let sections = sections_around(h, radius)?;
    let level = client_level(h)?;
    let biomes = Arc::new(BiomeCache::new(level.get_biome_source().clone()));
    // The old way first, on this thread, each result kept to compare against.
    let mut expected = Vec::with_capacity(sections.len());
    let mut mesher = SectionMesher::new();
    let (mut old_nanos, mut new_nanos, mut capture_nanos) = (0u128, 0u128, 0u128);
    let mut quads = 0;
    let mut snapshot = SectionSnapshot::new();
    for &s in &sections {
        let t0 = Instant::now();
        let old = build_old_way(level, &icons, settings, s, None, None);
        let t1 = Instant::now();
        snapshot.capture(level, s[0] >> 4, s[1] >> 4, s[2] >> 4, &biomes, settings.fancy);
        let t2 = Instant::now();
        let mut fresh = SectionMesh::new(s[0], s[1], s[2], 0);
        mesher.build(&snapshot, &icons, settings, 0, &mut fresh);
        let t3 = Instant::now();
        old_nanos += (t1 - t0).as_nanos();
        capture_nanos += (t2 - t1).as_nanos();
        new_nanos += (t3 - t2).as_nanos();
        if let Some(diff) = difference(&old, &fresh) {
            out!(out, "section at {} {} {} differs: {diff}", s[0], s[1], s[2]);
            out.fail(diagnose(level, &icons, settings, &biomes, s));
            return done();
        }
        quads += old.layers.iter().map(|l| l.len() / 4).sum::<usize>();
        expected.push(old);
    }
    let per = |nanos: u128| fmt_fixed(nanos as f64 / 1.0E6 / sections.len().max(1) as f64, 3);
    out!(
        out,
        "{} sections, {quads} quads: the same both ways on the game thread (old way {} ms a section, new way {} ms + {} \
         ms to copy the world)",
        sections.len(),
        per(old_nanos),
        per(new_nanos),
        per(capture_nanos)
    );
    if threads <= 0 {
        return done();
    }

    // Then the new way on several threads at once, from snapshots taken now, while the game goes on drawing.
    let threads = threads as usize;
    let mut copies: Vec<Vec<SectionSnapshot>> = (0..threads).map(|_| Vec::with_capacity(sections.len())).collect();
    for &s in &sections {
        for own in copies.iter_mut() {
            let mut snapshot = SectionSnapshot::new();
            snapshot.capture(level, s[0] >> 4, s[1] >> 4, s[2] >> 4, &biomes, settings.fancy);
            own.push(snapshot);
        }
    }
    let run = MesherRun {
        threads,
        repeat: repeat.max(0) as usize,
        frames: 0,
        sections: Arc::new(sections),
        expected: Arc::new(expected),
        failure: Arc::default(),
        done: Arc::default(),
        built: Arc::default(),
        started: Instant::now(),
        biomes,
        icons,
        settings,
    };
    for (index, own) in copies.into_iter().enumerate() {
        run.spawn(index, own);
    }
    pending(run)
}

/// The first difference a thread found, and its section, if it has one.
type Failure = Arc<Mutex<Option<(String, Option<[i32; 3]>)>>>;

/// The threads of `selftest mesher`, waited for.
struct MesherRun {
    threads: usize,
    repeat: usize,
    frames: u32,
    sections: Arc<Vec<[i32; 3]>>,
    expected: Arc<Vec<SectionMesh>>,
    /// The first difference found, and its section.
    failure: Failure,
    done: Arc<AtomicUsize>,
    built: Arc<AtomicUsize>,
    started: Instant,
    biomes: Arc<BiomeCache>,
    icons: Arc<BlockIcons>,
    settings: MeshSettings,
}

impl MesherRun {
    fn spawn(&self, index: usize, snapshots: Vec<SectionSnapshot>) {
        let (sections, expected) = (self.sections.clone(), self.expected.clone());
        let (failure, done, built) = (self.failure.clone(), self.done.clone(), self.built.clone());
        let (icons, settings, repeat) = (self.icons.clone(), self.settings, self.repeat);
        let failed = move || failure.lock().unwrap_or_else(|e| e.into_inner()).is_some();
        let failure = self.failure.clone();
        let work = move || {
            let mut own = SectionMesher::new();
            let mut fresh = SectionMesh::new(0, 0, 0, 0);
            for round in 0..repeat {
                if failed() {
                    break;
                }
                // Each thread takes the sections in its own order, so they meet in different places.
                let mut order = JavaRandom::new(index as i64 * 31 + round as i64);
                let n = sections.len();
                let start_at = if n == 0 { 0 } else { order.next_int_bounded(n as i32) as usize };
                for k in 0..n {
                    if failed() {
                        break;
                    }
                    let j = (start_at + k * (index * 2 + 1)) % n;
                    let s = sections[j];
                    own.build(&snapshots[j], &icons, settings, 0, &mut fresh);
                    built.fetch_add(1, Ordering::AcqRel);
                    if let Some(diff) = difference(&expected[j], &fresh) {
                        let mut f = failure.lock().unwrap_or_else(|e| e.into_inner());
                        if f.is_none() {
                            *f = Some((
                                format!(
                                    "thread {index}, round {round}: section at {} {} {} differs: {diff}",
                                    s[0], s[1], s[2]
                                ),
                                Some(s),
                            ));
                        }
                    }
                }
            }
        };
        let failure = self.failure.clone();
        std::thread::Builder::new()
            .name(format!("Selftest mesher {index}"))
            .spawn(move || {
                if let Err(e) = catch_unwind(AssertUnwindSafe(work)) {
                    let what = e
                        .downcast_ref::<String>()
                        .cloned()
                        .or_else(|| e.downcast_ref::<&str>().map(|s| s.to_string()))
                        .unwrap_or_default();
                    let mut f = failure.lock().unwrap_or_else(|e| e.into_inner());
                    if f.is_none() {
                        *f = Some((format!("thread {index} panicked: {what}"), None));
                    }
                }
                done.fetch_add(1, Ordering::AcqRel);
            })
            .expect("a self-test thread starts");
    }
}

impl Pending for MesherRun {
    fn poll(&mut self, h: &mut TestHarness, out: &mut Reply) -> HResult<bool> {
        self.frames += 1;
        if self.done.load(Ordering::Acquire) < self.threads {
            return Ok(false);
        }
        let failure = self.failure.lock().unwrap_or_else(|e| e.into_inner()).clone();
        match failure {
            Some((f, at)) => {
                out.line(&f);
                match (at, client_level(h)) {
                    (Some(at), Ok(level)) => {
                        let why = diagnose(level, &self.icons, self.settings, &self.biomes, at);
                        out.fail(format!("on the game thread again: {why}"));
                    }
                    _ => out.fail(f),
                }
            }
            None => out!(
                out,
                "{} builds on {} threads at once, {} each, while {} frames were drawn: all the same ({} ms)",
                self.built.load(Ordering::Acquire),
                self.threads,
                self.repeat,
                self.frames,
                fmt_fixed(self.started.elapsed().as_nanos() as f64 / 1.0E6, 1)
            ),
        }
        Ok(true)
    }

    fn busy(&self) -> bool {
        true
    }
}

/// Builds a section both ways again, block by block, and names the first block whose vertices differ.
fn diagnose(
    level: &Level,
    icons: &BlockIcons,
    settings: MeshSettings,
    biomes: &Arc<BiomeCache>,
    s: [i32; 3],
) -> String {
    let mut old_steps = Vec::new();
    let old = build_old_way(level, icons, settings, s, Some(&mut old_steps), None);
    let new_steps: Arc<Mutex<Vec<Step>>> = Arc::default();
    let sink = new_steps.clone();
    let mut mesher = SectionMesher::new();
    mesher.trace = Some(Box::new(move |x, y, z, id, layer, before, after| {
        sink.lock().unwrap_or_else(|e| e.into_inner()).push(Step { x, y, z, id, layer, before, after });
    }));
    let mut snapshot = SectionSnapshot::new();
    snapshot.capture(level, s[0] >> 4, s[1] >> 4, s[2] >> 4, biomes, settings.fancy);
    let mut fresh = SectionMesh::new(s[0], s[1], s[2], 0);
    mesher.build(&snapshot, icons, settings, 0, &mut fresh);
    if snapshot.misses() > 0 {
        let at = snapshot.first_miss().map_or_else(String::new, |p| format!("{} {} {}", p[0], p[1], p[2]));
        return format!("building it read {at}, beyond the copy of the world");
    }
    let new_steps = new_steps.lock().unwrap_or_else(|e| e.into_inner());
    for (i, (o, g)) in old_steps.iter().zip(new_steps.iter()).enumerate() {
        if o.x != g.x || o.y != g.y || o.z != g.z || o.layer != g.layer {
            return format!(
                "block {i}: the old way drew {} {} {} next, the new way {} {} {}",
                o.x, o.y, o.z, g.x, g.y, g.z
            );
        }
        let what = describe_block(level, o);
        if o.after - o.before != g.after - g.before || o.before != g.before {
            return format!(
                "{what}: the old way built vertices {} to {}, the new way {} to {}",
                o.before, o.after, g.before, g.after
            );
        }
        let (eb, gb) = (&old.layers[o.layer], &fresh.layers[g.layer]);
        for v in o.before..o.after {
            if vertex_bytes(&eb[v]) != vertex_bytes(&gb[v]) {
                return format!(
                    "{what}, its vertex {} of {}: {} vs {}",
                    v - o.before,
                    o.after - o.before,
                    describe_vertex(&eb[v]),
                    describe_vertex(&gb[v])
                );
            }
        }
    }
    format!("no block differs alone: the old way drew {} blocks, the new way {}", old_steps.len(), new_steps.len())
}

fn describe_block(level: &Level, step: &Step) -> String {
    let Some(tile) = blocks().get(step.id) else {
        return format!("block {} {} {} (id {})", step.x, step.y, step.z, step.id);
    };
    let shape = tile.get_shape(level, step.x, step.y, step.z);
    let f4 = |v: f64| fmt_fixed(v, 4);
    format!(
        "block {} {} {} ({}, id {}, data {}, render shape {}; its shape there {} {} {} to {} {} {})",
        step.x,
        step.y,
        step.z,
        tile.get_description_id().unwrap_or("null"),
        step.id,
        level.get_data(step.x, step.y, step.z),
        tile.get_render_shape(),
        f4(shape.x0),
        f4(shape.y0),
        f4(shape.z0),
        f4(shape.x1),
        f4(shape.y1),
        f4(shape.z1)
    )
}

// ---- biomes ------------------------------------------------------------------------------------------------------------

/// Compares the temperature, downfall and colours of every column round the camera from the renderer's biome cache
/// with the world's, to the bit.
fn biomes(h: &mut TestHarness, out: &mut Reply, radius: i32) -> HResult<()> {
    let (cx, cz) = camera_chunk(h)?;
    let level = client_level(h)?;
    let world = level.get_biome_source();
    let cache = BiomeCache::new(world.clone());
    let mut block = pc_world::biome::BiomeBlock::new();
    let mut columns = 0;
    for x in (cx - radius) << 4..(cx + radius + 1) << 4 {
        for z in (cz - radius) << 4..(cz + radius + 1) << 4 {
            world.get_biome_block(&mut block, x, z, 1, 1);
            let (t, d) = (block.temperatures[0], block.downfalls[0]);
            let (ct, cd) = (cache.temperature(x, z), cache.downfall(x, z));
            if t.to_bits() != ct.to_bits() || d.to_bits() != cd.to_bits() {
                out.fail(format!(
                    "column {x} {z}: temperature {} downfall {} from the world, {} {} from the cache",
                    double_to_string(t),
                    double_to_string(d),
                    double_to_string(ct),
                    double_to_string(cd)
                ));
                return Ok(());
            }
            if level.get_grass_color(x, z) != colormap::GRASS.get(ct, cd)
                || level.get_foliage_color(x, z) != colormap::FOLIAGE.get(ct, cd)
            {
                out.fail(format!("column {x} {z}: colours differ"));
                return Ok(());
            }
            columns += 1;
        }
    }
    out!(out, "{columns} columns: temperature, downfall and colours the same to the bit");
    Ok(())
}

// ---- arena -------------------------------------------------------------------------------------------------------------

/// Takes and gives back ranges of a [`BufferArena`] at random, growing it now and then, and checks every answer
/// against a plain model of which units are taken: a range given out must be free and the best fit (the smallest free
/// stretch that holds it, from its start); a refusal must mean no free stretch is big enough; and the free stretches
/// must always be the same in both.
fn arena(out: &mut Reply, ops: i32, seed: i32) {
    let mut random = JavaRandom::new(seed as i64);
    let mut capacity: i32 = 4096;
    let mut arena = BufferArena::new(capacity as u64);
    let mut taken = vec![false; 1 << 20];
    let mut live: Vec<(u64, u64)> = Vec::new();
    let (mut allocations, mut refusals, mut frees, mut grows) = (0, 0, 0, 0);
    for op in 0..ops {
        let kind = random.next_int_bounded(100);
        // Grows now and then up to 16k units: the model checks every unit for every request.
        if kind < 1 && capacity < 16384 {
            let new_capacity = capacity + 1 + random.next_int_bounded(capacity);
            arena.grow(new_capacity as u64);
            capacity = new_capacity;
            grows += 1;
        } else if kind < 55 || live.is_empty() {
            // Mostly small sizes, now and then a big one, as sections are.
            let size = if random.next_int_bounded(10) == 0 {
                1 + random.next_int_bounded(capacity)
            } else {
                1 + random.next_int_bounded(64)
            };
            let start = arena.allocate(size as u64);
            // The model: every maximal free stretch.
            let (mut best, mut best_length) = (-1i32, i32::MAX);
            let mut i = 0;
            while i < capacity {
                if taken[i as usize] {
                    i += 1;
                    continue;
                }
                let mut j = i;
                while j < capacity && !taken[j as usize] {
                    j += 1;
                }
                let length = j - i;
                if length >= size && (length < best_length || length == best_length && i < best) {
                    best = i;
                    best_length = length;
                }
                i = j;
            }
            match start {
                None => {
                    if best >= 0 {
                        out.fail(format!("op {op}: refused {size} units, but {best_length} free from {best}"));
                        return;
                    }
                    refusals += 1;
                }
                Some(start) => {
                    if best < 0 {
                        out.fail(format!("op {op}: gave {size} units at {start}, but no free stretch is that big"));
                        return;
                    }
                    // The stretch it came from must be a best fit (equal sizes may be picked either way) and start there.
                    let mut from = start as i32;
                    while from > 0 && !taken[from as usize - 1] {
                        from -= 1;
                    }
                    let mut to = start as i32;
                    while to < capacity && !taken[to as usize] {
                        to += 1;
                    }
                    if from as u64 != start || to - from != best_length {
                        out.fail(format!(
                            "op {op}: gave {size} units at {start} from a free stretch {from}+{}, the best fit is \
                             {best_length} long",
                            to - from
                        ));
                        return;
                    }
                    for k in 0..size as u64 {
                        taken[(start + k) as usize] = true;
                    }
                    live.push((start, size as u64));
                    allocations += 1;
                }
            }
        } else {
            let (start, size) = live.remove(random.next_int_bounded(live.len() as i32) as usize);
            arena.free(start, size);
            for k in 0..size {
                taken[(start + k) as usize] = false;
            }
            frees += 1;
        }

        if op % 1000 == 0 || op == ops - 1 {
            arena.verify();
            let mut used = 0u64;
            let mut stretches = 0usize;
            for i in 0..capacity as usize {
                if taken[i] {
                    used += 1;
                } else if i == 0 || taken[i - 1] {
                    stretches += 1;
                }
            }
            if used != arena.used() || stretches != arena.free_ranges() || arena.capacity() != capacity as u64 {
                out.fail(format!(
                    "op {op}: arena says {} used in {} free stretches of {}, the model {used} in {stretches} of {capacity}",
                    arena.used(),
                    arena.free_ranges(),
                    arena.capacity()
                ));
                return;
            }
        }
    }
    // Everything given back must leave one free stretch the size of the whole.
    for (start, size) in live {
        arena.free(start, size);
    }
    arena.verify();
    if arena.used() != 0 || arena.free_ranges() != 1 || arena.largest_free() != capacity as u64 {
        out.fail(format!(
            "after giving everything back: {} used, {} free stretches",
            arena.used(),
            arena.free_ranges()
        ));
        return;
    }
    out!(
        out,
        "{ops} operations: {allocations} ranges given, {refusals} refused, {frees} given back, {grows} growths; every \
         answer as the model has it"
    );
}

// ---- scramble ----------------------------------------------------------------------------------------------------------

/// Fills the box from x, y, z, size blocks a side, with blocks of every kind in every state at random, placed raw (no
/// reactions), so that the mesher meets every shape beside every other: stairs on fences, water against glass, doors
/// half in the box, rails on slopes, levers on every face. The blocks go into the server's level and reach the client
/// as changes; light is worked out as the game does.
fn scramble(
    h: &mut TestHarness,
    out: &mut Reply,
    [x0, y0, z0]: [i32; 3],
    size: i32,
    seed: i32,
    exclude: Option<&str>,
) -> HResult<()> {
    if !(1..=64).contains(&size) {
        return Err(HarnessException::new("size must be 1 to 64"));
    }
    client_level(h)?;
    // Held still from here on: the world would react to blocks in states it never makes, and the test is of drawing
    // them, not of what they do. Freezing a world that ran, it starts the animated textures over and settles the
    // torches' flicker, as 'freeze on' does, so that the pictures taken of it do not depend on how long it ran.
    if !h.world_frozen {
        h.world_frozen = true;
        h.restart_animations();
        h.client.settle_atmosphere();
    }
    let (icons, settings) = look(h);
    let mut excluded = [0; 2];
    let mut states = {
        let cl = h.client.play.level.as_mut().ok_or_else(|| HarnessException::new("No world loaded"))?;
        drawable_states(&mut cl.level, &icons, settings, [x0, (y0 + size + 4).min(120), z0], &mut excluded)
    };
    // Blocks left out on request: those whose look changes from run to run (fire's flames), for pictures to compare.
    if let Some(exclude) = exclude {
        let mut ids = HashSet::new();
        for id in exclude.split(',') {
            let id = id.trim();
            ids.insert(
                crate::args::parse_java_int(id)
                    .ok_or_else(|| HarnessException(format!("For input string: \"{id}\"")))?,
            );
        }
        states.retain(|state| !ids.contains(&state.0));
    }
    let mut random = JavaRandom::new(seed as i64);
    let mut placed = 0;
    h.with_server_level(|level| {
        for x in x0..x0 + size {
            for y in y0.max(1)..(y0 + size).min(127) {
                for z in z0..z0 + size {
                    // A third air, so that faces show and light gets in; the rest any block in any state it can be
                    // drawn in.
                    let (id, data) = if random.next_int_bounded(3) == 0 {
                        (0, 0)
                    } else {
                        states[random.next_int_bounded(states.len() as i32) as usize]
                    };
                    level.set_tile_and_data_raw(x, y, z, id, data);
                    level.send_tile_updated(x, y, z);
                    placed += 1;
                }
            }
        }
    })?;
    h.exchange();
    out!(
        out,
        "placed {placed} blocks in {} states the game draws the same every time (left out: {} that crash its \
         renderer, {} that draw with whatever shape was left before; the game never makes either); world held still",
        states.len(),
        excluded[0],
        excluded[1]
    );
    Ok(())
}

/// Every block in every data value the block renderer draws, and draws the same whatever it drew before, found by
/// drawing each alone, the old way, at the first corner of the section holding x, y, z. Some values are never made by
/// the game: some crash the renderer (a piston facing a seventh way), and some set no shape of their own (a button
/// facing up), so they take whatever shape the renderer last drew with. Those are left out; the counts are kept in
/// `excluded`. The block that was there is put back after.
fn drawable_states(
    level: &mut Level,
    icons: &BlockIcons,
    settings: MeshSettings,
    [x, y, z]: [i32; 3],
    excluded: &mut [i32; 2],
) -> Vec<(i32, i32)> {
    let mut states = Vec::new();
    // The section's first corner: blocks are drawn bottom to top, row by row, so nothing in the section is drawn before
    // the block put there, and nothing can set the shape first.
    let corner = [x & !15, y & !15, z & !15];
    let [x, y, z] = corner;
    let (old_id, old_data) = (level.get_tile(x, y, z), level.get_data(x, y, z));
    let first = Aabb::new(0.11, 0.13, 0.17, 0.71, 0.73, 0.77);
    let second = Aabb::new(0.21, 0.23, 0.27, 0.61, 0.63, 0.67);
    // A renderer's panic is counted, not printed.
    let hook = std::panic::take_hook();
    std::panic::set_hook(Box::new(|_| {}));
    for id in 1..256 {
        if blocks().get(id).is_none() {
            continue;
        }
        for data in 0..16 {
            level.set_tile_and_data_raw(x, y, z, id, data);
            let level = &*level;
            let same = catch_unwind(AssertUnwindSafe(|| {
                // Drawn after two different shapes were left on the renderer: the same both times, or it depends on
                // what was drawn before it.
                let a = build_old_way(level, icons, settings, corner, None, Some(first));
                let b = build_old_way(level, icons, settings, corner, None, Some(second));
                difference(&a, &b).is_none()
            }));
            match same {
                Ok(true) => states.push((id, data)),
                Ok(false) => excluded[1] += 1,
                Err(_) => excluded[0] += 1,
            }
        }
    }
    std::panic::set_hook(hook);
    level.set_tile_and_data_raw(x, y, z, old_id, old_data);
    states
}
