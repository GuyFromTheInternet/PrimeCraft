//! Spawning, inspecting and changing entities: mobs, players, items, vehicles, projectiles, paintings (Java:
//! `EntityCommands`).
//!
//! Entities live on the server's level, the truth; the client shows copies the server sends. A change of place or
//! look is made on both, so the next picture shows it at once; the rest reaches the client as the server sends it.
//! The player the harness drives is the client's: its own place is the client's to say, as in b1.7.3's multiplayer.

use crate::args::{Args, NoContext, parse_java_double};
use crate::command_registry::CommandRegistry;
use crate::harness_command::{CommandResult, done};
use crate::harness_exception::{HResult, HarnessException};
use crate::reply::Reply;
use crate::test_harness::{TestHarness, feet_block, teleport};
use crate::{fmt_fixed, out, registries};
use pc_core::EntityId;
use pc_nbt::{CompoundTag, snbt};
use pc_world::block::blocks;
use pc_world::entity::entity::Source;
use pc_world::entity::item::{FallingBlock, ItemEntity, Minecart};
use pc_world::entity::painting::{MOTIVES, Painting};
use pc_world::entity::projectile::{Fireball, FishingHook, ThrownEgg};
use pc_world::entity::{Entity, EntityKind, entity_io};
use pc_world::item::items;
use pc_world::level::Level;

pub const ARMOR_SLOTS: [&str; 4] = ["feet", "legs", "chest", "head"];

/// A new entity, before it is added: to the level's arena, or (lightning) to its level entities.
pub enum Created {
    Entity(Box<dyn Entity>),
    LevelEntity(Box<dyn Entity>),
}

/// Creates an entity of a type, with its feet at (x, y, z), but does not add it to the level. The type's options
/// (`name=` for Player, `motive=` and `dir=` for Painting, `block=` for FallingSand, `item=` and `count=` for Item,
/// `type=` for Minecart) are taken from `args`.
pub fn create(
    type_name: &str,
    level: &mut Level,
    pos: [f64; 3],
    yaw: f32,
    pitch: f32,
    args: &mut Args,
) -> HResult<Created> {
    let [x, y, z] = pos;
    let kind = registries::resolve_entity_type(type_name)?;
    let mut entity: Box<dyn Entity> = match kind {
        "Player" => {
            let name = args.option("name");
            // The Java harness's non-player characters were the client's `RemotePlayer`, in its one level; here the
            // same class stands in the server's, which shows it to the client as a player.
            Box::new(pc_client::player::RemotePlayer::new(level, name.as_deref().unwrap_or("Steve")))
        }
        "Painting" => {
            let motive = args.option("motive");
            let dir = args.option_int("dir", 0)?;
            let (bx, by, bz) = (x.floor() as i32, y.floor() as i32, z.floor() as i32);
            let painting = match motive {
                None => Painting::new(level, bx, by, bz, dir),
                Some(motive) => {
                    let found = MOTIVES.iter().rfind(|m| m.name.eq_ignore_ascii_case(&motive));
                    let Some(found) = found else {
                        return Err(HarnessException(format!("Unknown painting motive '{motive}'")));
                    };
                    Painting::new_named(level, bx, by, bz, dir, found.name)
                }
            };
            // A painting places itself from its tile position and direction.
            return Ok(Created::Entity(Box::new(painting)));
        }
        "Lightning" => {
            let mut bolt: Box<dyn Entity> = Box::new(pc_world::entity::lightning::Lightning::new(level, x, y, z));
            place(&mut *bolt, pos, yaw, pitch);
            return Ok(Created::LevelEntity(bolt));
        }
        "Fireball" => Box::new(Fireball::empty(level)),
        "Egg" => Box::new(ThrownEgg::new(level)),
        "FishingHook" => Box::new(FishingHook::new(level)),
        "FallingSand" => {
            let block = args.option("block");
            let tile = match block {
                None => pc_world::ids::block::SAND,
                Some(b) => registries::parse_block(&b)?.0,
            };
            Box::new(FallingBlock::new(level, x, y, z, tile))
        }
        "Item" => {
            let item = args.option("item");
            let count = args.option_int("count", 1)?;
            let stack = registries::parse_item(item.as_deref().unwrap_or("stone"), count)?;
            let mut e = ItemEntity::new(level, x, y, z, stack);
            e.xd = 0.0;
            e.yd = 0.0;
            e.zd = 0.0;
            Box::new(e)
        }
        "Minecart" => {
            let type_ = args.option_int("type", 0)?;
            Box::new(Minecart::new(level, x, y, z, type_))
        }
        other => entity_io::new_entity(other, level)
            .ok_or_else(|| HarnessException(format!("Could not create a {other}")))?,
    };
    place(&mut *entity, pos, yaw, pitch);
    Ok(Created::Entity(entity))
}

