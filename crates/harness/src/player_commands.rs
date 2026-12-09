//! The local player: position, facing, inventory, movement keys and mouse buttons (Java: `PlayerCommands`).
//!
//! The player's place, facing and keys are its client's, as in b1.7.3's multiplayer; its inventory and health are
//! the server's, copied to the client at once so the next picture shows them.

use crate::command_registry::CommandRegistry;
use crate::entity_commands::{ARMOR_SLOTS, look_angles, rotate};
use crate::harness_command::{done, pending};
use crate::harness_exception::{HResult, HarnessException};
use crate::reply::Reply;
use crate::test_harness::TestHarness;
use crate::{block_commands, fmt_fixed, out, registries};
use pc_client::options::Options;
use pc_core::phys::HitResult;
use pc_platform::keys;
use pc_world::entity::player::Player;

/// A key code from a key name (W, SPACE, LSHIFT, ESCAPE, RETURN...), a number, or a control name (forward, jump...).
pub fn key_code(h: &TestHarness, name: &str) -> HResult<i32> {
    let options = &h.client.play.options;
    for mapping in &options.key_mappings {
        let control = &mapping.name[mapping.name.find('.').map_or(0, |i| i + 1)..];
        if control.eq_ignore_ascii_case(name) {
            return Ok(mapping.key);
        }
    }
    match name.to_lowercase().as_str() {
        "back" | "backward" => return Ok(options.key(Options::KEY_DOWN)),
        "enter" => return Ok(keys::KEY_ENTER),
        "esc" => return Ok(keys::KEY_ESCAPE),
        "backspace" => return Ok(keys::KEY_BACKSPACE),
        "shift" => return Ok(keys::KEY_LEFT_SHIFT),
        _ => {}
    }
    let code = keys::key_index(name);
    if code != keys::KEY_NONE {
        return Ok(code);
    }
    crate::args::parse_java_int(name).ok_or_else(|| {
        HarnessException(format!(
            "Unknown key '{name}'; use a key name such as W, SPACE, LSHIFT or ESCAPE, or forward/back/left/right/jump/sneak"
        ))
    })
}

/// What the crosshair is on, as `click` and `target` print it.
pub fn describe_target(h: &mut TestHarness, prefix: &str) -> HResult<String> {
    Ok(match h.client.play.hit_result {
        None => format!("{prefix}target: nothing"),
        Some(HitResult::Entity { entity, .. }) => format!("{prefix}target: entity {}", h.describe_entity(entity)?),
        Some(HitResult::Tile { x, y, z, face, pos }) => {
            let block = h.with_server_level(|l| block_commands::describe_short(l, x, y, z))?;
            format!(
                "{prefix}target: block {x} {y} {z} ({block}), face {}, hit at {} {} {}",
                block_commands::face_name(face),
                fmt_fixed(pos.x, 3),
                fmt_fixed(pos.y, 3),
                fmt_fixed(pos.z, 3)
            )
        }
    })
}

/// The server's player's inventory slots, changed, then copied to the client.
fn with_inventory<R>(h: &mut TestHarness, f: impl FnOnce(&mut pc_world::entity::player::Inventory) -> R) -> HResult<R> {
    let r = h.with_server_player(|sp, _| f(&mut sp.player.inventory))?;
    h.sync_player_inventory()?;
    Ok(r)
}

fn armor_slot(a: &crate::args::Args, name: &str, what: &str) -> HResult<usize> {
    ARMOR_SLOTS.iter().rposition(|s| s.eq_ignore_ascii_case(name)).ok_or_else(|| a.bad(what, name))
}

