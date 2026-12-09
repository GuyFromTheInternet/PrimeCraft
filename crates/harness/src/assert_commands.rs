//! Checks that fail the command (and so the script) when the game is not in the expected state (Java:
//! `AssertCommands`). World checks read the server's level, the truth; what is drawn and shown (screens, the
//! crosshair, chips, pictures) is the client's.

use crate::args::{Args, parse_java_double};
use crate::command_registry::CommandRegistry;
use crate::harness_command::{CommandResult, done};
use crate::harness_exception::{HResult, HarnessException};
use crate::reply::Reply;
use crate::test_harness::TestHarness;
use crate::{block_commands, capture_commands, fmt_fixed, fmt2, gui_commands, images, registries};
use pc_core::phys::HitResult;
use pc_nbt::{CompoundTag, snbt};
use pc_world::item::ItemStack;
use pc_world::level::level_source::LevelSource;
use pc_world::light::LightLayer;

/// A numeric expectation such as 3, =3, >=1, <5, !=0.
pub struct Expect {
    op: &'static str,
    value: f64,
    text: String,
}

impl Expect {
    pub fn parse(a: &Args, s: &str) -> HResult<Expect> {
        let mut op = "=";
        let mut num = s;
        for candidate in [">=", "<=", "!=", "==", ">", "<", "="] {
            if let Some(rest) = s.strip_prefix(candidate) {
                op = if candidate == "==" { "=" } else { candidate };
                num = rest;
                break;
            }
        }
        match parse_java_double(num) {
            Some(value) => Ok(Expect { op, value, text: s.to_string() }),
            None => Err(a.bad("number, optionally after =, !=, <, <=, > or >=", s)),
        }
    }

    pub fn test(&self, actual: f64) -> bool {
        match self.op {
            ">=" => actual >= self.value,
            "<=" => actual <= self.value,
            "!=" => actual != self.value,
            ">" => actual > self.value,
            "<" => actual < self.value,
            _ => actual == self.value,
        }
    }
}

impl std::fmt::Display for Expect {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        if self.op == "=" {
            let text = fmt2(self.value);
            f.write_str(text.strip_suffix(".00").unwrap_or(&text))
        } else {
            f.write_str(&self.text)
        }
    }
}

/// Passes with "ok: <message up to ', expected'>", or fails with the whole message.
fn check(out: &mut Reply, ok: bool, message: String) {
    if ok {
        let shown = match message.find(", expected ") {
            Some(i) => &message[..i],
            None => &message,
        };
        out.line(format!("ok: {shown}"));
    } else {
        out.fail(message);
    }
}

pub const USAGE: &str = "block <x> <y> <z> <block>[:data] | alive <ref> | removed <ref> | count <type|any> <n|>=n..> \
[radius=<r>] | pos <ref> <x> <y> <z> [tolerance=<blocks>] | health <ref> <n|>=n..> | nbt <ref> <path> <value> | \
tilenbt <x> <y> <z> <path> <value> | light <x> <y> <z> <n|>=n..> [sky|block] | wind <x> <y> <z> <percent|>=n..> [up] | \
chips <x> <y> <z> <n|>=n..> | chips holes <n|>=n..> | chips whole|narrow <n|>=n..> | chips thrown <speed|>=n..> | \
chips spread <blocks|>=n..> | chips rise <blocks|>=n..> | chips tumbling <n|>=n..> | screen <name|none> | \
holding <item>[:data] [count] | slot <index> <item>[:data]|empty [count] | target none|entity <ref>|block <x> <y> <z> \
[face] | pixel <x> <y> <#rrggbb> [tolerance=<0-255>] [image] | image <image> <reference> [tolerance=<0-255>] \
[max=<percent>] [patch=<pixels>] [diff=<name>] | brighter <image> <image> [region=<x,y,w,h>] [than=<x,y,w,h>] \
[by=<0-255>] | equals <a> <b>";

