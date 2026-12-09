//! Placing, inspecting and acting on blocks (Java: `BlockCommands`).
//!
//! Blocks are set and read on the server's level, the truth; the client sees the changes when packets next go
//! through ([`TestHarness::exchange`]), before the next command. The player's acts (`break`, `use`, `hit`) are the
//! server's game mode's, as b1.7.3's single-player game did them at once; `mine` digs through the client's game mode
//! tick by tick, as holding the button does.

use crate::args::Args;
use crate::command_registry::CommandRegistry;
use crate::harness_command::{CommandResult, done, pending};
use crate::harness_exception::{HResult, HarnessException};
use crate::reply::Reply;
use crate::test_harness::TestHarness;
use crate::{fmt_fixed, out, registries};
use pc_nbt::{CompoundTag, snbt};
use pc_world::block::blocks;
use pc_world::level::Level;
use pc_world::level::level_source::LevelSource;
use pc_world::light::LightLayer;
use std::time::Instant;

pub const FACES: [&str; 6] = ["down", "up", "north", "south", "west", "east"];
const MAX_FILL: i64 = 262144;

/// A block face: 0-5 or down, up, north (-z), south (+z), west (-x), east (+x).
pub fn face(a: &Args, s: &str) -> HResult<i32> {
    for (i, f) in FACES.iter().enumerate() {
        if f.eq_ignore_ascii_case(s) || i.to_string() == s {
            return Ok(i as i32);
        }
    }
    Err(a.bad("face (0-5 or down/up/north/south/west/east)", s))
}

/// The next argument as a face.
pub fn next_face(a: &mut Args) -> HResult<i32> {
    let s = a.next("face")?;
    face(a, &s)
}

pub fn face_name(face: i32) -> String {
    if (0..6).contains(&face) { FACES[face as usize].to_string() } else { face.to_string() }
}

fn check_height(y: i32) -> HResult<()> {
    if !(0..=127).contains(&y) {
        return Err(HarnessException(format!("y must be between 0 and 127, not {y}")));
    }
    Ok(())
}

