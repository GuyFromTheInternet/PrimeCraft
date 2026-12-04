package net.minecraft.client.harness;

import com.mojang.nbt.CompoundTag;
import com.mojang.nbt.Tag;
import java.awt.image.BufferedImage;
import java.util.Locale;
import net.minecraft.client.player.LocalPlayer;
import net.minecraft.world.entity.Entity;
import net.minecraft.world.entity.Mob;
import net.minecraft.world.item.ItemInstance;
import net.minecraft.world.level.Level;
import net.minecraft.world.level.LightLayer;
import net.minecraft.world.level.tile.entity.TileEntity;
import net.minecraft.world.phys.HitResult;

/** Checks that fail the command (and so the script) when the game is not in the expected state. */
final class AssertCommands {
    private AssertCommands() {
    }

    /** A numeric expectation such as 3, =3, >=1, <5, !=0. */
    static final class Expect {
        final String op;
        final double value;
        final String text;

        Expect(String op, double value, String text) {
            this.op = op;
            this.value = value;
            this.text = text;
        }

        static Expect parse(Args a, String s) {
            String op = "=";
            String num = s;
            for (String candidate : new String[]{">=", "<=", "!=", "==", ">", "<", "="}) {
                if (s.startsWith(candidate)) {
                    op = candidate.equals("==") ? "=" : candidate;
                    num = s.substring(candidate.length());
                    break;
                }
            }

            try {
                return new Expect(op, Double.parseDouble(num), s);
            } catch (NumberFormatException e) {
                throw a.bad("number, optionally after =, !=, <, <=, > or >=", s);
            }
        }

        boolean test(double actual) {
            switch (this.op) {
                case ">=":
                    return actual >= this.value;
                case "<=":
                    return actual <= this.value;
                case "!=":
                    return actual != this.value;
                case ">":
                    return actual > this.value;
                case "<":
                    return actual < this.value;
                default:
                    return actual == this.value;
            }
        }

        @Override
        public String toString() {
            return this.op.equals("=") ? TestHarness.f2(this.value).replaceAll("\\.00$", "") : this.text;
        }
    }

