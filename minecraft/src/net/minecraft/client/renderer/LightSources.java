package net.minecraft.client.renderer;

import java.util.Arrays;
import java.util.HashMap;
import java.util.Iterator;
import java.util.List;
import net.minecraft.world.entity.Entity;
import net.minecraft.world.entity.Lightning;
import net.minecraft.world.entity.Mob;
import net.minecraft.world.entity.item.ItemEntity;
import net.minecraft.world.entity.item.Minecart;
import net.minecraft.world.entity.item.PrimedTnt;
import net.minecraft.world.entity.monster.Creeper;
import net.minecraft.world.entity.player.Player;
import net.minecraft.world.entity.projectile.Fireball;
import net.minecraft.world.item.Item;
import net.minecraft.world.item.ItemInstance;
import net.minecraft.world.level.Level;
import net.minecraft.world.level.tile.Tile;

/**
 * The things that shine as they move, for {@link LightVolume}: a torch, glowstone or a jack-o'-lantern in a hand or
 * lying on the ground, anything on fire, a ghast's fireball, a lit TNT block, a creeper about to go off, a minecart's
 * burning furnace, a stroke of lightning. Each lights the world round it as a block giving off the same light would.
 *
 * <p>A light comes on and goes off quickly rather than at once (a torch taken in hand, a mob catching fire), and the
 * light of a thing that is gone (an item picked up, a burning mob that died) dies down where it was; only lightning
 * strikes at once.
 */
final class LightSources {
    /** Floats a light takes in the list collect fills: x, y, z in the world, then its level, 0 to 15. */
    static final int STRIDE = 4;
    /** How fast a light comes on or goes off, in levels a tick: all the way in three ticks. */
    private static final float RAMP = 5.0F;
    private static final float[] EMPTY = new float[0];
    private float[] found = EMPTY;
    private long[] order = new long[0];
    /** How bright each entity's light is now, as it comes on or goes off, by the entity's id. */
    private final HashMap<Integer, Glow> glows = new HashMap<>();
    private Level glowLevel;

    /** An entity's light on its way to how bright it should be. */
    private static final class Glow {
        /** How bright it is now, 0 to 15. */
        float shown;
        /** The game time it was last brought up to, in ticks. */
        double time;
        /** Where it was last, for a light dying down after the entity is gone. */
        double x;
        double y;
        double z;
        boolean seen;
    }

    /**
     * Finds the lights within reach of the camera and puts the nearest of them, at most max, into out (STRIDE floats
     * each), their levels fading out over the last stretch of the reach so that none comes or goes at once. Returns how
     * many it put in.
     */
    int collect(Level level, float a, double cx, double cy, double cz, float reach, float fade, int max, float[] out) {
        if (level != this.glowLevel) {
            this.glows.clear();
            this.glowLevel = level;
        }

        double now = level.getTickTime() + a;
        for (Glow glow : this.glows.values()) {
            glow.seen = false;
        }

        int count = 0;
        count = this.gather(level.getAllEntities(), a, now, cx, cy, cz, reach, fade, count);
        count = this.gather(level.levelEntities, a, now, cx, cy, cz, reach, fade, count);
        // The lights of what is gone die down where they were.
        for (Iterator<Glow> it = this.glows.values().iterator(); it.hasNext(); ) {
            Glow glow = it.next();
            if (glow.seen) {
                continue;
            }

            ramp(glow, 0.0F, now);
            if (glow.shown <= 0.0F) {
                it.remove();
            } else {
                count = this.add(glow.x, glow.y, glow.z, glow.shown, cx, cy, cz, reach, fade, count);
            }
        }

        if (count <= max) {
            System.arraycopy(this.found, 0, out, 0, count * STRIDE);
            return count;
        }

        // Too many: keep the nearest.
        if (this.order.length < count) {
            this.order = new long[count];
        }

        for (int i = 0; i < count; i++) {
            double dx = this.found[i * STRIDE] - cx;
            double dy = this.found[i * STRIDE + 1] - cy;
            double dz = this.found[i * STRIDE + 2] - cz;
            this.order[i] = (long)(dx * dx + dy * dy + dz * dz) << 20 | i;
        }

        Arrays.sort(this.order, 0, count);
        for (int i = 0; i < max; i++) {
            int which = (int)(this.order[i] & 0xFFFFF);
            System.arraycopy(this.found, which * STRIDE, out, i * STRIDE, STRIDE);
        }

        return max;
    }