pub fn register(r: &mut CommandRegistry) {
    r.group("blocks");
    r.add(
        "setblock",
        "<x> <y> <z> <block>[:data] [raw]",
        "Place a block like the game does (it reacts and its neighbours update). 'raw' writes it with no reaction, so \
         it stays even where it could not survive.",
        |h, a, out| {
            let raw = a.flag("raw");
            let p = a.next_block_pos()?;
            let (id, data) = registries::parse_block(&a.next("block")?)?;
            a.end()?;
            check_height(p[1])?;
            let text = h.with_server_level(|l| {
                set(l, p[0], p[1], p[2], id, data, raw);
                describe_short(l, p[0], p[1], p[2])
            })?;
            h.exchange();
            out!(out, "{} {} {} is now {text}", p[0], p[1], p[2]);
            done()
        },
    );
    r.add(
        "fill",
        "<x1> <y1> <z1> <x2> <y2> <z2> <block>[:data] [raw] [hollow]",
        "Fill a box with a block ('hollow' only does the shell; 'air' clears). 'raw' skips block reactions.",
        fill,
    );
    r.add(
        "structure",
        "konsent <x> <y> <z> [rot=<0-3>] [seed=<n>] | find [<x> <z>] [regions=<n>]",
        "Build the abandoned ZhK Konsent block of flats and its site with its north-west ground-floor corner at x y z \
         (rot turns it clockwise), or find where the world's own generator puts the nearest one.",
        structure,
    );
    r.add(
        "setdata",
        "<x> <y> <z> <data> [raw]",
        "Change only the data value (facing, colour, growth...) of a block.",
        |h, a, out| {
            let raw = a.flag("raw");
            let p = a.next_block_pos()?;
            let data = a.next_int("data")?;
            a.end()?;
            let text = h.with_server_level(|l| {
                if raw {
                    l.set_data_no_update(p[0], p[1], p[2], data);
                    l.send_tile_updated(p[0], p[1], p[2]);
                } else {
                    l.set_data(p[0], p[1], p[2], data);
                }
                describe_short(l, p[0], p[1], p[2])
            })?;
            h.exchange();
            out!(out, "{} {} {} is now {text}", p[0], p[1], p[2]);
            done()
        },
    );
    r.add(
        "block",
        "<x> <y> <z>",
        "Everything about a block: id, data, names, material, shape, light, biome and tile entity NBT.",
        |h, a, out| {
            let p = a.next_block_pos()?;
            a.end()?;
            let lines = h.with_server_level(|l| describe(l, p[0], p[1], p[2]))?;
            for line in lines {
                out.line(line);
            }
            done()
        },
    );
    r.add(
        "break",
        "<x> <y> <z>",
        "Break a block as the player does in survival: effects, tool wear and drops.",
        |h, a, out| {
            let p = a.next_block_pos()?;
            a.end()?;
            h.player_id()?;
            let before = h.with_server_level(|l| describe_short(l, p[0], p[1], p[2]))?;
            let (tile, data) = h.with_server_level(|l| (l.get_tile(p[0], p[1], p[2]), l.get_data(p[0], p[1], p[2])))?;
            if tile == 0 {
                return Err(HarnessException(format!("There is no block at {} {} {}", p[0], p[1], p[2])));
            }
            // The breaker's own client shows the break (the server tells the others), as the game mode does.
            h.client_break_effect(p[0], p[1], p[2], tile, data);
            let changed = h.with_server_player(|sp, level| {
                let mut gm = std::mem::take(&mut sp.game_mode);
                let changed = gm.destroy_block(sp, level, p[0], p[1], p[2]);
                sp.game_mode = gm;
                changed
            })?;
            h.sync_player_inventory()?;
            h.exchange();
            out!(out, "{before} {}", if changed { "broken" } else { "was not broken" });
            done()
        },
    );
    r.add(
        "mine",
        "<x> <y> <z> [face] [ticks=<n>] [max=<ticks>] | stop",
        "Dig a block over time as if holding the attack button on it, with the held tool; waits until it breaks. With \
         ticks= it digs only that long and then holds, so the crack shows in a screenshot; 'mine' on the same block \
         resumes, 'mine stop' lets go.",
        mine,
    );
    r.add(
        "use",
        "<x> <y> <z> [face]",
        "Right-click a block face with the held item: opens chests, flips levers, places the held block against that \
         face...",
        use_,
    );
    r.add(
        "hit",
        "<x> <y> <z> [face]",
        "Left-click a block once (note blocks play, buttons... instant-break blocks break).",
        |h, a, out| {
            let p = a.next_block_pos()?;
            let face = if a.has_next() { next_face(a)? } else { 1 };
            a.end()?;
            h.swing_player()?;
            let before = h.with_server_level(|l| describe_short(l, p[0], p[1], p[2]))?;
            let (tile, data) = h.with_server_level(|l| (l.get_tile(p[0], p[1], p[2]), l.get_data(p[0], p[1], p[2])))?;
            h.with_server_player(|sp, level| {
                let mut gm = std::mem::take(&mut sp.game_mode);
                gm.start_destroy_block(sp, level, p[0], p[1], p[2], face);
                sp.game_mode = gm;
            })?;
            if tile != 0 && h.with_server_level(|l| l.get_tile(p[0], p[1], p[2]))? == 0 {
                h.client_break_effect(p[0], p[1], p[2], tile, data);
            }
            h.sync_player_inventory()?;
            h.exchange();
            let after = h.with_server_level(|l| describe_short(l, p[0], p[1], p[2]))?;
            out!(out, "hit {before}; now {after}");
            done()
        },
    );
    r.add(
        "tiletick",
        "<x> <y> <z> [times]",
        "Give a block random ticks, as the world does over time: crops grow, saplings become trees, fire spreads...",
        |h, a, out| {
            let p = a.next_block_pos()?;
            let times = if a.has_next() { a.next_int("times")? } else { 1 };
            a.end()?;
            let text = h.with_server_level(|l| {
                for _ in 0..times {
                    let id = l.get_tile(p[0], p[1], p[2]);
                    if id > 0
                        && let Some(block) = blocks().get(id)
                    {
                        block.tick(l, p[0], p[1], p[2]);
                    }
                }
                describe_short(l, p[0], p[1], p[2])
            })?;
            h.exchange();
            out!(out, "{} {} {} is now {text}", p[0], p[1], p[2]);
            done()
        },
    );
    r.add(
        "update",
        "<x> <y> <z>",
        "Tell a block one of its neighbours changed, so it re-checks itself (support, redstone power...).",
        |h, a, out| {
            let p = a.next_block_pos()?;
            a.end()?;
            let text = h.with_server_level(|l| {
                let id = l.get_tile(p[0], p[1], p[2]);
                if id > 0
                    && let Some(block) = blocks().get(id)
                {
                    block.neighbor_changed(l, p[0], p[1], p[2], 0);
                }
                describe_short(l, p[0], p[1], p[2])
            })?;
            h.exchange();
            out!(out, "{} {} {} is now {text}", p[0], p[1], p[2]);
            done()
        },
    );
    r.add(
        "tileentity",
        "<x> <y> <z> [{nbt}]",
        "Show a block entity's NBT (chest items, sign text, spawner mob, furnace...), or merge NBT into it.",
        |h, a, out| {
            let p = a.next_block_pos()?;
            let patch = if a.has_next() { Some(a.next("nbt")?) } else { None };
            a.end()?;
            let patch = patch.map(|s| snbt::parse_compound(&s)).transpose().map_err(snbt_error)?;
            let text = h.with_server_level(|l| -> HResult<String> {
                let Some(te) = l.get_tile_entity_mut(p[0], p[1], p[2]) else {
                    return Err(HarnessException(format!("No tile entity at {} {} {}", p[0], p[1], p[2])));
                };
                if let Some(patch) = &patch {
                    let mut tag = CompoundTag::new();
                    te.save(&mut tag);
                    snbt::merge(&mut tag, patch);
                    te.load(&tag);
                    l.tile_entity_changed_at(p[0], p[1], p[2]);
                    l.send_tile_updated(p[0], p[1], p[2]);
                }
                let te = l.get_tile_entity_mut(p[0], p[1], p[2]).expect("there a moment ago");
                let mut tag = CompoundTag::new();
                te.save(&mut tag);
                Ok(snbt::write(&tag))
            })??;
            h.exchange();
            out.line(text);
            done()
        },
    );
    r.add("explode", "<x> <y> <z> [power] [fire]", "Set off an explosion (TNT is power 4).", |h, a, out| {
        let fire = a.flag("fire");
        let p = a.next_pos()?;
        let power = if a.has_next() { a.next_float("power")? } else { 4.0 };
        a.end()?;
        h.with_server_level(|l| {
            l.explode(None, p[0], p[1], p[2], power, fire);
        })?;
        h.exchange();
        out!(
            out,
            "explosion of power {} at {} {} {}",
            fmt_fixed(power as f64, 1),
            fmt_fixed(p[0], 2),
            fmt_fixed(p[1], 2),
            fmt_fixed(p[2], 2)
        );
        done()
    });
}

