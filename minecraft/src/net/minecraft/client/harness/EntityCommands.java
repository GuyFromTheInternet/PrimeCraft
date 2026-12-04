package net.minecraft.client.harness;

import com.mojang.nbt.CompoundTag;
import java.util.ArrayList;
import java.util.Comparator;
import java.util.List;
import java.util.Locale;
import net.minecraft.world.entity.Entity;
import net.minecraft.world.entity.Lightning;
import net.minecraft.world.entity.Mob;
import net.minecraft.world.entity.Painting;
import net.minecraft.world.entity.item.ItemEntity;
import net.minecraft.world.entity.player.Player;
import net.minecraft.world.item.Item;
import net.minecraft.world.item.ItemInstance;
import net.minecraft.world.level.Level;
import net.minecraft.world.level.tile.Tile;

/** Spawning, inspecting and manipulating entities: mobs, players, items, vehicles, projectiles, paintings. */
final class EntityCommands {
    private EntityCommands() {
    }

    static void register(CommandRegistry r) {
        r.group("entities");
        r.add("spawn",
            "<type> <x> <y> <z> [yaw] [pitch] [{nbt}] [as=<var>] [frozen] [despawn] [name=..|motive=.. dir=..|block=..|item=.. count=..|type=..]",
            "Spawn any entity with its feet at x y z (yaw 0 faces south, +z). The id goes into $last (and $<var>). 'frozen' pins it in place; "
                + "spawned mobs never despawn unless 'despawn' is given. name= names a Player NPC; Painting takes motive= and dir= (0-3) at a wall block; "
                + "FallingSand takes block=; Item takes item= and count=; Minecart takes type= (0 cart, 1 chest, 2 furnace). 'list entities' shows the types.",
            (h, a, out) -> {
                String as = a.option("as");
                boolean frozen = a.flag("frozen");
                boolean despawn = a.flag("despawn");
                String type = a.next("type");
                double[] p = a.nextPos();
                float yaw = 0.0F;
                float pitch = 0.0F;
                if (a.hasNext() && isNumber(a.peek())) {
                    yaw = a.nextFloat("yaw");
                }

                if (a.hasNext() && isNumber(a.peek())) {
                    pitch = a.nextFloat("pitch");
                }

                Level level = h.level();
                // Takes the type's own options (name=, motive=...) from wherever they are in the line.
                Entity e = Registries.create(type, level, p[0], p[1], p[2], yaw, pitch, a);
                String nbt = a.hasNext() && a.peek().startsWith("{") ? a.next("nbt") : null;
                a.end();
                if (nbt != null) {
                    applyNbt(e, nbt);
                }

                if (e instanceof Mob) {
                    ((Mob)e).persistent = !despawn;
                }

                boolean added = e instanceof Lightning ? level.addLevelEntity(e) : level.addEntity(e);
                if (!added) {
                    throw new HarnessException("The world refused the entity (is its chunk loaded?)");
                }

                if (frozen) {
                    h.pin(e);
                }

                h.setVariable("last", Integer.toString(e.entityId));
                if (as != null) {
                    h.setVariable(as, Integer.toString(e.entityId));
                }

                out.line("spawned " + TestHarness.describe(e));
                return null;
            });
        r.add("entity", "<ref> [info | tp <x> <y> <z> [yaw pitch] | rotate <yaw> [pitch] | lookat <x> <y> <z> | motion <dx> <dy> <dz> | nbt <{nbt}> | "
                + "health <n> | hurt <n> | kill | remove | fire <ticks> | ride <ref> | dismount | freeze | unfreeze | "
                + "hold <item>|none | armor <head|chest|legs|feet> <item>|none | swing | sneak <on|off>]",
            "Inspect or change one entity. <ref> is an id, $var, @player, @camera or @target. 'info' (the default) prints its state and NBT; "
                + "'nbt' merges NBT ({Color:4b}, {Saddle:1b}, {Size:3}, {powered:1b}, {Angry:1b}...); 'freeze' pins it in place. "
                + "hold, armor, swing and sneak dress and pose player NPCs (for the local player use 'hold', 'armor', 'swing' and 'key sneak').",
            (h, a, out) -> {
                Entity e = h.entity(a.next("ref"));
                String action = a.nextOr("info").toLowerCase(Locale.ROOT);
                switch (action) {
                    case "info":
                        a.end();
                        info(h, e, out);
                        return null;
                    case "tp": {
                        double[] p = a.nextPos();
                        float yaw = a.hasNext() ? a.nextFloat("yaw") : e.yRot;
                        float pitch = a.hasNext() ? a.nextFloat("pitch") : e.xRot;
                        a.end();
                        TestHarness.teleport(e, p[0], p[1], p[2], yaw, pitch);
                        break;
                    }
                    case "rotate": {
                        float yaw = a.nextFloat("yaw");
                        float pitch = a.hasNext() ? a.nextFloat("pitch") : e.xRot;
                        a.end();
                        rotate(e, yaw, pitch);
                        break;
                    }
                    case "lookat": {
                        double[] t = a.nextPos();
                        a.end();
                        double eyeY = e.bb.y0 + e.getHeadHeight() + (e instanceof Player ? 1.62 - 0.12 : 0.0);
                        float[] angles = TestHarness.lookAngles(e.x, eyeY, e.z, t[0], t[1], t[2]);
                        rotate(e, angles[0], angles[1]);
                        break;
                    }
                    case "motion": {
                        e.xd = a.nextDouble("dx");
                        e.yd = a.nextDouble("dy");
                        e.zd = a.nextDouble("dz");
                        a.end();
                        if (h.unpin(e)) {
                            out.line("(unfrozen so it can move)");
                        }

                        break;
                    }
                    case "nbt":
                        applyNbt(e, a.next("nbt"));
                        a.end();
                        break;
                    case "health": {
                        int health = a.nextInt("health");
                        a.end();
                        mob(e).health = health;
                        break;
                    }
                    case "hurt": {
                        int damage = a.nextInt("damage");
                        a.end();
                        boolean hurt = e.hurt(null, damage);
                        out.line(hurt ? "hurt" : "not hurt (invulnerable right now?)");
                        break;
                    }
                    case "kill":
                        a.end();
                        kill(e);
                        break;
                    case "remove":
                        a.end();
                        if (e == h.mc.player) {
                            throw new HarnessException("The player cannot be removed");
                        }

                        e.remove();
                        h.unpin(e);
                        break;
                    case "fire": {
                        e.onFire = a.nextInt("ticks");
                        a.end();
                        break;
                    }
                    case "ride": {
                        Entity mount = h.entity(a.next("mount"));
                        a.end();
                        e.ride(mount);
                        break;
                    }
                    case "dismount":
                        a.end();
                        if (e.riding != null) {
                            e.ride(null);
                        }

                        break;
                    case "freeze":
                        a.end();
                        h.pin(e);
                        break;
                    case "unfreeze":
                        a.end();
                        h.unpin(e);
                        break;
                    case "hold": {
                        String spec = a.next("item");
                        int count = a.hasNext() ? a.nextInt("count") : 1;
                        a.end();
                        Player p = player(e);
                        p.inventory.items[p.inventory.selected] = spec.equalsIgnoreCase("none") ? null : Registries.parseItem(spec, count);
                        out.line("holding " + Registries.itemName(p.inventory.getSelected()));
                        break;
                    }
                    case "armor": {
                        String slotName = a.next("slot");
                        String spec = a.next("item");
                        a.end();
                        int slot = -1;
                        for (int i = 0; i < PlayerCommands.ARMOR_SLOTS.length; i++) {
                            if (PlayerCommands.ARMOR_SLOTS[i].equalsIgnoreCase(slotName)) {
                                slot = i;
                            }
                        }

                        if (slot < 0) {
                            throw a.bad("armour slot (head, chest, legs or feet)", slotName);
                        }

                        Player p = player(e);
                        p.inventory.armor[slot] = spec.equalsIgnoreCase("none") ? null : Registries.parseItem(spec, 1);
                        out.line(PlayerCommands.ARMOR_SLOTS[slot] + ": " + Registries.itemName(p.inventory.armor[slot]));
                        break;
                    }
                    case "swing":
                        a.end();
                        player(e).swing();
                        break;
                    case "sneak": {
                        boolean on = a.nextBool("on/off");
                        a.end();
                        if (e == h.mc.player) {
                            throw new HarnessException("The local player crouches with its own controls: use 'key sneak down' or 'key sneak up'");
                        }

                        e.setSneaking(on);
                        break;
                    }
                    default:
                        throw a.bad("action", action);
                }

                h.repin(e);
                out.line(TestHarness.describe(e));
                return null;
            });
        r.add("entities", "[type] [radius=<blocks>] [all]",
            "List entities near the origin (default radius 64; 'all' for the whole world), nearest first.", (h, a, out) -> {
                boolean all = a.flag("all");
                double radius = a.optionDouble("radius", 64.0);
                String type = a.hasNext() ? Registries.resolveEntityType(a.next("type")) : null;
                a.end();
                List<Entity> found = find(h, type, all ? -1.0 : radius);
                for (Entity e : found) {
                    out.line(TestHarness.describe(e) + (h.isPinned(e) ? " (frozen)" : ""));
                }

                out.printf("%d entities", found.size());
                return null;
            });
        r.add("killall", "[type] [radius=<blocks>]", "Remove every entity except the player (or only one type), at once and without drops.", (h, a, out) -> {
            double radius = a.optionDouble("radius", -1.0);
            String type = a.hasNext() ? Registries.resolveEntityType(a.next("type")) : null;
            a.end();
            int n = 0;
            for (Entity e : find(h, type, radius)) {
                if (e != h.mc.player) {
                    e.remove();
                    h.unpin(e);
                    n++;
                }
            }

            out.printf("removed %d entities", n);
            return null;
        });
        r.add("interact", "<ref>", "The player right-clicks an entity with the held item (shear a sheep, saddle or ride a pig, tame a wolf, milk a cow...).",
            (h, a, out) -> {
                Entity e = h.entity(a.next("ref"));
                a.end();
                Player player = h.player();
                ItemInstance held = player.inventory.getSelected();
                h.mc.gameMode.interact(player, e);
                if (held != null && held.count <= 0) {
                    player.inventory.items[player.inventory.selected] = null;
                }

                h.repin(e);
                out.line("interacted with " + TestHarness.describe(e));
                return null;
            });
        r.add("attack", "<ref>", "The player hits an entity with the held item.", (h, a, out) -> {
            Entity e = h.entity(a.next("ref"));
            a.end();
            Player player = h.player();
            player.swing();
            h.mc.gameMode.attack(player, e);
            out.line("attacked " + TestHarness.describe(e));
            return null;
        });
        r.add("gallery", "<mobs|items|blocks|paintings> <x> <y> <z> [spacing=<n>] [columns=<n>] [frozen]",
            "Lay out one of everything in rows from x y z going east (+x) and south (+z): every mob type, every item as a dropped "
                + "item, every block (placed raw), or every painting on a wall. Prints what went where.",
            (h, a, out) -> {
                boolean frozen = a.flag("frozen");
                String kind = a.next("kind").toLowerCase(Locale.ROOT);
                int spacing = a.optionInt("spacing", kind.equals("mobs") ? 4 : kind.equals("paintings") ? 6 : 2);
                int columns = a.optionInt("columns", kind.equals("items") || kind.equals("blocks") ? 16 : 8);
                int[] origin = a.nextBlockPos();
                a.end();
                gallery(h, kind, origin, spacing, Math.max(1, columns), frozen, out);
                return null;
            });
    }