/// `moveTo` and no turn from where it was facing.
fn place(e: &mut dyn Entity, pos: [f64; 3], yaw: f32, pitch: f32) {
    let b = e.base_mut();
    b.move_to(pos[0], pos[1], pos[2], yaw, pitch);
    b.y_rot_o = yaw;
    b.x_rot_o = pitch;
    if let Some(m) = e.as_mob_mut() {
        let m = m.mob_mut();
        m.y_body_rot = yaw;
        m.y_body_rot_o = yaw;
    }
}

/// `describe(e)`: id, type, place, block, facing, health, and whether it is gone.
pub fn describe(e: &dyn Entity, local: bool) -> String {
    let b = e.base();
    let feet = feet_block(e);
    let mut s = format!(
        "#{} {} at {} {} {} (block {} {} {}) yaw {} pitch {}",
        b.id.0,
        registries::type_name(e.kind(), local),
        fmt_fixed(b.x, 2),
        fmt_fixed(b.bb.y0, 2),
        fmt_fixed(b.z, 2),
        feet[0],
        feet[1],
        feet[2],
        fmt_fixed(b.y_rot as f64, 1),
        fmt_fixed(b.x_rot as f64, 1)
    );
    if let Some(m) = e.as_mob() {
        s.push_str(&format!(" health {}", m.mob().health));
    }
    if b.removed {
        s.push_str(" REMOVED");
    }
    s
}

fn is_number(s: &str) -> bool {
    parse_java_double(s).is_some()
}

