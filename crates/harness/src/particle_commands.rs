//! Particles: adds them by the game's own names, and tells how many there are and how they go with the wind (Java:
//! `ParticleCommands`). Particles are the client's: they are drawn, never sent.

use crate::block_commands::next_face;
use crate::command_registry::CommandRegistry;
use crate::harness_command::done;
use crate::harness_exception::HarnessException;
use crate::out;
use pc_core::Vec3;

pub fn register(r: &mut CommandRegistry) {
    r.group("particles");
    r.add(
        "particle",
        "<name> <x> <y> <z> [<xa> <ya> <za>] [count=<n>]",
        "Add n particles (1) by the game's own names, as a block or an entity does (smoke, largesmoke, explode, flame, \
         reddust, snowshovel, splash, bubble, heart, note, portal, lava, leaf...), at x y z with the speeds given; only \
         within 16 blocks of the player, as in the game.",
        |h, a, out| {
            let count = a.option_int("count", 1)?;
            let name = a.next("name")?;
            let p = a.next_pos()?;
            let (mut xa, mut ya, mut za) = (0.0, 0.0, 0.0);
            if a.has_next() {
                xa = a.next_double("xa")?;
                ya = a.next_double("ya")?;
                za = a.next_double("za")?;
            }
            a.end()?;
            h.require_level()?;
            if let Some(cl) = &mut h.client.play.level {
                for _ in 0..count {
                    cl.level.add_particle(&name, p[0], p[1], p[2], xa, ya, za);
                }
            }
            h.client.make_particles_now();
            out!(out, "added {count} {name}");
            done()
        },
    );
    r.add(
        "particles",
        "",
        "How many particles there are, and of them the soft ones and those going; for each kind (the chips of each \
         block by themselves) how many, what one weighs and how fast it falls through still air at most, or whether it \
         is of the air itself or no thing in the air at all, how fast they move on average, how many are in the air, \
         lying on a block and against one, and how fast the wind blows where they are; the falling leaves flying, lying \
         and afloat, and how fast the flying ones drift and fall; and the weather's wind.",
        |h, a, out| {
            a.end()?;
            let lines = h.client.play.particles.as_mut().map(|p| p.describe()).unwrap_or_default();
            for line in lines {
                out.line(line);
            }
            done()
        },
    );
    r.add(
        "surface",
        "<x> <y> <z>",
        "What the block at x y z looks like to break into chips: the surface it shows, in square blocks of it that can \
         be seen (a whole block six), how many chips it breaks into on average (64 for a whole block) and where they fly \
         out from in its place; and each face it is drawn with: its texture, how much of it can be seen, which way it \
         looks, the sixteenths of its texture it covers, its tint, its glow and what is drawn over it.",
        |h, a, out| {
            let p = a.next_block_pos()?;
            a.end()?;
            h.require_level()?;
            let lines = h
                .client
                .with_particles(|e, level, atlas, mesh| e.describe_surface(level, atlas, mesh, p[0], p[1], p[2]))
                .unwrap_or_default();
            for line in lines {
                out.line(line);
            }
            done()
        },
    );
    r.add(
        "crack",
        "<x> <y> <z> <face> [<hx> <hy> <hz>] [count=<n>]",
        "Knock n chips (1) off the block at x y z with blows on a face (down, up, north, south, west, east or 0-5) as \
         the game does while digging, each from about where the blow lands (hx hy hz, on the face; anywhere on it \
         without), without digging the block.",
        |h, a, out| {
            let count = a.option_int("count", 1)?;
            let p = a.next_block_pos()?;
            let face = next_face(a)?;
            let hit = if a.has_next() {
                let at = a.next_pos()?;
                Some(Vec3::new(at[0], at[1], at[2]))
            } else {
                None
            };
            a.end()?;
            if h.with_server_level(|l| l.get_tile(p[0], p[1], p[2]))? == 0 {
                return Err(HarnessException(format!("There is no block at {} {} {}", p[0], p[1], p[2])));
            }
            h.client.with_particles(|e, level, atlas, mesh| {
                for _ in 0..count {
                    e.crack(level, atlas, mesh, p[0], p[1], p[2], face, hit);
                }
            });
            out!(out, "knocked {count} off {} {} {}", p[0], p[1], p[2]);
            done()
        },
    );
    r.add(
        "wind",
        "<x> <y> <z>",
        "The wind particles feel at x y z, worked out afresh: its velocity in blocks a tick, against the weather's wind \
         there in the open 2 m up; the share of that on its way (less than 0 where it eddies back) and up; and what the \
         blocks round it do: how much of the wind reaches there past what stands upwind, how much of that goes on its \
         way and up, how high over the ground it is and how strong the wind is that high, and whether it is under a \
         roof, and with a way out downwind.",
        |h, a, out| {
            let p = a.next_pos()?;
            a.end()?;
            h.require_level()?;
            let line = h.client.with_particles(|e, level, _, _| e.air().describe(level, p[0], p[1], p[2]));
            out.line(line.unwrap_or_else(|| "no wind".into()));
            done()
        },
    );
}