/// What SNBT's parser threw, as the harness's error.
pub fn snbt_error(e: snbt::SnbtError) -> HarnessException {
    HarnessException(e.to_string())
}

fn fill(h: &mut TestHarness, a: &mut Args, out: &mut Reply) -> CommandResult {
    let raw = a.flag("raw");
    let hollow = a.flag("hollow");
    let p1 = a.next_block_pos()?;
    let p2 = a.next_block_pos()?;
    let (id, data) = registries::parse_block(&a.next("block")?)?;
    a.end()?;
    let x0 = p1[0].min(p2[0]);
    let y0 = p1[1].min(p2[1]).max(0);
    let z0 = p1[2].min(p2[2]);
    let x1 = p1[0].max(p2[0]);
    let y1 = p1[1].max(p2[1]).min(127);
    let z1 = p1[2].max(p2[2]);
    let volume = (x1 - x0 + 1) as i64 * (y1 - y0 + 1) as i64 * (z1 - z0 + 1) as i64;
    if volume > MAX_FILL {
        return Err(HarnessException(format!("That box has {volume} blocks; the limit is {MAX_FILL}")));
    }
    let count = h.with_server_level(|l| {
        let mut count = 0;
        for x in x0..=x1 {
            for y in y0..=y1 {
                for z in z0..=z1 {
                    if hollow && x != x0 && x != x1 && y != y0 && y != y1 && z != z0 && z != z1 {
                        continue;
                    }
                    if raw {
                        l.set_tile_and_data_no_update(x, y, z, id, data);
                    } else {
                        l.set_tile_and_data(x, y, z, id, data);
                    }
                    count += 1;
                }
            }
        }
        if raw {
            l.set_tiles_dirty(x0, y0, z0, x1, y1, z1);
        }
        count
    })?;
    h.exchange();
    let name = registries::block_name(id) + &if data != 0 { format!(":{data}") } else { String::new() };
    out!(out, "filled {count} blocks with {name}");
    done()
}