pub fn register(r: &mut CommandRegistry) {
    r.group("entities");
    r.add(
        "spawn",
        "<type> <x> <y> <z> [yaw] [pitch] [{nbt}] [as=<var>] [frozen] [despawn] [name=..|motive=.. dir=..|block=..|item=.. \
         count=..|type=..]",
        "Spawn any entity with its feet at x y z (yaw 0 faces south, +z). The id goes into $last (and $<var>). \
         'frozen' pins it in place; spawned mobs never despawn unless 'despawn' is given. name= names a Player NPC; \
         Painting takes motive= and dir= (0-3) at a wall block; FallingSand takes block=; Item takes item= and count=; \
         Minecart takes type= (0 cart, 1 chest, 2 furnace). 'list entities' shows the types.",
        spawn,
    );
    r.add(
        "entity",
        "<ref> [info | tp <x> <y> <z> [yaw pitch] | rotate <yaw> [pitch] | lookat <x> <y> <z> | motion <dx> <dy> <dz> | \
         nbt <{nbt}> | health <n> | hurt <n> | kill | remove | fire <ticks> | ride <ref> | dismount | freeze | unfreeze | \
         hold <item>|none | armor <head|chest|legs|feet> <item>|none | swing | sneak <on|off>]",
        "Inspect or change one entity. <ref> is an id, $var, @player, @camera or @target. 'info' (the default) prints \
         its state and NBT; 'nbt' merges NBT ({Color:4b}, {Saddle:1b}, {Size:3}, {powered:1b}, {Angry:1b}...); \
         'freeze' pins it in place. hold, armor, swing and sneak dress and pose player NPCs (for the local player use \
         'hold', 'armor', 'swing' and 'key sneak').",
        entity,
    );
    r.add(
        "entities",
        "[type] [radius=<blocks>] [all]",
        "List entities near the origin (default radius 64; 'all' for the whole world), nearest first.",
        |h, a, out| {
            let all = a.flag("all");
            let radius = a.option_double("radius", 64.0)?;
            let type_ = if a.has_next() { Some(registries::resolve_entity_type(&a.next("type")?)?) } else { None };
            a.end()?;
            let found = find(h, type_, if all { -1.0 } else { radius })?;
            for id in &found {
                let frozen = if h.is_pinned(*id) { " (frozen)" } else { "" };
                out!(out, "{}{frozen}", h.describe_entity(*id)?);
            }
            out!(out, "{} entities", found.len());
            done()
        },
    );
    r.add(
        "killall",
        "[type] [radius=<blocks>]",
        "Remove every entity except the player (or only one type), at once and without drops.",
        |h, a, out| {
            let radius = a.option_double("radius", -1.0)?;
            let type_ = if a.has_next() { Some(registries::resolve_entity_type(&a.next("type")?)?) } else { None };
            a.end()?;
            let player = h.player_id()?;
            let mut n = 0;
            for id in find(h, type_, radius)? {
                if id != player {
                    h.remove_entity(id)?;
                    h.unpin(id);
                    n += 1;
                }
            }
            h.exchange();
            out!(out, "removed {n} entities");
            done()
        },
    );
    r.add(
        "interact",
        "<ref>",
        "The player right-clicks an entity with the held item (shear a sheep, saddle or ride a pig, tame a wolf, milk a \
         cow...).",
        |h, a, out| {
            let id = h.entity(&a.next("ref")?)?;
            a.end()?;
            h.with_server_player(|sp, level| {
                level.with_entity(id, |e, level| {
                    pc_world::entity::player::player::player_interact(sp, level, e);
                });
                let slot = sp.player.inventory.selected as usize;
                if sp.player.inventory.items.get(slot).cloned().flatten().is_some_and(|i| i.count <= 0) {
                    sp.player.inventory.items[slot] = None;
                }
                sp.sync_state(level);
            })?;
            h.sync_player_inventory()?;
            h.repin_entity(id);
            h.exchange();
            out!(out, "interacted with {}", h.describe_entity(id)?);
            done()
        },
    );
    r.add("attack", "<ref>", "The player hits an entity with the held item.", |h, a, out| {
        let id = h.entity(&a.next("ref")?)?;
        a.end()?;
        h.swing_player()?;
        h.with_server_player(|sp, level| {
            level.with_entity(id, |e, level| pc_world::entity::player::player::player_attack(sp, level, e));
        })?;
        h.sync_player_inventory()?;
        h.exchange();
        out!(out, "attacked {}", h.describe_entity(id)?);
        done()
    });
    r.add(
        "gallery",
        "<mobs|items|blocks|paintings> <x> <y> <z> [spacing=<n>] [columns=<n>] [frozen]",
        "Lay out one of everything in rows from x y z going east (+x) and south (+z): every mob type, every item as a \
         dropped item, every block (placed raw), or every painting on a wall. Prints what went where.",
        |h, a, out| {
            let frozen = a.flag("frozen");
            let kind = a.next("kind")?.to_lowercase();
            let default_spacing = match kind.as_str() {
                "mobs" => 4,
                "paintings" => 6,
                _ => 2,
            };
            let spacing = a.option_int("spacing", default_spacing)?;
            let default_columns = if kind == "items" || kind == "blocks" { 16 } else { 8 };
            let columns = a.option_int("columns", default_columns)?;
            let origin = a.next_block_pos()?;
            a.end()?;
            gallery(h, &kind, origin, spacing, columns.max(1), frozen, out)?;
            h.exchange();
            done()
        },
    );
}