    static void register(CommandRegistry r) {
        r.group("checks");
        r.add("assert",
            "block <x> <y> <z> <block>[:data] | alive <ref> | removed <ref> | count <type|any> <n|>=n..> [radius=<r>] | "
                + "pos <ref> <x> <y> <z> [tolerance=<blocks>] | health <ref> <n|>=n..> | nbt <ref> <path> <value> | "
                + "tilenbt <x> <y> <z> <path> <value> | light <x> <y> <z> <n|>=n..> [sky|block] | screen <name|none> | "
                + "holding <item>[:data] [count] | slot <index> <item>[:data]|empty [count] | target none|entity <ref>|block <x> <y> <z> [face] | "
                + "pixel <x> <y> <#rrggbb> [tolerance=<0-255>] [image] | image <image> <reference> [tolerance=<0-255>] [max=<percent>] [diff=<name>] | "
                + "equals <a> <b>",
            "Check the game state; the command fails (and the script records a failure) when the check does not hold. "
                + "Counts take an operator: 3, >=1, <5, !=0. NBT paths look like Health, Pos[1], Items[0].id; values are SNBT. "
                + "Screens go by the names 'screen open' takes (chest, sign, video...) or by class name. Image names follow 'compare'.",
            (h, a, out) -> {
                String what = a.next("check").toLowerCase(Locale.ROOT);
                switch (what) {
                    case "block":
                        block(h, a, out);
                        break;
                    case "alive":
                    case "removed": {
                        String ref = a.next("ref");
                        a.end();
                        Entity e = findOrNull(h, ref);
                        boolean alive = e != null && !e.removed && (!(e instanceof Mob) || ((Mob)e).health > 0);
                        if (what.equals("alive") != alive) {
                            out.fail(ref + " is " + (e == null ? "not in the world" : alive ? "alive: " + TestHarness.describe(e) : "dead or removed: " + TestHarness.describe(e)));
                        } else {
                            out.line("ok: " + ref + (alive ? " is alive" : " is gone"));
                        }

                        break;
                    }
                    case "count": {
                        double radius = a.optionDouble("radius", -1.0);
                        String type = a.next("type");
                        Expect expect = Expect.parse(a, a.next("count"));
                        a.end();
                        String resolved = type.equalsIgnoreCase("any") ? null : Registries.resolveEntityType(type);
                        int n = 0;
                        for (Entity e : EntityCommands.find(h, resolved, radius)) {
                            if (e != h.mc.player && !e.removed) {
                                n++;
                            }
                        }

                        check(out, expect.test(n), type + " count is " + n + ", expected " + expect);
                        break;
                    }
                    case "pos": {
                        double tolerance = a.optionDouble("tolerance", 0.5);
                        Entity e = h.entity(a.next("ref"));
                        double[] p = a.nextPos();
                        a.end();
                        double dx = e.x - p[0];
                        double dy = e.bb.y0 - p[1];
                        double dz = e.z - p[2];
                        double distance = Math.sqrt(dx * dx + dy * dy + dz * dz);
                        check(
                            out,
                            distance <= tolerance,
                            String.format(Locale.ROOT, "%s is %.2f blocks from %.2f %.2f %.2f (tolerance %.2f)", TestHarness.describe(e), distance, p[0], p[1], p[2], tolerance)
                        );
                        break;
                    }
                    case "health": {
                        Entity e = h.entity(a.next("ref"));
                        Expect expect = Expect.parse(a, a.next("health"));
                        a.end();
                        if (!(e instanceof Mob)) {
                            throw new HarnessException(TestHarness.typeName(e) + " has no health");
                        }

                        int health = ((Mob)e).health;
                        check(out, expect.test(health), "health of " + TestHarness.describe(e) + " is " + health + ", expected " + expect);
                        break;
                    }
                    case "nbt": {
                        Entity e = h.entity(a.next("ref"));
                        String path = a.next("path");
                        String expected = a.next("value");
                        a.end();
                        CompoundTag tag = new CompoundTag();
                        e.saveWithoutId(tag);
                        nbt(out, tag, path, expected, TestHarness.describe(e));
                        break;
                    }
                    case "tilenbt": {
                        int[] p = a.nextBlockPos();
                        String path = a.next("path");
                        String expected = a.next("value");
                        a.end();
                        TileEntity te = h.level().getTileEntity(p[0], p[1], p[2]);
                        if (te == null) {
                            out.fail("no tile entity at " + p[0] + " " + p[1] + " " + p[2]);
                            break;
                        }

                        CompoundTag tag = new CompoundTag();
                        te.save(tag);
                        nbt(out, tag, path, expected, "tile entity at " + p[0] + " " + p[1] + " " + p[2]);
                        break;
                    }
                    case "light": {
                        boolean sky = a.flag("sky");
                        boolean blockOnly = a.flag("block");
                        int[] p = a.nextBlockPos();
                        Expect expect = Expect.parse(a, a.next("light"));
                        a.end();
                        Level level = h.level();
                        int light = sky
                            ? level.getBrightness(LightLayer.Sky, p[0], p[1], p[2])
                            : blockOnly ? level.getBrightness(LightLayer.Block, p[0], p[1], p[2]) : level.getRawBrightness(p[0], p[1], p[2]);
                        check(out, expect.test(light), (sky ? "sky" : blockOnly ? "block" : "combined") + " light at " + p[0] + " " + p[1] + " " + p[2] + " is " + light + ", expected " + expect);
                        break;
                    }
                    case "screen": {
                        String expected = a.next("screen");
                        a.end();
                        check(out, GuiCommands.isScreen(h.mc.screen, expected), "screen is " + GuiCommands.describeScreen(h.mc.screen) + ", expected " + expected);
                        break;
                    }
                    case "holding": {
                        String spec = a.next("item");
                        Integer count = a.hasNext() ? a.nextInt("count") : null;
                        a.end();
                        LocalPlayer p = h.player();
                        stack(out, p.inventory.getSelected(), spec, count, "the held item");
                        break;
                    }
                    case "slot": {
                        int slot = a.nextInt("slot");
                        String spec = a.next("item");
                        Integer count = a.hasNext() ? a.nextInt("count") : null;
                        a.end();
                        LocalPlayer p = h.player();
                        if (slot < 0 || slot >= p.inventory.items.length) {
                            throw new HarnessException("Inventory slots are 0-" + (p.inventory.items.length - 1));
                        }

                        stack(out, p.inventory.items[slot], spec, count, "inventory slot " + slot);
                        break;
                    }
                    case "target":
                        target(h, a, out);
                        break;
                    case "pixel": {
                        int tolerance = a.optionInt("tolerance", 8);
                        int x = a.nextInt("x");
                        int y = a.nextInt("y");
                        String colour = a.next("colour");
                        BufferedImage image = CaptureCommands.image(h, a.hasNext() ? a.next("image") : "@last");
                        a.end();
                        int want = parseColour(a, colour);
                        int got = CaptureCommands.pixel(image, x, y);
                        int delta = Math.max(
                            Math.abs((want >> 16 & 0xFF) - (got >> 16 & 0xFF)), Math.max(Math.abs((want >> 8 & 0xFF) - (got >> 8 & 0xFF)), Math.abs((want & 0xFF) - (got & 0xFF)))
                        );
                        check(out, delta <= tolerance, String.format(Locale.ROOT, "pixel %d %d is #%06X, expected #%06X (difference %d, tolerance %d)", x, y, got, want, delta, tolerance));
                        break;
                    }
                    case "image": {
                        int tolerance = a.optionInt("tolerance", 8);
                        double max = a.optionDouble("max", 0.5);
                        String diffName = a.option("diff");
                        BufferedImage first = CaptureCommands.image(h, a.next("image"));
                        BufferedImage second = CaptureCommands.image(h, a.next("reference"));
                        a.end();
                        Images.Difference d = Images.compare(first, second, tolerance);
                        CaptureCommands.reportDifference(h, d, diffName, out);
                        check(out, d.percent() <= max, String.format(Locale.ROOT, "%.3f%% of pixels differ, expected at most %.3f%%", d.percent(), max));
                        break;
                    }
                    case "equals": {
                        String first = a.next("a");
                        String second = a.next("b");
                        a.end();
                        if (first.equals(second)) {
                            out.line("ok: '" + first + "' equals '" + second + "'");
                        } else {
                            out.fail("'" + first + "' is not '" + second + "'");
                        }

                        break;
                    }
                    default:
                        throw a.bad("check", what);
                }

                return null;
            });
    }