fn structure(h: &mut TestHarness, a: &mut Args, out: &mut Reply) -> CommandResult {
    use pc_worldgen::random_level_source::RandomLevelSource;
    use pc_worldgen::structure::konsent_building::KonsentBuilding;
    use pc_worldgen::structure::konsent_sites::KonsentSites;
    let what = a.next("konsent or find")?.to_lowercase();
    match what.as_str() {
        "konsent" => {
            let p = a.next_block_pos()?;
            let rot = a.option_int("rot", 0)?;
            let seed = a.option_int("seed", 0)? as i64;
            a.end()?;
            let (b, ms) = h.with_server_level(|l| {
                let building = KonsentBuilding::new(p[0], p[1], p[2], rot, seed);
                let b = building.bounds();
                let start = Instant::now();
                building.build(l, b[0], b[1], b[2], b[3]);
                l.set_tiles_dirty(b[0], 0, b[1], b[2], 127, b[3]);
                (b, start.elapsed().as_millis())
            })?;
            h.exchange();
            out!(
                out,
                "built at {} {} {} rot {} in {ms} ms; site {} {} .. {} {}",
                p[0],
                p[1],
                p[2],
                rot & 3,
                b[0],
                b[1],
                b[2],
                b[3]
            );
        }
        "find" => {
            let (px, pz) = h
                .client
                .play
                .player_ref()
                .map(|p| (p.x, p.z))
                .ok_or_else(|| HarnessException::new("There is no player"))?;
            let bare = |a: &Args| a.peek().is_some_and(|t| !t.contains('='));
            let x = if bare(a) { a.next_block_coord(0)? } else { px.floor() as i32 };
            let z = if bare(a) { a.next_block_coord(2)? } else { pz.floor() as i32 };
            let regions = a.option_int("regions", 4)?;
            a.end()?;
            let site = h.with_server_level(|l| {
                let seed = l.get_seed();
                let terrain = RandomLevelSource::new(seed, l.get_biome_source().clone());
                KonsentSites::new(seed).nearest(&terrain, x, z, regions)
            })?;
            match site {
                None => out!(out, "none within {regions} regions"),
                Some(site) => out!(
                    out,
                    "konsent at {} {} {} rot {} (centre {} {})",
                    site.world_x(0, 0),
                    site.base_y(),
                    site.world_z(0, 0),
                    site.rotation(),
                    site.world_x(28, 11),
                    site.world_z(28, 11)
                ),
            }
        }
        _ => return Err(a.bad("konsent or find", &what)),
    }
    done()
}

fn mine(h: &mut TestHarness, a: &mut Args, _: &mut Reply) -> CommandResult {
    if a.accept("stop") {
        a.end()?;
        h.stop_mining();
        return done();
    }
    let for_ticks = a.option_int("ticks", -1)?;
    let max_ticks = a.option_int("max", 1200)? as u64;
    let p = a.next_block_pos()?;
    let face = if a.has_next() { next_face(a)? } else { 1 };
    a.end()?;
    h.player_id()?;
    if h.with_server_level(|l| l.get_tile(p[0], p[1], p[2]))? == 0 {
        return Err(HarnessException(format!("There is no block at {} {} {}", p[0], p[1], p[2])));
    }
    let before = h.with_server_level(|l| describe_short(l, p[0], p[1], p[2]))?;
    let started = h.ticks;
    h.start_mining(p[0], p[1], p[2], face, for_ticks);
    pending(move |hh: &mut TestHarness, o: &mut Reply| {
        if !hh.is_mining() {
            out!(o, "{before} broken after {} ticks", hh.ticks - started);
            return Ok(true);
        }
        if hh.is_mining_held() {
            let progress = hh.client.play.game_mode.as_ref().map_or(0.0, |g| g.destroy_progress(1.0));
            out!(
                o,
                "dug {before} for {} ticks: {}% done; holding ('mine stop' lets go)",
                hh.ticks - started,
                fmt_fixed((progress * 100.0) as f64, 0)
            );
            return Ok(true);
        }
        if hh.ticks - started > max_ticks {
            hh.stop_mining();
            o.fail(format!("{before} was not broken within {max_ticks} ticks"));
            return Ok(true);
        }
        Ok(false)
    })
}

fn use_(h: &mut TestHarness, a: &mut Args, out: &mut Reply) -> CommandResult {
    let p = a.next_block_pos()?;
    let face = if a.has_next() { next_face(a)? } else { 1 };
    a.end()?;
    h.player_id()?;
    let before = h.with_server_level(|l| describe_short(l, p[0], p[1], p[2]))?;
    let (item, used, emptied, changed) = h.with_server_player(|sp, level| {
        let slot = sp.player.inventory.selected as usize;
        let item = sp.player.inventory.get_selected().cloned();
        let old_count = item.as_ref().map_or(0, |i| i.count);
        let mut gm = std::mem::take(&mut sp.game_mode);
        let used = gm.use_item_on(sp, level, p[0], p[1], p[2], face);
        sp.game_mode = gm;
        let now = sp.player.inventory.items.get(slot).cloned().flatten();
        let emptied = item.is_some() && now.as_ref().is_some_and(|i| i.count == 0);
        if emptied {
            sp.player.inventory.items[slot] = None;
        }
        let changed = item.is_some() && !emptied && now.as_ref().map_or(0, |i| i.count) != old_count;
        (item, used, emptied, changed)
    })?;
    if used {
        h.swing_player()?;
    }
    h.sync_player_inventory()?;
    if changed && !emptied {
        if let Some(hand) = &mut h.client.drawing_mut().game_renderer.item_in_hand {
            hand.item_placed();
        }
    }
    h.exchange();
    out!(
        out,
        "used {} on {before} face {}: {}",
        registries::item_name(item.as_ref()),
        FACES[face as usize],
        if used { "something happened" } else { "nothing happened" }
    );
    if let Some(screen) = h.client.play.screen.as_deref() {
        out!(out, "screen opened: {}", crate::gui_commands::screen_class(screen));
    }
    done()
}