fn spawn(h: &mut TestHarness, a: &mut Args, out: &mut Reply) -> CommandResult {
    let as_ = a.option("as");
    let frozen = a.flag("frozen");
    let despawn = a.flag("despawn");
    let type_ = a.next("type")?;
    let p = a.next_pos()?;
    let mut yaw = 0.0;
    let mut pitch = 0.0;
    if a.peek().is_some_and(is_number) {
        yaw = a.next_float("yaw")?;
    }
    if a.peek().is_some_and(is_number) {
        pitch = a.next_float("pitch")?;
    }
    h.require_level()?;
    let id = h.with_server_level_full(|sl| -> HResult<EntityId> {
        // Takes the type's own options (name=, motive=...) from wherever they are in the line.
        let created = create(&type_, &mut sl.level, p, yaw, pitch, a)?;
        let nbt = if a.peek().is_some_and(|t| t.starts_with('{')) { Some(a.next("nbt")?) } else { None };
        a.end()?;
        match created {
            Created::LevelEntity(e) => {
                let id = e.base().id;
                sl.add_level_entity(e);
                Ok(id)
            }
            Created::Entity(mut e) => {
                if let Some(nbt) = nbt {
                    apply_nbt(&mut *e, &nbt)?;
                }
                if let Some(m) = e.as_mob_mut() {
                    m.mob_mut().persistent = !despawn;
                }
                let id = e.base().id;
                if !sl.level.add_entity(e) {
                    return Err(HarnessException::new("The world refused the entity (is its chunk loaded?)"));
                }
                Ok(id)
            }
        }
    })??;
    if frozen {
        h.pin_entity(id);
    }
    h.set_variable("last", &id.0.to_string());
    if let Some(as_) = as_ {
        h.set_variable(&as_, &id.0.to_string());
    }
    h.exchange();
    out!(out, "spawned {}", h.describe_entity(id)?);
    done()
}