pub const HELP: &str = "Check the game state; the command fails (and the script records a failure) when the check \
does not hold. Counts take an operator: 3, >=1, <5, !=0. NBT paths look like Health, Pos[1], Items[0].id; values are \
SNBT. Screens go by the names 'screen open' takes (chest, sign, video...) or by class name. Image names follow \
'compare'. 'wind' checks the wind particles feel there (see 'wind'), on its way (or up, with up) in percent of the \
weather's wind there in the open 2 m up; less than 0 where it eddies back (or goes down). 'chips' checks how many \
chips the block there breaks into on average (see 'surface'): 64 for a whole block; 'chips holes' how many chips there \
are that show a texel too see-through to be drawn; 'chips whole' how many are whole, and 'chips narrow' how many \
narrower (off a blade of grass, a torch's stick or glass's frame); 'chips thrown' how fast (blocks a tick) the chips \
just made fly on average, before they have moved (in a world held still); 'chips spread' how far across, and 'chips \
rise' how high above where they were made, in blocks, the chips there are have gone on average; 'chips tumbling' how \
many chips are lit as tumbling lumps, from all round, past lit as the face they came from (plants' chips, lit from all \
round from the start, left out). 'brighter' holds when the first image is brighter on average (the mean of its \
pixels' luma, 0-255) than the second by at least by= (2): in region= of the first, the whole picture without it, and \
in than= of the second, the same region without it; one image twice compares two places in it.";

pub fn register(r: &mut CommandRegistry) {
    r.group("checks");
    r.add("assert", USAGE, HELP, assert);
}