    private static boolean isNumber(String s) {
        try {
            Double.parseDouble(s);
            return true;
        } catch (NumberFormatException e) {
            return false;
        }
    }

    private static Player player(Entity e) {
        if (!(e instanceof Player)) {
            throw new HarnessException(TestHarness.typeName(e) + " is not a player; only players hold items, wear armour and swing");
        }

        return (Player)e;
    }

    private static Mob mob(Entity e) {
        if (!(e instanceof Mob)) {
            throw new HarnessException(TestHarness.typeName(e) + " has no health");
        }

        return (Mob)e;
    }

    static void rotate(Entity e, float yaw, float pitch) {
        e.yRotO = e.yRot = yaw;
        e.xRotO = e.xRot = pitch;
        if (e instanceof Mob) {
            Mob m = (Mob)e;
            m.yBodyRotO = m.yBodyRot = yaw;
        }
    }

    static void kill(Entity e) {
        if (e instanceof Mob) {
            Mob m = (Mob)e;
            m.invulnerableTime = 0;
            m.hurt(null, Math.max(1000, m.health + 1));
            if (m.health > 0) {
                m.health = 0;
                m.die(null);
            }
        } else if (!e.hurt(null, 1000) || !e.removed) {
            e.remove();
        }
    }

    static void applyNbt(Entity e, String snbt) {
        CompoundTag tag = new CompoundTag();
        e.saveWithoutId(tag);
        Snbt.merge(tag, Snbt.parseCompound(snbt));
        e.load(tag);
    }