fn entity(h: &mut TestHarness, a: &mut Args, out: &mut Reply) -> CommandResult {
    let id = h.entity(&a.next("ref")?)?;
    let player = h.player_id()?;
    let local = id == player;
    let action = a.next_or("info").to_lowercase();
    let (yaw0, pitch0) = h.read_entity(id, |e| (e.base().y_rot, e.base().x_rot))?;
    match action.as_str() {
        "info" => {
            a.end()?;
            for line in info(h, id)? {
                out.line(line);
            }
            return done();
        }
        "tp" => {
            let p = a.next_pos()?;
            let yaw = if a.has_next() { a.next_float("yaw")? } else { yaw0 };
            let pitch = if a.has_next() { a.next_float("pitch")? } else { pitch0 };
            a.end()?;
            if local {
                h.teleport_player(p[0], p[1], p[2], yaw, pitch)?;
            } else {
                h.with_both(id, |e| teleport(e, p[0], p[1], p[2], yaw, pitch))?;
            }
        }
        "rotate" => {
            let yaw = a.next_float("yaw")?;
            let pitch = if a.has_next() { a.next_float("pitch")? } else { pitch0 };
            a.end()?;
            h.with_both(id, |e| rotate(e, yaw, pitch))?;
        }
        "lookat" => {
            let t = a.next_pos()?;
            a.end()?;
            let angles = h.read_entity(id, |e| {
                let b = e.base();
                let player_eye = if e.kind() == EntityKind::Player { 1.62 - 0.12 } else { 0.0 };
                let eye_y = b.bb.y0 + e.get_head_height() as f64 + player_eye;
                look_angles(b.x, eye_y, b.z, t[0], t[1], t[2])
            })?;
            h.with_both(id, |e| rotate(e, angles[0], angles[1]))?;
        }
        "motion" => {
            let (dx, dy, dz) = (a.next_double("dx")?, a.next_double("dy")?, a.next_double("dz")?);
            a.end()?;
            h.with_server_entity(id, |e, _| {
                let b = e.base_mut();
                (b.xd, b.yd, b.zd) = (dx, dy, dz);
            })?;
            if local {
                h.client.play.with_player(|p, _| (p.xd, p.yd, p.zd) = (dx, dy, dz));
            }
            if h.unpin(id) {
                out.line("(unfrozen so it can move)");
            }
        }
        "nbt" => {
            let nbt = a.next("nbt")?;
            a.end()?;
            let patch = snbt::parse_compound(&nbt).map_err(crate::block_commands::snbt_error)?;
            h.with_server_entity(id, |e, _| merge_nbt(e, &patch))?;
            h.client.play.with_entity(id, |e, _| merge_nbt(e, &patch));
        }
        "health" => {
            let health = a.next_int("health")?;
            a.end()?;
            h.read_entity(id, mob_check)??;
            h.with_both(id, |e| {
                if let Some(m) = e.as_mob_mut() {
                    m.mob_mut().health = health;
                }
            })?;
        }
        "hurt" => {
            let damage = a.next_int("damage")?;
            a.end()?;
            let hurt = h.with_server_entity(id, |e, level| e.hurt(level, Source::None, damage))?;
            out.line(if hurt { "hurt" } else { "not hurt (invulnerable right now?)" });
        }
        "kill" => {
            a.end()?;
            h.with_server_entity(id, kill)?;
            if local {
                h.client.play.with_player(|p, level| kill(p, &mut level.level));
            }
        }
        "remove" => {
            a.end()?;
            if local {
                return Err(HarnessException::new("The player cannot be removed"));
            }
            h.remove_entity(id)?;
            h.unpin(id);
        }
        "fire" => {
            let ticks = a.next_int("ticks")?;
            a.end()?;
            h.with_both(id, |e| e.base_mut().on_fire = ticks)?;
        }
        "ride" => {
            let mount = h.entity(&a.next("mount")?)?;
            a.end()?;
            h.with_server_entity(id, |e, level| {
                level.with_entity(mount, |m, level| pc_world::entity::entity::entity_ride(level, e, Some(m)));
            })?;
        }
        "dismount" => {
            a.end()?;
            h.with_server_entity(id, |e, level| {
                if e.base().riding.is_some() {
                    pc_world::entity::entity::entity_ride(level, e, None);
                }
            })?;
        }
        "freeze" => {
            a.end()?;
            h.pin_entity(id);
        }
        "unfreeze" => {
            a.end()?;
            h.unpin(id);
        }
        "hold" => {
            let spec = a.next("item")?;
            let count = if a.has_next() { a.next_int("count")? } else { 1 };
            a.end()?;
            h.read_entity(id, player_check)??;
            let stack =
                if spec.eq_ignore_ascii_case("none") { None } else { Some(registries::parse_item(&spec, count)?) };
            h.with_both(id, |e| {
                if let Some(p) = e.as_player_mut() {
                    let inv = &mut p.player_mut().inventory;
                    let slot = inv.selected as usize;
                    inv.items[slot] = stack.clone();
                }
            })?;
            let held =
                h.read_entity(id, |e| e.as_player().and_then(|p| p.player().inventory.get_selected().cloned()))?;
            out!(out, "holding {}", registries::item_name(held.as_ref()));
        }
        "armor" => {
            let slot_name = a.next("slot")?;
            let spec = a.next("item")?;
            a.end()?;
            let slot = ARMOR_SLOTS.iter().rposition(|s| s.eq_ignore_ascii_case(&slot_name));
            let Some(slot) = slot else { return Err(a.bad("armour slot (head, chest, legs or feet)", &slot_name)) };
            h.read_entity(id, player_check)??;
            let stack = if spec.eq_ignore_ascii_case("none") { None } else { Some(registries::parse_item(&spec, 1)?) };
            h.with_both(id, |e| {
                if let Some(p) = e.as_player_mut() {
                    p.player_mut().inventory.armor[slot] = stack.clone();
                }
            })?;
            out!(out, "{}: {}", ARMOR_SLOTS[slot], registries::item_name(stack.as_ref()));
        }
        "swing" => {
            a.end()?;
            h.read_entity(id, player_check)??;
            h.with_both(id, |e| {
                if let Some(p) = e.as_player_mut() {
                    p.player_mut().swing();
                }
            })?;
        }
        "sneak" => {
            let on = a.next_bool("on/off")?;
            a.end()?;
            if local {
                return Err(HarnessException::new(
                    "The local player crouches with its own controls: use 'key sneak down' or 'key sneak up'",
                ));
            }
            h.with_both(id, |e| e.base_mut().set_sneaking(on))?;
        }
        _ => return Err(a.bad("action", &action)),
    }
    h.repin_entity(id);
    h.exchange();
    out.line(h.describe_entity(id)?);
    done()
}