fn assert(h: &mut TestHarness, a: &mut Args, out: &mut Reply) -> CommandResult {
    let what = a.next("check")?.to_lowercase();
    match what.as_str() {
        "block" => {
            let p = a.next_block_pos()?;
            let spec = a.next("block")?;
            a.end()?;
            let want = registries::parse_block(&spec)?;
            let check_data = spec.rfind(':').is_some_and(|i| i > 0);
            let (id, data, text) = h.with_server_level(|l| {
                (
                    l.get_tile(p[0], p[1], p[2]),
                    l.get_data(p[0], p[1], p[2]),
                    block_commands::describe_short(l, p[0], p[1], p[2]),
                )
            })?;
            let ok = id == want.0 && (!check_data || data == want.1);
            let data_text = if check_data { format!(":{}", want.1) } else { String::new() };
            check(
                out,
                ok,
                format!("{} {} {} is {text}, expected {}{data_text}", p[0], p[1], p[2], registries::block_name(want.0)),
            );
        }
        "alive" | "removed" => {
            let r = a.next("ref")?;
            a.end()?;
            let found = h.entity(&r).ok();
            let state = match found {
                None => None,
                Some(id) => Some(h.read_entity(id, |e| {
                    let alive = !e.base().removed && e.as_mob().is_none_or(|m| m.mob().health > 0);
                    (alive, crate::entity_commands::describe(e, false))
                })?),
            };
            let alive = state.as_ref().is_some_and(|(alive, _)| *alive);
            if (what == "alive") != alive {
                let why = match (&state, found) {
                    (None, _) => "not in the world".to_string(),
                    (Some(_), Some(id)) if alive => format!("alive: {}", h.describe_entity(id)?),
                    (Some(_), Some(id)) => format!("dead or removed: {}", h.describe_entity(id)?),
                    _ => unreachable!(),
                };
                out.fail(format!("{r} is {why}"));
            } else {
                out.line(format!("ok: {r}{}", if alive { " is alive" } else { " is gone" }));
            }
        }
        "count" => {
            let radius = a.option_double("radius", -1.0)?;
            let type_ = a.next("type")?;
            let count = a.next("count")?;
            let expect = Expect::parse(a, &count)?;
            a.end()?;
            let resolved =
                if type_.eq_ignore_ascii_case("any") { None } else { Some(registries::resolve_entity_type(&type_)?) };
            let player = h.player_id()?;
            let mut n = 0;
            for id in crate::entity_commands::find(h, resolved, radius)? {
                if id != player && !h.read_entity(id, |e| e.base().removed)? {
                    n += 1;
                }
            }
            check(out, expect.test(n as f64), format!("{type_} count is {n}, expected {expect}"));
        }
        "pos" => {
            let tolerance = a.option_double("tolerance", 0.5)?;
            let id = h.entity(&a.next("ref")?)?;
            let p = a.next_pos()?;
            a.end()?;
            let (x, y, z) = h.read_entity(id, |e| (e.base().x, e.base().bb.y0, e.base().z))?;
            let distance = ((x - p[0]).powi(2) + (y - p[1]).powi(2) + (z - p[2]).powi(2)).sqrt();
            let message = format!(
                "{} is {} blocks from {} {} {} (tolerance {})",
                h.describe_entity(id)?,
                fmt2(distance),
                fmt2(p[0]),
                fmt2(p[1]),
                fmt2(p[2]),
                fmt2(tolerance)
            );
            check(out, distance <= tolerance, message);
        }
        "health" => {
            let id = h.entity(&a.next("ref")?)?;
            let text = a.next("health")?;
            let expect = Expect::parse(a, &text)?;
            a.end()?;
            let health = h.read_entity(id, |e| e.as_mob().map(|m| m.mob().health).ok_or(e.kind()))?;
            let health = health
                .map_err(|kind| HarnessException(format!("{} has no health", registries::type_name(kind, false))))?;
            let message = format!("health of {} is {health}, expected {expect}", h.describe_entity(id)?);
            check(out, expect.test(health as f64), message);
        }
        "nbt" => {
            let id = h.entity(&a.next("ref")?)?;
            let path = a.next("path")?;
            let expected = a.next("value")?;
            a.end()?;
            let tag = h.read_entity(id, |e| {
                let mut tag = CompoundTag::new();
                e.save_without_id(&mut tag);
                tag
            })?;
            let what = h.describe_entity(id)?;
            nbt(out, &tag, &path, &expected, &what)?;
        }
        "tilenbt" => {
            let p = a.next_block_pos()?;
            let path = a.next("path")?;
            let expected = a.next("value")?;
            a.end()?;
            let tag = h.with_server_level(|l| {
                LevelSource::get_tile_entity(l, p[0], p[1], p[2]).map(|te| {
                    let mut tag = CompoundTag::new();
                    te.save(&mut tag);
                    tag
                })
            })?;
            match tag {
                None => out.fail(format!("no tile entity at {} {} {}", p[0], p[1], p[2])),
                Some(tag) => nbt(out, &tag, &path, &expected, &format!("tile entity at {} {} {}", p[0], p[1], p[2]))?,
            }
        }
        "light" => {
            let sky = a.flag("sky");
            let block_only = a.flag("block");
            let p = a.next_block_pos()?;
            let text = a.next("light")?;
            let expect = Expect::parse(a, &text)?;
            a.end()?;
            let light = h.with_server_level(|l| {
                if sky {
                    l.get_brightness_layer(LightLayer::Sky, p[0], p[1], p[2])
                } else if block_only {
                    l.get_brightness_layer(LightLayer::Block, p[0], p[1], p[2])
                } else {
                    l.get_raw_brightness(p[0], p[1], p[2])
                }
            })?;
            let kind = if sky {
                "sky"
            } else if block_only {
                "block"
            } else {
                "combined"
            };
            check(
                out,
                expect.test(light as f64),
                format!("{kind} light at {} {} {} is {light}, expected {expect}", p[0], p[1], p[2]),
            );
        }
        "chips" => chips(h, a, out)?,
        "wind" => {
            let up = a.flag("up");
            let p = a.next_pos()?;
            let text = a.next("percent")?;
            let expect = Expect::parse(a, &text)?;
            a.end()?;
            h.require_level()?;
            let share =
                h.client.with_particles(|particles, level, _, _| particles.air().share(level, p[0], p[1], p[2], up));
            let share = share.unwrap_or(0.0);
            check(
                out,
                expect.test(share as f64),
                format!(
                    "wind {} at {} {} {} is {}% of the open wind 2 m up, expected {expect}",
                    if up { "up" } else { "on its way" },
                    fmt2(p[0]),
                    fmt2(p[1]),
                    fmt2(p[2]),
                    fmt2(share as f64)
                ),
            );
        }
        "screen" => {
            let expected = a.next("screen")?;
            a.end()?;
            let ok = gui_commands::is_screen(&h.client.play, &expected);
            check(out, ok, format!("screen is {}, expected {expected}", gui_commands::describe_screen(&h.client.play)));
        }
        "holding" => {
            let spec = a.next("item")?;
            let count = if a.has_next() { Some(a.next_int("count")?) } else { None };
            a.end()?;
            let held = h.with_server_player(|sp, _| sp.player.inventory.get_selected().cloned())?;
            stack(out, held.as_ref(), &spec, count, "the held item")?;
        }
        "slot" => {
            let slot = a.next_int("slot")?;
            let spec = a.next("item")?;
            let count = if a.has_next() { Some(a.next_int("count")?) } else { None };
            a.end()?;
            let items = h.with_server_player(|sp, _| sp.player.inventory.items.clone())?;
            if slot < 0 || slot as usize >= items.len() {
                return Err(HarnessException(format!("Inventory slots are 0-{}", items.len() - 1)));
            }
            stack(out, items[slot as usize].as_ref(), &spec, count, &format!("inventory slot {slot}"))?;
        }
        "target" => target(h, a, out)?,
        "pixel" => {
            let tolerance = a.option_int("tolerance", 8)?;
            let x = a.next_int("x")?;
            let y = a.next_int("y")?;
            let colour = a.next("colour")?;
            let name = if a.has_next() { a.next("image")? } else { "@last".into() };
            let image = capture_commands::image(h, &name)?;
            a.end()?;
            let want = parse_colour(a, &colour)?;
            let got = capture_commands::pixel(&image, x, y)?;
            let channel = |shift: u32| ((want >> shift & 0xFF) as i32 - (got >> shift & 0xFF) as i32).abs();
            let delta = channel(16).max(channel(8)).max(channel(0));
            check(
                out,
                delta <= tolerance,
                format!(
                    "pixel {x} {y} is #{got:06X}, expected #{want:06X} (difference {delta}, tolerance {tolerance})"
                ),
            );
        }
        "image" => {
            let tolerance = a.option_int("tolerance", 8)?;
            let max = a.option_double("max", 0.5)?;
            let patch = a.option_int("patch", i32::MAX)?;
            let diff_name = a.option("diff");
            let first = capture_commands::image(h, &a.next("image")?)?;
            let second = capture_commands::image(h, &a.next("reference")?)?;
            a.end()?;
            let d = images::compare(&first, &second, tolerance)?;
            capture_commands::report_difference(h, &d, diff_name.as_deref(), out)?;
            check(
                out,
                d.percent() <= max,
                format!("{}% of pixels differ, expected at most {}%", fmt_fixed(d.percent(), 3), fmt_fixed(max, 3)),
            );
            if patch != i32::MAX {
                check(
                    out,
                    d.largest_patch as i64 <= patch as i64,
                    format!("largest patch of differing pixels {}, expected at most {patch}", d.largest_patch),
                );
            }
        }
        "brighter" => {
            let by = a.option_int("by", 2)?;
            let region = a.option("region");
            let than = a.option("than");
            let first_name = a.next("image")?;
            let second_name = a.next("image to compare with")?;
            a.end()?;
            let b = region.as_deref().map(|r| capture_commands::parse_box(a, r)).transpose()?;
            let than_box = match &than {
                Some(t) => Some(capture_commands::parse_box(a, t)?),
                None => b,
            };
            let first = images::brightness(&capture_commands::image(h, &first_name)?, b);
            let second = images::brightness(&capture_commands::image(h, &second_name)?, than_box);
            let in_region = region.as_ref().map(|r| format!(" in {r}")).unwrap_or_default();
            let in_than = if than_box.is_some() {
                format!(" in {}", than.as_ref().or(region.as_ref()).cloned().unwrap_or_default())
            } else {
                String::new()
            };
            check(
                out,
                first - second >= by as f64,
                format!(
                    "{first_name}{in_region} is {} bright and {second_name}{in_than} {}, brighter by {}, expected by at \
                     least {by}",
                    fmt_fixed(first, 1),
                    fmt_fixed(second, 1),
                    fmt_fixed(first - second, 1)
                ),
            );
        }
        "equals" => {
            let first = a.next("a")?;
            let second = a.next("b")?;
            a.end()?;
            if first == second {
                out.line(format!("ok: '{first}' equals '{second}'"));
            } else {
                out.fail(format!("'{first}' is not '{second}'"));
            }
        }
        _ => return Err(a.bad("check", &what)),
    }
    done()
}