    private int gather(List<?> entities, float a, double now, double cx, double cy, double cz, float reach, float fade, int count) {
        for (int i = 0; i < entities.size(); i++) {
            Entity e = (Entity)entities.get(i);
            float target = emission(e, a);
            Glow glow = this.glows.get(e.entityId);
            if (glow == null) {
                if (target < 1.0F) {
                    continue;
                }

                glow = new Glow();
                glow.time = now;
                this.glows.put(e.entityId, glow);
            }

            // Where it shines from: a hand's height on a mob or a player, the middle of anything else.
            double x = e.xOld + (e.x - e.xOld) * a;
            double y = e.yOld + (e.y - e.yOld) * a - e.heightOffset + e.bbHeight * (e instanceof Mob ? 0.6 : 0.5);
            double z = e.zOld + (e.z - e.zOld) * a;
            glow.seen = true;
            glow.x = x;
            glow.y = y;
            glow.z = z;
            if (e instanceof Lightning) {
                glow.shown = target;
                glow.time = now;
            } else {
                ramp(glow, target, now);
            }

            if (glow.shown <= 0.0F && target <= 0.0F) {
                this.glows.remove(e.entityId);
                continue;
            }

            count = this.add(x, y, z, glow.shown, cx, cy, cz, reach, fade, count);
        }

        return count;
    }

    /** Brings a light up or down toward target as far as it goes in the time since it was last, now in ticks. */
    private static void ramp(Glow glow, float target, double now) {
        double since = now - glow.time;
        glow.time = now;
        if (since <= 0.0) {
            return;
        }

        float step = (float)Math.min(since, 20.0) * RAMP;
        glow.shown = glow.shown < target ? Math.min(target, glow.shown + step) : Math.max(target, glow.shown - step);
    }

    /** Puts a light into the list, if it is within reach, fading over the last stretch of the reach. */
    private int add(double x, double y, double z, float level, double cx, double cy, double cz, float reach, float fade, int count) {
        double dx = x - cx;
        double dy = y - cy;
        double dz = z - cz;
        double distance = Math.sqrt(dx * dx + dy * dy + dz * dz);
        if (level <= 0.0F || distance >= reach || y < 0.0 || y >= 128.0) {
            return count;
        }

        if (distance > fade) {
            level *= (float)((reach - distance) / (reach - fade));
        }

        if ((count + 1) * STRIDE > this.found.length) {
            this.found = Arrays.copyOf(this.found, Math.max(64, this.found.length * 2));
        }

        this.found[count * STRIDE] = (float)x;
        this.found[count * STRIDE + 1] = (float)y;
        this.found[count * STRIDE + 2] = (float)z;
        this.found[count * STRIDE + 3] = level;
        return count + 1;
    }

    /** How brightly an entity shines, 0 to 15, as a block light level. */
    static float emission(Entity e, float a) {
        float light = e.isOnFire() ? 15.0F : 0.0F;
        if (e instanceof Player) {
            light = Math.max(light, emission(((Player)e).getSelectedItem()));
        } else if (e instanceof Mob) {
            light = Math.max(light, emission(((Mob)e).getCarriedItem()));
        }

        if (e instanceof ItemEntity) {
            light = Math.max(light, emission(((ItemEntity)e).item));
        } else if (e instanceof Fireball) {
            light = 15.0F;
        } else if (e instanceof Lightning) {
            light = ((Lightning)e).isFlashing() ? 15.0F : 0.0F;
        } else if (e instanceof PrimedTnt) {
            // Brighter as the fuse burns down, and brighter still each time it flashes white.
            PrimedTnt tnt = (PrimedTnt)e;
            float burnt = 1.0F - Math.max(tnt.life - a + 1.0F, 0.0F) / 80.0F;
            light = Math.max(light, 4.0F + 6.0F * burnt + 5.0F * tnt.getFlash(a));
        } else if (e instanceof Creeper) {
            light = Math.max(light, 9.0F * Math.min(((Creeper)e).getSwelling(a), 1.0F));
        } else if (e instanceof Minecart) {
            Minecart cart = (Minecart)e;
            if (cart.type == 2 && cart.fuel > 0) {
                light = Math.max(light, 13.0F);
            }
        }

        return Math.min(light, 15.0F);
    }

    /** How brightly an item shines, held or dropped: a block by the light it gives off, lava in a bucket fully. */
    static float emission(ItemInstance item) {
        if (item == null) {
            return 0.0F;
        } else if (item.id < 256) {
            return Tile.lightEmission[item.id];
        } else if (item.id == Item.bucket_lava.id) {
            return 15.0F;
        } else {
            return item.id == Item.yellowDust.id ? 8.0F : 0.0F;
        }
    }
}