fn player_check(e: &dyn Entity) -> HResult<()> {
    if e.as_player().is_none() {
        return Err(HarnessException(format!(
            "{} is not a player; only players hold items, wear armour and swing",
            registries::type_name(e.kind(), false)
        )));
    }
    Ok(())
}

fn mob_check(e: &dyn Entity) -> HResult<()> {
    if e.as_mob().is_none() {
        return Err(HarnessException(format!("{} has no health", registries::type_name(e.kind(), false))));
    }
    Ok(())
}

/// Turns an entity, its body with its head.
pub fn rotate(e: &mut dyn Entity, yaw: f32, pitch: f32) {
    let b = e.base_mut();
    b.y_rot = yaw;
    b.y_rot_o = yaw;
    b.x_rot = pitch;
    b.x_rot_o = pitch;
    if let Some(m) = e.as_mob_mut() {
        let m = m.mob_mut();
        m.y_body_rot = yaw;
        m.y_body_rot_o = yaw;
    }
}

/// Yaw and pitch, in the game's convention, to look from one point at another.
pub fn look_angles(fx: f64, fy: f64, fz: f64, tx: f64, ty: f64, tz: f64) -> [f32; 2] {
    let (dx, dy, dz) = (tx - fx, ty - fy, tz - fz);
    let yaw = (-dx.atan2(dz).to_degrees()) as f32;
    let pitch = (-dy.atan2((dx * dx + dz * dz).sqrt()).to_degrees()) as f32;
    [yaw, pitch]
}

/// Kills an entity: a mob as a blow it cannot survive, anything else as one that removes it, or just removed.
pub fn kill(e: &mut dyn Entity, level: &mut Level) {
    if e.as_mob().is_some() {
        let health = e.as_mob().map_or(0, |m| m.mob().health);
        e.base_mut().invulnerable_time = 0;
        e.hurt(level, Source::None, 1000.max(health + 1));
        let still = e.as_mob().map_or(0, |m| m.mob().health);
        if still > 0 {
            if let Some(m) = e.as_mob_mut() {
                m.mob_mut().health = 0;
                m.die(level, Source::None);
            }
        }
    } else if !e.hurt(level, Source::None, 1000) || !e.base().removed {
        e.remove(level);
    }
}

/// Merges NBT into an entity's own.
pub fn merge_nbt(e: &mut dyn Entity, patch: &CompoundTag) {
    let mut tag = CompoundTag::new();
    e.save_without_id(&mut tag);
    snbt::merge(&mut tag, patch);
    e.load(&tag);
}

pub fn apply_nbt(e: &mut dyn Entity, text: &str) -> HResult<()> {
    let patch = snbt::parse_compound(text).map_err(crate::block_commands::snbt_error)?;
    merge_nbt(e, &patch);
    Ok(())
}