pub fn register(r: &mut CommandRegistry) {
    r.group("player");
    r.add("player", "", "The player's position, facing, health, held item, armour and state.", |h, a, out| {
        a.end()?;
        let id = h.player_id()?;
        for line in crate::entity_commands::info(h, id)? {
            out.line(line);
        }
        let creative = h.client.play.game_mode.as_ref().is_some_and(|g| g.creative);
        let line = h.client.play.with_player(|p, cl| {
            format!(
                "  dimension {}, selected slot {}, game mode {}, in wall {}, in water {}",
                p.player().dimension,
                p.player().inventory.selected,
                if creative { "CreativeMode" } else { "SurvivalMode" },
                pc_world::entity::Entity::is_in_wall(p, &cl.level),
                p.was_in_water
            )
        });
        if let Some(line) = line {
            out.line(line);
        }
        let armor = h.with_server_player(|sp, _| sp.player.inventory.armor.clone())?;
        for i in (0..4).rev() {
            if armor[i].is_some() {
                out!(out, "  {}: {}", ARMOR_SLOTS[i], registries::item_name(armor[i].as_ref()));
            }
        }
        done()
    });
    r.add(
        "tp",
        "<x> <y>|ground <z> [yaw] [pitch]",
        "Move the player so its feet are at x y z, optionally facing yaw/pitch (degrees; yaw 0 is south, pitch 90 \
         straight down). 'ground' for y stands it on the top solid block there (a fixed place to start from in a \
         world whose spawn the game picks at random).",
        |h, a, out| {
            let x = a.next_coord(0)?;
            let ground = a.accept("ground");
            let mut y = if ground { 0.0 } else { a.next_coord(1)? };
            let z = a.next_coord(2)?;
            if ground {
                y = h.with_server_level(|l| l.get_top_solid_block(x.floor() as i32, z.floor() as i32))? as f64;
            }
            let id = h.player_id()?;
            let (yaw0, pitch0) = h.read_entity(id, |e| (e.base().y_rot, e.base().x_rot))?;
            let yaw = if a.has_next() { a.next_float("yaw")? } else { yaw0 };
            let pitch = if a.has_next() { a.next_float("pitch")? } else { pitch0 };
            a.end()?;
            h.teleport_player(x, y, z, yaw, pitch)?;
            h.repin_entity(id);
            out.line(h.describe_entity(id)?);
            done()
        },
    );
    r.add("look", "<yaw> <pitch>", "Turn the player.", |h, a, out| {
        let yaw = a.next_float("yaw")?;
        let pitch = a.next_float("pitch")?;
        a.end()?;
        let id = h.player_id()?;
        h.with_both(id, |e| rotate(e, yaw, pitch))?;
        h.repin_entity(id);
        h.exchange();
        out.line(h.describe_entity(id)?);
        done()
    });
    r.add("lookat", "<x> <y> <z>", "Turn the player's eyes towards a point (block centres are .5).", |h, a, out| {
        let t = a.next_pos()?;
        a.end()?;
        let id = h.player_id()?;
        let angles = h.read_entity(id, |e| {
            let b = e.base();
            look_angles(b.x, b.y, b.z, t[0], t[1], t[2])
        })?;
        h.with_both(id, |e| rotate(e, angles[0], angles[1]))?;
        h.repin_entity(id);
        h.exchange();
        out.line(h.describe_entity(id)?);
        done()
    });
    r.add("give", "<item>[:data] [count]", "Add items to the inventory the way picking them up does.", |h, a, out| {
        let spec = a.next("item")?;
        let count = if a.has_next() { a.next_int("count")? } else { 1 };
        a.end()?;
        let mut item = registries::parse_item(&spec, count)?;
        let name = registries::item_name(Some(&item));
        let all = with_inventory(h, |inv| inv.add(&mut item))?;
        out!(out, "{}{name}", if all { "gave " } else { "inventory full; gave part of " });
        done()
    });
    r.add(
        "hold",
        "<item>[:data] [count] | none",
        "Put an item stack in the selected hotbar slot, replacing what was there.",
        |h, a, out| {
            let spec = a.next("item")?;
            h.player_id()?;
            let item = if spec.eq_ignore_ascii_case("none") {
                None
            } else {
                let count = if a.has_next() { a.next_int("count")? } else { 1 };
                Some(registries::parse_item(&spec, count)?)
            };
            a.end()?;
            let name = registries::item_name(item.as_ref());
            let slot = with_inventory(h, |inv| {
                let slot = inv.selected;
                inv.items[slot as usize] = item;
                slot
            })?;
            out!(out, "slot {slot}: {name}");
            done()
        },
    );
    r.add("slot", "<0-8>", "Select a hotbar slot.", |h, a, out| {
        let slot = a.next_int("slot")?;
        a.end()?;
        if !(0..=8).contains(&slot) {
            return Err(a.bad("slot", &slot.to_string()));
        }
        let held = with_inventory(h, |inv| {
            inv.selected = slot;
            inv.get_selected().cloned()
        })?;
        out!(out, "slot {slot}: {}", registries::item_name(held.as_ref()));
        done()
    });
    r.add(
        "inventory|inv",
        "",
        "List the inventory: slots 0-8 are the hotbar, 9-35 the rest, then armour.",
        |h, a, out| {
            a.end()?;
            let inv = h.with_server_player(|sp, _| sp.player.inventory.clone())?;
            for (i, item) in inv.items.iter().enumerate() {
                if let Some(item) = item {
                    let mark = if i as i32 == inv.selected { "*" } else { " " };
                    out!(out, "{i:>2}{mark} {}", registries::item_name(Some(item)));
                }
            }
            for i in (0..4).rev() {
                if let Some(item) = &inv.armor[i] {
                    out!(out, "{}: {}", ARMOR_SLOTS[i], registries::item_name(Some(item)));
                }
            }
            if let Some(carried) = &inv.carried {
                out!(out, "on the cursor: {}", registries::item_name(Some(carried)));
            }
            done()
        },
    );
    r.add("clearinv", "", "Empty the inventory, armour and cursor.", |h, a, _| {
        a.end()?;
        with_inventory(h, |inv| {
            inv.items.iter_mut().for_each(|s| *s = None);
            inv.armor.iter_mut().for_each(|s| *s = None);
            inv.carried = None;
        })?;
        h.client.play.with_player(|p, _| p.player_mut().inventory.carried = None);
        done()
    });
    r.add("armor", "<head|chest|legs|feet> <item>|none", "Put on (or take off) a piece of armour.", |h, a, out| {
        let slot_name = a.next("slot")?;
        let spec = a.next("item")?;
        a.end()?;
        let slot = armor_slot(a, &slot_name, "armour slot")?;
        h.player_id()?;
        let item = if spec.eq_ignore_ascii_case("none") { None } else { Some(registries::parse_item(&spec, 1)?) };
        let name = registries::item_name(item.as_ref());
        with_inventory(h, |inv| inv.armor[slot] = item)?;
        out!(out, "{}: {name}", ARMOR_SLOTS[slot]);
        done()
    });
    r.add("health", "<n>", "Set the player's health (20 is full; 0 kills).", |h, a, out| {
        let health = a.next_int("health")?;
        a.end()?;
        let id = h.player_id()?;
        if health <= 0 {
            h.with_server_entity(id, crate::entity_commands::kill)?;
            h.client.play.with_player(|p, cl| crate::entity_commands::kill(p, &mut cl.level));
        } else {
            h.with_both(id, |e| {
                if let Some(m) = e.as_mob_mut() {
                    m.mob_mut().health = health;
                }
            })?;
        }
        h.exchange();
        let now = h.read_entity(id, |e| e.as_mob().map_or(0, |m| m.mob().health))?;
        out!(out, "health {now}");
        done()
    });
    r.add(
        "gamemode",
        "<survival|creative>",
        "Switch game mode (creative builds instantly and fills the hotbar with blocks).",
        |h, a, out| {
            let mode = a.next("mode")?.to_lowercase();
            a.end()?;
            h.player_id()?;
            let creative = match mode.as_str() {
                "survival" => false,
                "creative" => true,
                _ => return Err(a.bad("game mode", &mode)),
            };
            let gm = pc_client::gamemode::MultiPlayerGameMode::new(creative);
            h.client.play.with_player(|p, _| {
                gm.init_player(p);
                gm.adjust_player(p);
            });
            h.client.play.creative = creative;
            h.client.play.game_mode = Some(gm);
            out!(out, "game mode {}", if creative { "CreativeMode" } else { "SurvivalMode" });
            done()
        },
    );
    r.add(
        "key",
        "<key> [down|up|tap <ticks>]",
        "Hold or release a movement key for the player (forward, back, left, right, jump, sneak, or a key name such as \
         W). 'tap' holds it for a number of ticks.",
        |h, a, _| {
            let code = key_code(h, &a.next("key")?)?;
            let action = a.next_or("tap").to_lowercase();
            h.player_id()?;
            match action.as_str() {
                "down" | "up" => {
                    a.end()?;
                    h.client.play.with_player(|p, _| p.set_key(code, action == "down"));
                    done()
                }
                "tap" => {
                    let ticks = if a.has_next() { a.next_int("ticks")? } else { 1 };
                    a.end()?;
                    h.client.play.with_player(|p, _| p.set_key(code, true));
                    let until = h.ticks as i64 + ticks as i64;
                    pending(move |hh: &mut TestHarness, o: &mut Reply| {
                        if (hh.ticks as i64) < until {
                            return Ok(false);
                        }
                        hh.client.play.with_player(|p, _| p.set_key(code, false));
                        let id = hh.player_id()?;
                        o.line(hh.describe_entity(id)?);
                        Ok(true)
                    })
                }
                _ => Err(a.bad("key action", &action)),
            }
        },
    );
    r.add("releasekeys", "", "Release every movement key.", |h, a, _| {
        a.end()?;
        h.player_id()?;
        h.client.play.with_player(|p, _| p.release_all_keys());
        done()
    });
    r.add(
        "click",
        "<left|right>",
        "Click a mouse button at whatever the crosshair is on, exactly as the game handles it (attack/dig or \
         use/place). See 'target'.",
        |h, a, out| {
            let button = a.next("button")?.to_lowercase();
            a.end()?;
            h.player_id()?;
            if h.client.play.screen.is_some() {
                return Err(HarnessException::new("A screen is open; use 'gui click' for screens"));
            }
            h.client.play.pick(1.0);
            out.line(describe_target(h, "before: ")?);
            match button.as_str() {
                "left" => h.client.click(0),
                "right" => h.client.click(1),
                _ => return Err(a.bad("button", &button)),
            }
            h.exchange();
            h.sync_player_inventory()?;
            done()
        },
    );
    r.add(
        "useitem",
        "",
        "Use the held item in the air (eat, throw a snowball or egg, fill a bucket, fire a bow with arrows...).",
        |h, a, out| {
            a.end()?;
            h.player_id()?;
            let held = h.with_server_player(|sp, _| sp.player.inventory.get_selected().cloned())?;
            if held.is_none() {
                return Err(HarnessException::new("The player holds nothing"));
            }
            let used = h.with_server_player(|sp, level| {
                let mut gm = std::mem::take(&mut sp.game_mode);
                let used = gm.use_item(sp, level);
                sp.game_mode = gm;
                used
            })?;
            h.sync_player_inventory()?;
            if used && let Some(hand) = &mut h.client.drawing_mut().game_renderer.item_in_hand {
                hand.item_used();
            }
            h.exchange();
            let now = h.with_server_player(|sp, _| sp.player.inventory.get_selected().cloned())?;
            out!(
                out,
                "{}{}",
                if used { "used; now holding " } else { "nothing happened; holding " },
                registries::item_name(now.as_ref())
            );
            done()
        },
    );
    r.add("drop", "", "Drop one of the held item.", |h, a, _| {
        a.end()?;
        h.player_id()?;
        h.client.play.with_player(|p, _| p.drop_item());
        h.exchange();
        h.sync_player_inventory()?;
        done()
    });
    r.add("swing", "", "Swing the player's arm.", |h, a, _| {
        a.end()?;
        h.swing_player()?;
        h.exchange();
        done()
    });
    r.add("respawn", "", "Respawn the player (after death).", |h, a, out| {
        a.end()?;
        h.player_id()?;
        h.respawn_player()?;
        h.client.play.open_screen(None);
        let id = h.player_id()?;
        out.line(h.describe_entity(id)?);
        done()
    });
}