    static void info(TestHarness h, Entity e, Reply out) {
        out.line(TestHarness.describe(e));
        out.printf(
            "  motion %.3f %.3f %.3f, on ground %s, fire %d, air %d, fall distance %.2f",
            e.xd,
            e.yd,
            e.zd,
            e.onGround,
            e.onFire,
            e.airSupply,
            e.getFallDistance()
        );
        out.printf("  box %.2f %.2f %.2f .. %.2f %.2f %.2f, class %s", e.bb.x0, e.bb.y0, e.bb.z0, e.bb.x1, e.bb.y1, e.bb.z1, e.getClass().getName());
        if (e instanceof Mob) {
            Mob m = (Mob)e;
            out.printf("  body yaw %.1f, hurt time %d, death time %d, persistent %s, alive %s", m.yBodyRot, m.hurtTime, m.deathTime, m.persistent, m.isAlive());
        }

        if (e instanceof Player) {
            Player p = (Player)e;
            out.line("  name " + p.name + ", holding " + Registries.itemName(p.inventory.getSelected()) + ", sleeping " + p.isSleeping());
        }

        if (e.riding != null) {
            out.line("  riding " + TestHarness.describe(e.riding));
        }

        if (e.rider != null) {
            out.line("  ridden by " + TestHarness.describe(e.rider));
        }

        if (h.isPinned(e)) {
            out.line("  frozen in place by the harness");
        }

        CompoundTag tag = new CompoundTag();
        e.saveWithoutId(tag);
        out.line("  nbt " + Snbt.write(tag));
    }