/// `entity <ref> info`'s lines.
pub fn info(h: &mut TestHarness, id: EntityId) -> HResult<Vec<String>> {
    let pinned = h.is_pinned(id);
    let local = h.player_id()? == id;
    let mut lines = vec![h.describe_entity(id)?];
    let more = h.read_entity(id, |e| {
        let mut lines = Vec::new();
        let b = e.base();
        lines.push(format!(
            "  motion {} {} {}, on ground {}, fire {}, air {}, fall distance {}",
            fmt_fixed(b.xd, 3),
            fmt_fixed(b.yd, 3),
            fmt_fixed(b.zd, 3),
            b.on_ground,
            b.on_fire,
            b.air_supply,
            fmt_fixed(b.get_fall_distance() as f64, 2)
        ));
        let bb = &b.bb;
        lines.push(format!(
            "  box {} {} {} .. {} {} {}, class {}",
            fmt_fixed(bb.x0, 2),
            fmt_fixed(bb.y0, 2),
            fmt_fixed(bb.z0, 2),
            fmt_fixed(bb.x1, 2),
            fmt_fixed(bb.y1, 2),
            fmt_fixed(bb.z1, 2),
            registries::entity_class(e.kind(), local)
        ));
        if let Some(m) = e.as_mob() {
            let mb = m.mob();
            lines.push(format!(
                "  body yaw {}, hurt time {}, death time {}, persistent {}, alive {}",
                fmt_fixed(mb.y_body_rot as f64, 1),
                mb.hurt_time,
                mb.death_time,
                mb.persistent,
                e.is_alive()
            ));
        }
        if let Some(p) = e.as_player() {
            let pb = p.player();
            lines.push(format!(
                "  name {}, holding {}, sleeping {}",
                pb.name,
                registries::item_name(pb.inventory.get_selected()),
                pb.player_is_sleeping
            ));
        }
        let mut tag = CompoundTag::new();
        e.save_without_id(&mut tag);
        (lines, b.riding, b.rider, snbt::write(&tag))
    })?;
    let (more, riding, rider, nbt) = more;
    lines.extend(more);
    if let Some(r) = riding {
        lines.push(format!("  riding {}", h.describe_entity(r)?));
    }
    if let Some(r) = rider {
        lines.push(format!("  ridden by {}", h.describe_entity(r)?));
    }
    if pinned {
        lines.push("  frozen in place by the harness".into());
    }
    lines.push(format!("  nbt {nbt}"));
    Ok(lines)
}

/// Entities of a type (`None`: any) within `radius` of the origin (negative: anywhere), nearest first.
pub fn find(h: &mut TestHarness, type_: Option<&str>, radius: f64) -> HResult<Vec<EntityId>> {
    let o = h.origin();
    let (ox, oy, oz) = (o[0] as f64 + 0.5, o[1] as f64, o[2] as f64 + 0.5);
    let player = h.player_id()?;
    let mut found = Vec::new();
    for (id, kind, pos) in h.all_entities()? {
        let local = id == player;
        if let Some(t) = type_ {
            let matches = registries::type_name(kind, local).eq_ignore_ascii_case(t)
                || (t == "Player" && kind == EntityKind::Player)
                || (t == "Lightning" && kind == EntityKind::Lightning);
            if !matches {
                continue;
            }
        }
        let d = (pos[0] - ox).powi(2) + (pos[1] - oy).powi(2) + (pos[2] - oz).powi(2);
        if radius >= 0.0 && d > radius * radius {
            continue;
        }
        found.push((d, id));
    }
    found.sort_by(|a, b| a.0.total_cmp(&b.0));
    Ok(found.into_iter().map(|(_, id)| id).collect())
}