/// Sets a block: as the game does, or raw (no reaction), with the change sent either way.
pub fn set(level: &mut Level, x: i32, y: i32, z: i32, id: i32, data: i32, raw: bool) {
    if raw {
        level.set_tile_and_data_raw(x, y, z, id, data);
        level.send_tile_updated(x, y, z);
    } else {
        level.set_tile_and_data(x, y, z, id, data);
    }
}

pub fn describe_short(level: &Level, x: i32, y: i32, z: i32) -> String {
    let id = level.get_tile(x, y, z);
    let data = level.get_data(x, y, z);
    let data_text = if data != 0 { format!(", data {data}") } else { String::new() };
    format!("{} (id {id}{data_text})", registries::block_name(id))
}

/// `block`'s lines.
pub fn describe(level: &mut Level, x: i32, y: i32, z: i32) -> Vec<String> {
    let mut out = Vec::new();
    let id = level.get_tile(x, y, z);
    out.push(format!("block {x} {y} {z}: {}", describe_short(level, x, y, z)));
    let reg = blocks();
    if let Some(tile) = (id > 0).then(|| reg.get(id)).flatten() {
        out.push(format!(
            "  name \"{}\", key {}, texture {}, class {}",
            registries::english_name(tile.get_description_id()).unwrap_or_else(|| "null".into()),
            tile.get_description_id().unwrap_or("null"),
            tile.get_texture_name().unwrap_or("null"),
            registries::block_class(id)
        ));
        let m = tile.material();
        out.push(format!(
            "  material: solid {}, liquid {}, blocks motion {}, flammable {}, replaceable {}",
            m.is_solid(),
            m.is_liquid(),
            m.blocks_motion(),
            m.is_flammable(),
            m.is_replaceable()
        ));
        out.push(format!(
            "  render shape {}, layer {}, full cube {}, solid render {}, hardness {}",
            tile.get_render_shape(),
            tile.get_render_layer(),
            tile.is_cube_shaped(),
            tile.is_solid_render(),
            fmt_fixed(tile.get_destroy_speed() as f64, 2)
        ));
        match tile.get_aabb(level, x, y, z) {
            Some(b) => out.push(format!(
                "  collision box {} {} {} .. {} {} {}",
                fmt_fixed(b.x0, 3),
                fmt_fixed(b.y0, 3),
                fmt_fixed(b.z0, 3),
                fmt_fixed(b.x1, 3),
                fmt_fixed(b.y1, 3),
                fmt_fixed(b.z1, 3)
            )),
            None => out.push("  no collision box".into()),
        }
        let i = id as usize;
        out.push(format!(
            "  emits light {}, absorbs light {}, random ticks {}",
            reg.light_emission[i], reg.light_block[i], reg.should_tick[i]
        ));
    }
    let raw = level.get_raw_brightness(x, y, z);
    let brightness = level.dimension.brightness_ramp[raw.clamp(0, 15) as usize];
    out.push(format!(
        "  light: block {}, sky {}, combined {raw}, brightness {}; sky visible {}",
        level.get_brightness_layer(LightLayer::Block, x, y, z),
        level.get_brightness_layer(LightLayer::Sky, x, y, z),
        fmt_fixed(brightness as f64, 3),
        level.can_see_sky(x, y, z)
    ));
    out.push(format!(
        "  biome {}, redstone power: direct {}, indirect {}",
        level.get_biome_source().get_biome(x, z).name,
        level.has_direct_signal(x, y, z),
        level.has_neighbor_signal(x, y, z)
    ));
    if let Some(te) = LevelSource::get_tile_entity(level, x, y, z) {
        let mut tag = CompoundTag::new();
        te.save(&mut tag);
        out.push(format!("  tile entity {}", snbt::write(&tag)));
    }
    out
}