    private static void check(Reply out, boolean ok, String message) {
        if (ok) {
            out.line("ok: " + message.replaceFirst(", expected .*$", ""));
        } else {
            out.fail(message);
        }
    }

    private static Entity findOrNull(TestHarness h, String ref) {
        try {
            return h.entity(ref);
        } catch (HarnessException e) {
            return null;
        }
    }

    private static void block(TestHarness h, Args a, Reply out) {
        int[] p = a.nextBlockPos();
        String spec = a.next("block");
        a.end();
        Level level = h.level();
        int[] want = Registries.parseBlock(spec);
        boolean checkData = spec.lastIndexOf(':') > 0;
        int id = level.getTile(p[0], p[1], p[2]);
        int data = level.getData(p[0], p[1], p[2]);
        boolean ok = id == want[0] && (!checkData || data == want[1]);
        check(
            out,
            ok,
            p[0] + " " + p[1] + " " + p[2] + " is " + BlockCommands.describeShort(level, p[0], p[1], p[2]) + ", expected "
                + Registries.blockName(want[0]) + (checkData ? ":" + want[1] : "")
        );
    }

    private static void nbt(Reply out, CompoundTag tag, String path, String expected, String what) {
        Tag actual = Snbt.path(tag, path);
        if (actual == null) {
            out.fail(what + " has no " + path + "; its NBT is " + Snbt.write(tag));
        } else {
            check(out, Snbt.matches(actual, expected), path + " of " + what + " is " + Snbt.write(actual) + ", expected " + expected);
        }
    }