fn gallery(
    h: &mut TestHarness,
    kind: &str,
    o: [i32; 3],
    spacing: i32,
    columns: i32,
    frozen: bool,
    out: &mut Reply,
) -> HResult<()> {
    let mut spawned = Vec::new();
    let mut lines = Vec::new();
    match kind {
        "mobs" => {
            h.with_server_level_full(|sl| -> HResult<()> {
                let mut i = 0;
                for type_ in registries::mob_types() {
                    let x = o[0] + i % columns * spacing;
                    let z = o[2] + i / columns * spacing;
                    let mut none = Args::parse("", &NoContext)?;
                    let pos = [x as f64 + 0.5, o[1] as f64, z as f64 + 0.5];
                    let Created::Entity(mut e) = create(type_, &mut sl.level, pos, 0.0, 0.0, &mut none)? else {
                        continue;
                    };
                    if let Some(m) = e.as_mob_mut() {
                        m.mob_mut().persistent = true;
                    }
                    let id = e.base().id;
                    if sl.level.add_entity(e) {
                        spawned.push(id);
                        lines.push(format!("{type_:<10} #{} at {x} {} {z}", id.0, o[1]));
                        i += 1;
                    }
                }
                Ok(())
            })??;
        }
        "items" => {
            h.with_server_level(|level| {
                let mut i = 0;
                for id in 1..pc_world::item::registry::ItemRegistry::SIZE as i32 {
                    if items().get(id).is_none() {
                        continue;
                    }
                    let x = o[0] + i % columns * spacing;
                    let z = o[2] + i / columns * spacing;
                    let stack = pc_world::item::ItemStack::new(id, 1, 0);
                    let mut e = ItemEntity::new(level, x as f64 + 0.5, o[1] as f64 + 0.25, z as f64 + 0.5, stack);
                    e.xd = 0.0;
                    e.yd = 0.0;
                    e.zd = 0.0;
                    // Long enough that nothing in the gallery despawns during a test.
                    e.age = -1_000_000;
                    e.throw_time = 1_000_000;
                    let name = registries::item_type_name(&e.item);
                    let eid = e.base().id;
                    if level.add_entity(Box::new(e)) {
                        spawned.push(eid);
                        lines.push(format!("{name:<24} id {id:<4} #{} at {x} {} {z}", eid.0, o[1]));
                        i += 1;
                    }
                }
            })?;
        }
        "blocks" => {
            h.with_server_level(|level| {
                let mut i = 0;
                for id in 1..256 {
                    if blocks().get(id).is_none() {
                        continue;
                    }
                    let x = o[0] + i % columns * spacing;
                    let z = o[2] + i / columns * spacing;
                    crate::block_commands::set(level, x, o[1], z, id, 0, true);
                    lines.push(format!("{:<22} id {id:<3} at {x} {} {z}", registries::block_name(id), o[1]));
                    i += 1;
                }
            })?;
            for line in lines {
                out.line(line);
            }
            return Ok(());
        }
        "paintings" => {
            h.with_server_level(|level| {
                for (i, motive) in MOTIVES.iter().enumerate() {
                    let x = o[0] + i as i32 * spacing;
                    let (y, z) = (o[1], o[2]);
                    // A wall of planks behind (north of) the painting, big enough for the largest (4x4) motive.
                    for wx in -2..=3 {
                        for wy in 0..=4 {
                            crate::block_commands::set(
                                level,
                                x + wx,
                                y + wy,
                                z - 1,
                                pc_world::ids::block::WOOD,
                                0,
                                true,
                            );
                        }
                    }
                    let p = Painting::new_named(level, x, y + 1, z - 1, 2, motive.name);
                    let id = p.base().id;
                    if level.add_entity(Box::new(p)) {
                        spawned.push(id);
                        lines.push(format!("{:<14} #{} at {x} {} {z}", motive.name, id.0, y + 1));
                    }
                }
            })?;
        }
        _ => return Err(HarnessException(format!("gallery kind is mobs, items, blocks or paintings, not {kind}"))),
    }
    for line in lines {
        out.line(line);
    }
    if frozen {
        for id in &spawned {
            h.pin_entity(*id);
        }
    }
    out!(out, "{} {kind}", spawned.len());
    Ok(())
}
