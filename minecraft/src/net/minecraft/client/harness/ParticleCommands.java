package net.minecraft.client.harness;

import net.minecraft.client.particle.LocalWind;
import net.minecraft.world.level.Level;
import net.minecraft.world.phys.Vec3;

/** Particles: adds them by the game's own names, and tells how many there are and how they go with the wind. */
final class ParticleCommands {
    private ParticleCommands() {
    }

    static void register(CommandRegistry r) {
        r.group("particles");
        r.add("particle", "<name> <x> <y> <z> [<xa> <ya> <za>] [count=<n>]",
            "Add n particles (1) by the game's own names, as a block or an entity does (smoke, largesmoke, explode, flame, reddust, "
                + "snowshovel, splash, bubble, heart, note, portal, lava, leaf...), at x y z with the speeds given; "
                + "only within 16 blocks of the player, as in the game.",
            (h, a, out) -> {
                int count = a.optionInt("count", 1);
                String name = a.next("name");
                double[] p = a.nextPos();
                double xa = 0.0;
                double ya = 0.0;
                double za = 0.0;
                if (a.hasNext()) {
                    xa = a.nextDouble("xa");
                    ya = a.nextDouble("ya");
                    za = a.nextDouble("za");
                }

                a.end();
                Level level = h.level();
                for (int i = 0; i < count; i++) {
                    level.addParticle(name, p[0], p[1], p[2], xa, ya, za);
                }

                out.line("added " + count + " " + name);
                return null;
            });
        r.add("particles", "",
            "How many particles there are, and of them the soft ones and those going; for each kind (the chips of each block by "
                + "themselves) how many, what one weighs and how fast it falls through still air at most, or whether it is of the air "
                + "itself or no thing in the air at all, how fast they move on average, how many are in the air, lying on a block "
                + "and against one, and how fast the wind blows where they are; the falling leaves flying, lying and afloat, and "
                + "how fast the flying ones drift and fall; and the weather's wind.",
            (h, a, out) -> {
                a.end();
                for (String line : h.mc.particleEngine.describe()) {
                    out.line(line);
                }

                return null;
            });
        r.add("surface", "<x> <y> <z>",
            "What the block at x y z looks like to break into chips: the surface it shows, in square blocks of it that can be seen "
                + "(a whole block six), how many chips it breaks into on average (64 for a whole block) and where they fly out "
                + "from in its place; and each face it is drawn with: its texture, how much of it can be seen, which way it looks, "
                + "the sixteenths of its texture it covers, its tint, its glow and what is drawn over it.",
            (h, a, out) -> {
                int[] p = a.nextBlockPos();
                a.end();
                for (String line : h.mc.particleEngine.describeSurface(p[0], p[1], p[2])) {
                    out.line(line);
                }

                return null;
            });
        r.add("crack", "<x> <y> <z> <face> [<hx> <hy> <hz>] [count=<n>]",
            "Knock n chips (1) off the block at x y z with blows on a face (down, up, north, south, west, east or 0-5) as the "
                + "game does while digging, each from about where the blow lands (hx hy hz, on the face; anywhere on it without), "
                + "without digging the block.",
            (h, a, out) -> {
                int count = a.optionInt("count", 1);
                int[] p = a.nextBlockPos();
                int face = BlockCommands.face(a, a.next("face"));
                Vec3 hit = null;
                if (a.hasNext()) {
                    double[] at = a.nextPos();
                    hit = Vec3.newTemp(at[0], at[1], at[2]);
                }

                a.end();
                if (h.level().getTile(p[0], p[1], p[2]) == 0) {
                    throw new HarnessException("There is no block at " + p[0] + " " + p[1] + " " + p[2]);
                }

                for (int i = 0; i < count; i++) {
                    h.mc.particleEngine.crack(p[0], p[1], p[2], face, hit == null ? null : Vec3.newTemp(hit.x, hit.y, hit.z));
                }

                out.line("knocked " + count + " off " + p[0] + " " + p[1] + " " + p[2]);
                return null;
            });
        r.add("wind", "<x> <y> <z>",
            "The wind particles feel at x y z, worked out afresh: its velocity in blocks a tick, against the weather's wind there "
                + "in the open 2 m up; the share of that on its way (less than 0 where it eddies back) and up; and what the blocks "
                + "round it do: how much of the wind reaches there past what stands upwind, how much of that goes on its way and "
                + "up, how high over the ground it is and how strong the wind is that high, and whether it is under a roof, and "
                + "with a way out downwind.",
            (h, a, out) -> {
                double[] p = a.nextPos();
                a.end();
                LocalWind air = h.mc.particleEngine.air();
                out.line(air == null ? "no wind" : air.describe(h.level(), p[0], p[1], p[2]));
                return null;
            });
    }
}