fn chips(h: &mut TestHarness, a: &mut Args, out: &mut Reply) -> HResult<()> {
    h.require_level()?;
    if a.accept("holes") {
        let text = a.next("count")?;
        let expect = Expect::parse(a, &text)?;
        a.end()?;
        let holed = h.client.with_particles(|p, _, atlas, _| p.chips_with_holes(atlas)).unwrap_or(0);
        check(out, expect.test(holed as f64), format!("{holed} chips show a see-through texel, expected {expect}"));
        return Ok(());
    }
    let whole = a.accept("whole");
    if whole || a.accept("narrow") {
        let text = a.next("count")?;
        let expect = Expect::parse(a, &text)?;
        a.end()?;
        let count = h.client.with_particles(|p, _, _, _| p.chips_whole(whole)).unwrap_or(0);
        let what = if whole { " chips are whole" } else { " chips are narrower than a whole one" };
        check(out, expect.test(count as f64), format!("{count}{what}, expected {expect}"));
        return Ok(());
    }
    if a.accept("thrown") {
        let text = a.next("speed")?;
        let expect = Expect::parse(a, &text)?;
        a.end()?;
        let speed = h.client.with_particles(|p, _, _, _| p.new_chip_speed()).unwrap_or(-1.0);
        let message = if speed < 0.0 {
            format!("no chip has just been made, expected them to fly at {expect}")
        } else {
            format!("the chips just made fly at {} blocks a tick on average, expected {expect}", fmt_fixed(speed, 4))
        };
        check(out, speed >= 0.0 && expect.test(speed), message);
        return Ok(());
    }
    if a.accept("tumbling") {
        let text = a.next("count")?;
        let expect = Expect::parse(a, &text)?;
        a.end()?;
        let t = h.client.with_particles(|p, _, _, _| p.chip_tumbling()).unwrap_or([0; 3]);
        check(
            out,
            expect.test(t[2] as f64),
            format!(
                "{} chips are lit as tumbling lumps, from all round, and {} still as the face they came from, expected \
                 {expect} tumbling",
                t[2], t[1]
            ),
        );
        return Ok(());
    }
    let rise = a.accept("rise");
    if rise || a.accept("spread") {
        let text = a.next(if rise { "height" } else { "distance" })?;
        let expect = Expect::parse(a, &text)?;
        a.end()?;
        let d = h.client.with_particles(|p, _, _, _| p.chip_flight(rise)).unwrap_or(-1.0);
        let message = if d < 0.0 {
            format!("there are no chips, expected them to have {}{expect}", if rise { "risen " } else { "spread " })
        } else if rise {
            format!(
                "the chips have risen {} blocks above where they were made on average, expected {expect}",
                fmt_fixed(d, 3)
            )
        } else {
            format!(
                "the chips have gone {} blocks across from where they were made on average, expected {expect}",
                fmt_fixed(d, 3)
            )
        };
        check(out, d >= 0.0 && expect.test(d), message);
        return Ok(());
    }
    let p = a.next_block_pos()?;
    let text = a.next("chips")?;
    let expect = Expect::parse(a, &text)?;
    a.end()?;
    let chips = h
        .client
        .with_particles(|e, level, atlas, mesh| e.chips_for(level, atlas, mesh, p[0], p[1], p[2]))
        .unwrap_or(0.0);
    check(
        out,
        expect.test(chips as f64),
        format!(
            "the block at {} {} {} breaks into {} chips on average, expected {expect}",
            p[0],
            p[1],
            p[2],
            fmt2(chips as f64)
        ),
    );
    Ok(())
}