    /** Entities of a type (null: any) within radius of the origin (negative: anywhere), nearest first. */
    static List<Entity> find(TestHarness h, String type, double radius) {
        Level level = h.level();
        final int[] o = h.getOrigin();
        List<Entity> found = new ArrayList<>();
        for (Entity e : TestHarness.allEntities(level)) {
            if (type != null && !TestHarness.typeName(e).equalsIgnoreCase(type)
                && !(type.equals("Player") && e instanceof Player)
                && !(type.equals("Lightning") && e instanceof Lightning)) {
                continue;
            }

            if (radius >= 0.0 && e.distanceToSqr(o[0] + 0.5, o[1], o[2] + 0.5) > radius * radius) {
                continue;
            }

            found.add(e);
        }

        found.sort(Comparator.comparingDouble(e -> e.distanceToSqr(o[0] + 0.5, o[1], o[2] + 0.5)));
        return found;
    }

    private static void gallery(TestHarness h, String kind, int[] o, int spacing, int columns, boolean frozen, Reply out) {
        Level level = h.level();
        List<Entity> spawned = new ArrayList<>();
        int i = 0;
        switch (kind) {
            case "mobs":
                for (String type : Registries.mobTypes()) {
                    int x = o[0] + i % columns * spacing;
                    int z = o[2] + i / columns * spacing;
                    Args none = Args.parse("", h);
                    Entity e = Registries.create(type, level, x + 0.5, o[1], z + 0.5, 0.0F, 0.0F, none);
                    if (e instanceof Mob) {
                        ((Mob)e).persistent = true;
                    }

                    if (level.addEntity(e)) {
                        spawned.add(e);
                        out.printf("%-10s #%d at %d %d %d", type, e.entityId, x, o[1], z);
                        i++;
                    }
                }

                break;
            case "items":
                for (int id = 1; id < Item.items.length; id++) {
                    if (Item.items[id] == null) {
                        continue;
                    }

                    int x = o[0] + i % columns * spacing;
                    int z = o[2] + i / columns * spacing;
                    ItemEntity e = new ItemEntity(level, x + 0.5, o[1] + 0.25, z + 0.5, new ItemInstance(id, 1, 0));
                    e.xd = e.yd = e.zd = 0.0;
                    // Long enough that nothing in the gallery despawns during a test.
                    e.age = -1000000;
                    e.throwTime = 1000000;
                    if (level.addEntity(e)) {
                        spawned.add(e);
                        out.printf("%-24s id %-4d #%d at %d %d %d", Registries.itemTypeName(e.item), id, e.entityId, x, o[1], z);
                        i++;
                    }
                }

                break;
            case "blocks":
                for (int id = 1; id < 256; id++) {
                    if (Tile.tiles[id] == null) {
                        continue;
                    }

                    int x = o[0] + i % columns * spacing;
                    int z = o[2] + i / columns * spacing;
                    BlockCommands.set(level, x, o[1], z, id, 0, true);
                    out.printf("%-22s id %-3d at %d %d %d", Registries.blockName(id), id, x, o[1], z);
                    i++;
                }

                return;
            case "paintings":
                for (Painting.Motive motive : Painting.Motive.values()) {
                    int x = o[0] + i * spacing;
                    int y = o[1];
                    int z = o[2];
                    // A wall of planks behind (north of) the painting, big enough for the largest (4x4) motive.
                    for (int wx = -2; wx <= 3; wx++) {
                        for (int wy = 0; wy <= 4; wy++) {
                            BlockCommands.set(level, x + wx, y + wy, z - 1, Tile.wood.id, 0, true);
                        }
                    }

                    Painting p = new Painting(level, x, y + 1, z - 1, 2, motive.name);
                    if (level.addEntity(p)) {
                        spawned.add(p);
                        out.printf("%-14s #%d at %d %d %d", motive.name, p.entityId, x, y + 1, z);
                        i++;
                    }
                }

                break;
            default:
                throw new HarnessException("gallery kind is mobs, items, blocks or paintings, not " + kind);
        }

        for (Entity e : spawned) {
            if (frozen) {
                h.pin(e);
            }
        }

        out.printf("%d %s", spawned.size(), kind);
    }
}