    private static void stack(Reply out, ItemInstance actual, String spec, Integer count, String what) {
        if (spec.equalsIgnoreCase("empty") || spec.equalsIgnoreCase("none") || spec.equalsIgnoreCase("air")) {
            check(out, actual == null, what + " is " + Registries.itemName(actual) + ", expected empty");
            return;
        }

        ItemInstance want = Registries.parseItem(spec, 1);
        boolean checkData = spec.lastIndexOf(':') > 0;
        boolean ok = actual != null
            && actual.id == want.id
            && (!checkData || actual.getAuxValue() == want.getAuxValue())
            && (count == null || actual.count == count);
        check(
            out,
            ok,
            what + " is " + Registries.itemName(actual) + ", expected " + Registries.itemName(want).replaceAll(" x1 ", count != null ? " x" + count + " " : " ")
        );
    }

    private static void target(TestHarness h, Args a, Reply out) {
        String kind = a.next("none, entity or block").toLowerCase(Locale.ROOT);
        h.level();
        h.mc.gameRenderer.pick(1.0F);
        HitResult hit = h.mc.hitResult;
        switch (kind) {
            case "none":
                a.end();
                check(out, hit == null, "the crosshair is on " + describe(h, hit) + ", expected nothing");
                break;
            case "entity": {
                Entity e = h.entity(a.next("ref"));
                a.end();
                boolean ok = hit != null && hit.type == HitResult.Type.ENTITY && hit.entity == e;
                check(out, ok, "the crosshair is on " + describe(h, hit) + ", expected " + TestHarness.describe(e));
                break;
            }
            case "block": {
                int[] p = a.nextBlockPos();
                Integer face = a.hasNext() ? BlockCommands.face(a, a.next("face")) : null;
                a.end();
                boolean ok = hit != null
                    && hit.type == HitResult.Type.TILE
                    && hit.x == p[0]
                    && hit.y == p[1]
                    && hit.z == p[2]
                    && (face == null || hit.f == face);
                check(
                    out,
                    ok,
                    "the crosshair is on " + describe(h, hit) + ", expected block " + p[0] + " " + p[1] + " " + p[2]
                        + (face != null ? " face " + BlockCommands.faceName(face) : "")
                );
                break;
            }
            default:
                throw a.bad("target kind (none, entity or block)", kind);
        }
    }

    private static String describe(TestHarness h, HitResult hit) {
        if (hit == null) {
            return "nothing";
        } else if (hit.type == HitResult.Type.ENTITY) {
            return TestHarness.describe(hit.entity);
        } else {
            return "block " + hit.x + " " + hit.y + " " + hit.z + " (" + BlockCommands.describeShort(h.level(), hit.x, hit.y, hit.z) + ") face "
                + BlockCommands.faceName(hit.f);
        }
    }

    static int parseColour(Args a, String s) {
        String hex = s.startsWith("#") ? s.substring(1) : s.toLowerCase(Locale.ROOT).startsWith("0x") ? s.substring(2) : s;
        if (hex.length() != 6) {
            throw a.bad("colour as #rrggbb", s);
        }

        try {
            return Integer.parseInt(hex, 16);
        } catch (NumberFormatException e) {
            throw a.bad("colour as #rrggbb", s);
        }
    }
}