fn nbt(out: &mut Reply, tag: &CompoundTag, path: &str, expected: &str, what: &str) -> HResult<()> {
    let actual = snbt::path(tag, path).map_err(crate::block_commands::snbt_error)?;
    match actual {
        None => out.fail(format!("{what} has no {path}; its NBT is {}", snbt::write(tag))),
        Some(actual) => {
            let ok = snbt::matches(Some(actual), expected).map_err(crate::block_commands::snbt_error)?;
            check(out, ok, format!("{path} of {what} is {}, expected {expected}", snbt::write(actual)));
        }
    }
    Ok(())
}

fn stack(out: &mut Reply, actual: Option<&ItemStack>, spec: &str, count: Option<i32>, what: &str) -> HResult<()> {
    if spec.eq_ignore_ascii_case("empty") || spec.eq_ignore_ascii_case("none") || spec.eq_ignore_ascii_case("air") {
        check(out, actual.is_none(), format!("{what} is {}, expected empty", registries::item_name(actual)));
        return Ok(());
    }
    let want = registries::parse_item(spec, 1)?;
    let check_data = spec.rfind(':').is_some_and(|i| i > 0);
    let ok = actual.is_some_and(|a| {
        a.id == want.id
            && (!check_data || a.get_aux_value() == want.get_aux_value())
            && count.is_none_or(|c| a.count == c)
    });
    let wanted =
        registries::item_name(Some(&want)).replacen(" x1 ", &count.map_or(" ".to_string(), |c| format!(" x{c} ")), 1);
    check(out, ok, format!("{what} is {}, expected {wanted}", registries::item_name(actual)));
    Ok(())
}

fn target(h: &mut TestHarness, a: &mut Args, out: &mut Reply) -> HResult<()> {
    let kind = a.next("none, entity or block")?.to_lowercase();
    h.require_level()?;
    h.client.play.pick(1.0);
    let hit = h.client.play.hit_result;
    match kind.as_str() {
        "none" => {
            a.end()?;
            let on = describe_hit(h, hit)?;
            check(out, hit.is_none(), format!("the crosshair is on {on}, expected nothing"));
        }
        "entity" => {
            let id = h.entity(&a.next("ref")?)?;
            a.end()?;
            let ok = matches!(hit, Some(HitResult::Entity { entity, .. }) if entity == id);
            let on = describe_hit(h, hit)?;
            let expected = h.describe_entity(id)?;
            check(out, ok, format!("the crosshair is on {on}, expected {expected}"));
        }
        "block" => {
            let p = a.next_block_pos()?;
            let face = if a.has_next() { Some(block_commands::next_face(a)?) } else { None };
            a.end()?;
            let ok = matches!(hit, Some(HitResult::Tile { x, y, z, face: f, .. })
                if [x, y, z] == p && face.is_none_or(|face| face == f));
            let on = describe_hit(h, hit)?;
            let face_text = face.map(|f| format!(" face {}", block_commands::face_name(f))).unwrap_or_default();
            check(out, ok, format!("the crosshair is on {on}, expected block {} {} {}{face_text}", p[0], p[1], p[2]));
        }
        _ => return Err(a.bad("target kind (none, entity or block)", &kind)),
    }
    Ok(())
}

fn describe_hit(h: &mut TestHarness, hit: Option<HitResult>) -> HResult<String> {
    Ok(match hit {
        None => "nothing".into(),
        Some(HitResult::Entity { entity, .. }) => h.describe_entity(entity)?,
        Some(HitResult::Tile { x, y, z, face, .. }) => {
            let block = h.with_server_level(|l| block_commands::describe_short(l, x, y, z))?;
            format!("block {x} {y} {z} ({block}) face {}", block_commands::face_name(face))
        }
    })
}

pub fn parse_colour(a: &Args, s: &str) -> HResult<u32> {
    let hex = if let Some(rest) = s.strip_prefix('#') {
        rest
    } else if s.to_lowercase().starts_with("0x") {
        &s[2..]
    } else {
        s
    };
    if hex.len() != 6 {
        return Err(a.bad("colour as #rrggbb", s));
    }
    u32::from_str_radix(hex, 16).map_err(|_| a.bad("colour as #rrggbb", s))
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::args::NoContext;

    #[test]
    fn expectations_read_as_java_wrote_them() {
        let a = Args::parse("", &NoContext).unwrap();
        let e = Expect::parse(&a, ">=1").unwrap();
        assert!(e.test(1.0) && !e.test(0.5));
        assert_eq!(e.to_string(), ">=1");
        let e = Expect::parse(&a, "==3").unwrap();
        assert!(e.test(3.0));
        assert_eq!(e.to_string(), "3");
        assert_eq!(Expect::parse(&a, "2.5").unwrap().to_string(), "2.50");
        assert_eq!(Expect::parse(&a, "x").err().unwrap().0, "bad number, optionally after =, !=, <, <=, > or >= 'x'");
        assert_eq!(parse_colour(&a, "#FF8000").unwrap(), 0xFF8000);
        assert!(parse_colour(&a, "#FFF").is_err());
    }
}
