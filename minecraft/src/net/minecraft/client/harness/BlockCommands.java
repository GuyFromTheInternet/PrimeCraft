package net.minecraft.client.harness;

import com.mojang.nbt.CompoundTag;
import java.util.Locale;
import net.minecraft.client.player.LocalPlayer;
import net.minecraft.world.item.ItemInstance;
import net.minecraft.world.level.Level;
import net.minecraft.world.level.LightLayer;
import net.minecraft.world.level.levelgen.RandomLevelSource;
import net.minecraft.world.level.levelgen.structure.KonsentBuilding;
import net.minecraft.world.level.levelgen.structure.KonsentSites;
import net.minecraft.world.level.material.Material;
import net.minecraft.world.level.tile.Tile;
import net.minecraft.world.level.tile.entity.TileEntity;
import net.minecraft.world.phys.AABB;

/** Placing, inspecting and acting on blocks. */
final class BlockCommands {
    static final String[] FACES = {"down", "up", "north", "south", "west", "east"};
    private static final int MAX_FILL = 262144;

    private BlockCommands() {
    }

    /** A block face: 0-5 or down, up, north (-z), south (+z), west (-x), east (+x). */
    static int face(Args a, String s) {
        for (int i = 0; i < FACES.length; i++) {
            if (FACES[i].equalsIgnoreCase(s) || Integer.toString(i).equals(s)) {
                return i;
            }
        }

        throw a.bad("face (0-5 or down/up/north/south/west/east)", s);
    }

    static void checkHeight(int y) {
        if (y < 0 || y > 127) {
            throw new HarnessException("y must be between 0 and 127, not " + y);
        }
    }

    static void register(CommandRegistry r) {
        r.group("blocks");
        r.add("setblock", "<x> <y> <z> <block>[:data] [raw]",
            "Place a block like the game does (it reacts and its neighbours update). 'raw' writes it with no reaction, so it stays even where it could not survive.",
            (h, a, out) -> {
                boolean raw = a.flag("raw");
                int[] p = a.nextBlockPos();
                int[] b = Registries.parseBlock(a.next("block"));
                a.end();
                checkHeight(p[1]);
                Level level = h.level();
                set(level, p[0], p[1], p[2], b[0], b[1], raw);
                out.printf("%d %d %d is now %s", p[0], p[1], p[2], describeShort(level, p[0], p[1], p[2]));
                return null;
            });
        r.add("fill", "<x1> <y1> <z1> <x2> <y2> <z2> <block>[:data] [raw] [hollow]",
            "Fill a box with a block ('hollow' only does the shell; 'air' clears). 'raw' skips block reactions.", (h, a, out) -> {
                boolean raw = a.flag("raw");
                boolean hollow = a.flag("hollow");
                int[] p1 = a.nextBlockPos();
                int[] p2 = a.nextBlockPos();
                int[] b = Registries.parseBlock(a.next("block"));
                a.end();
                int x0 = Math.min(p1[0], p2[0]);
                int y0 = Math.max(0, Math.min(p1[1], p2[1]));
                int z0 = Math.min(p1[2], p2[2]);
                int x1 = Math.max(p1[0], p2[0]);
                int y1 = Math.min(127, Math.max(p1[1], p2[1]));
                int z1 = Math.max(p1[2], p2[2]);
                long volume = (long)(x1 - x0 + 1) * (y1 - y0 + 1) * (z1 - z0 + 1);
                if (volume > MAX_FILL) {
                    throw new HarnessException("That box has " + volume + " blocks; the limit is " + MAX_FILL);
                }

                Level level = h.level();
                int count = 0;
                for (int x = x0; x <= x1; x++) {
                    for (int y = y0; y <= y1; y++) {
                        for (int z = z0; z <= z1; z++) {
                            if (hollow && x != x0 && x != x1 && y != y0 && y != y1 && z != z0 && z != z1) {
                                continue;
                            }

                            if (raw) {
                                level.setTileAndDataNoUpdate(x, y, z, b[0], b[1]);
                            } else {
                                level.setTileAndData(x, y, z, b[0], b[1]);
                            }

                            count++;
                        }
                    }
                }

                if (raw) {
                    level.setTilesDirty(x0, y0, z0, x1, y1, z1);
                }

                out.printf("filled %d blocks with %s", count, Registries.blockName(b[0]) + (b[1] != 0 ? ":" + b[1] : ""));
                return null;
            });
        r.add("structure", "konsent <x> <y> <z> [rot=<0-3>] [seed=<n>] | find [<x> <z>] [regions=<n>]",
            "Build the abandoned ZhK Konsent block of flats and its site with its north-west ground-floor corner at x y z "
                + "(rot turns it clockwise), or find where the world's own generator puts the nearest one.", (h, a, out) -> {
                String what = a.next("konsent or find").toLowerCase(Locale.ROOT);
                Level level = h.level();
                if (what.equals("konsent")) {
                    int[] p = a.nextBlockPos();
                    int rot = a.optionInt("rot", 0);
                    long seed = a.optionInt("seed", 0);
                    a.end();
                    KonsentBuilding building = new KonsentBuilding(level, p[0], p[1], p[2], rot, seed);
                    int[] b = building.bounds();
                    long start = System.nanoTime();
                    building.build(b[0], b[1], b[2], b[3]);
                    level.setTilesDirty(b[0], 0, b[1], b[2], 127, b[3]);
                    out.printf("built at %d %d %d rot %d in %d ms; site %d %d .. %d %d", p[0], p[1], p[2], rot & 3,
                        (System.nanoTime() - start) / 1000000L, b[0], b[1], b[2], b[3]);
                } else if (what.equals("find")) {
                    LocalPlayer player = h.player();
                    int x = a.hasNext() && !a.peek().contains("=") ? a.nextBlockCoord(0) : (int)Math.floor(player.x);
                    int z = a.hasNext() && !a.peek().contains("=") ? a.nextBlockCoord(2) : (int)Math.floor(player.z);
                    int regions = a.optionInt("regions", 4);
                    a.end();
                    KonsentSites sites = new KonsentSites(level, new RandomLevelSource(level, level.getSeed()));
                    KonsentBuilding site = sites.nearest(x, z, regions);
                    if (site == null) {
                        out.line("none within " + regions + " regions");
                    } else {
                        out.printf("konsent at %d %d %d rot %d (centre %d %d)", site.worldX(0, 0), site.baseY(), site.worldZ(0, 0),
                            site.rotation(), site.worldX(28, 11), site.worldZ(28, 11));
                    }
                } else {
                    throw a.bad("konsent or find", what);
                }

                return null;
            });
        r.add("setdata", "<x> <y> <z> <data> [raw]", "Change only the data value (facing, colour, growth...) of a block.", (h, a, out) -> {
            boolean raw = a.flag("raw");
            int[] p = a.nextBlockPos();
            int data = a.nextInt("data");
            a.end();
            Level level = h.level();
            if (raw) {
                level.setDataNoUpdate(p[0], p[1], p[2], data);
                level.sendTileUpdated(p[0], p[1], p[2]);
            } else {
                level.setData(p[0], p[1], p[2], data);
            }

            out.printf("%d %d %d is now %s", p[0], p[1], p[2], describeShort(level, p[0], p[1], p[2]));
            return null;
        });
        r.add("block", "<x> <y> <z>", "Everything about a block: id, data, names, material, shape, light, biome and tile entity NBT.", (h, a, out) -> {
            int[] p = a.nextBlockPos();
            a.end();
            describe(h.level(), p[0], p[1], p[2], out);
            return null;
        });
        r.add("break", "<x> <y> <z>", "Break a block as the player does in survival: effects, tool wear and drops.", (h, a, out) -> {
            int[] p = a.nextBlockPos();
            a.end();
            Level level = h.level();
            h.player();
            String before = describeShort(level, p[0], p[1], p[2]);
            if (level.getTile(p[0], p[1], p[2]) == 0) {
                throw new HarnessException("There is no block at " + p[0] + " " + p[1] + " " + p[2]);
            }

            boolean changed = h.mc.gameMode.destroyBlock(p[0], p[1], p[2], 1);
            out.printf("%s %s", before, changed ? "broken" : "was not broken");
            return null;
        });
        r.add("mine", "<x> <y> <z> [face] [ticks=<n>] [max=<ticks>] | stop",
            "Dig a block over time as if holding the attack button on it, with the held tool; waits until it breaks. With ticks= it digs "
                + "only that long and then holds, so the crack shows in a screenshot; 'mine' on the same block resumes, 'mine stop' lets go.",
            (h, a, out) -> {
                if (a.accept("stop")) {
                    a.end();
                    h.stopMining();
                    return null;
                }

                final int forTicks = a.optionInt("ticks", -1);
                final int maxTicks = a.optionInt("max", 1200);
                int[] p = a.nextBlockPos();
                int face = a.hasNext() ? face(a, a.next("face")) : 1;
                a.end();
                Level level = h.level();
                h.player();
                if (level.getTile(p[0], p[1], p[2]) == 0) {
                    throw new HarnessException("There is no block at " + p[0] + " " + p[1] + " " + p[2]);
                }

                final String before = describeShort(level, p[0], p[1], p[2]);
                final long started = h.ticks;
                h.startMining(p[0], p[1], p[2], face, forTicks);
                return (hh, o) -> {
                    if (!hh.isMining()) {
                        o.printf("%s broken after %d ticks", before, hh.ticks - started);
                        return true;
                    }

                    if (hh.isMiningHeld()) {
                        o.printf("dug %s for %d ticks: %.0f%% done; holding ('mine stop' lets go)", before, hh.ticks - started, hh.mc.levelRenderer.destroyProgress * 100.0F);
                        return true;
                    }

                    if (hh.ticks - started > maxTicks) {
                        hh.stopMining();
                        o.fail(before + " was not broken within " + maxTicks + " ticks");
                        return true;
                    }

                    return false;
                };
            });
        r.add("use", "<x> <y> <z> [face]",
            "Right-click a block face with the held item: opens chests, flips levers, places the held block against that face...",
            (h, a, out) -> {
                int[] p = a.nextBlockPos();
                int face = a.hasNext() ? face(a, a.next("face")) : 1;
                a.end();
                Level level = h.level();
                LocalPlayer player = h.player();
                String before = describeShort(level, p[0], p[1], p[2]);
                ItemInstance item = player.inventory.getSelected();
                int oldCount = item != null ? item.count : 0;
                boolean used = h.mc.gameMode.useItemOn(player, level, item, p[0], p[1], p[2], face);
                if (used) {
                    player.swing();
                }

                if (item != null && item.count == 0) {
                    player.inventory.items[player.inventory.selected] = null;
                } else if (item != null && item.count != oldCount) {
                    h.mc.gameRenderer.itemInHandRenderer.itemPlaced();
                }

                out.printf("used %s on %s face %s: %s", Registries.itemName(item), before, FACES[face], used ? "something happened" : "nothing happened");
                if (h.mc.screen != null) {
                    out.line("screen opened: " + h.mc.screen.getClass().getSimpleName());
                }

                return null;
            });
        r.add("hit", "<x> <y> <z> [face]", "Left-click a block once (note blocks play, buttons... instant-break blocks break).", (h, a, out) -> {
            int[] p = a.nextBlockPos();
            int face = a.hasNext() ? face(a, a.next("face")) : 1;
            a.end();
            Level level = h.level();
            h.player().swing();
            String before = describeShort(level, p[0], p[1], p[2]);
            h.mc.gameMode.startDestroyBlock(p[0], p[1], p[2], face);
            h.mc.gameMode.stopDestroyBlock();
            out.printf("hit %s; now %s", before, describeShort(level, p[0], p[1], p[2]));
            return null;
        });
        r.add("tiletick", "<x> <y> <z> [times]", "Give a block random ticks, as the world does over time: crops grow, saplings become trees, fire spreads...", (h, a, out) -> {
            int[] p = a.nextBlockPos();
            int times = a.hasNext() ? a.nextInt("times") : 1;
            a.end();
            Level level = h.level();
            for (int i = 0; i < times; i++) {
                int id = level.getTile(p[0], p[1], p[2]);
                if (id > 0 && Tile.tiles[id] != null) {
                    Tile.tiles[id].tick(level, p[0], p[1], p[2], level.random);
                }
            }

            out.printf("%d %d %d is now %s", p[0], p[1], p[2], describeShort(level, p[0], p[1], p[2]));
            return null;
        });
        r.add("update", "<x> <y> <z>", "Tell a block one of its neighbours changed, so it re-checks itself (support, redstone power...).", (h, a, out) -> {
            int[] p = a.nextBlockPos();
            a.end();
            Level level = h.level();
            int id = level.getTile(p[0], p[1], p[2]);
            if (id > 0 && Tile.tiles[id] != null) {
                Tile.tiles[id].neighborChanged(level, p[0], p[1], p[2], 0);
            }

            out.printf("%d %d %d is now %s", p[0], p[1], p[2], describeShort(level, p[0], p[1], p[2]));
            return null;
        });
        r.add("tileentity", "<x> <y> <z> [{nbt}]",
            "Show a block entity's NBT (chest items, sign text, spawner mob, furnace...), or merge NBT into it.", (h, a, out) -> {
                int[] p = a.nextBlockPos();
                String patch = a.hasNext() ? a.next("nbt") : null;
                a.end();
                Level level = h.level();
                TileEntity te = level.getTileEntity(p[0], p[1], p[2]);
                if (te == null) {
                    throw new HarnessException("No tile entity at " + p[0] + " " + p[1] + " " + p[2]);
                }

                if (patch != null) {
                    CompoundTag tag = new CompoundTag();
                    te.save(tag);
                    Snbt.merge(tag, Snbt.parseCompound(patch));
                    te.load(tag);
                    te.setChanged();
                    level.sendTileUpdated(p[0], p[1], p[2]);
                }

                CompoundTag tag = new CompoundTag();
                te.save(tag);
                out.line(Snbt.write(tag));
                return null;
            });
        r.add("explode", "<x> <y> <z> [power] [fire]", "Set off an explosion (TNT is power 4).", (h, a, out) -> {
            boolean fire = a.flag("fire");
            double[] p = a.nextPos();
            float power = a.hasNext() ? a.nextFloat("power") : 4.0F;
            a.end();
            h.level().explode(null, p[0], p[1], p[2], power, fire);
            out.printf("explosion of power %.1f at %.2f %.2f %.2f", power, p[0], p[1], p[2]);
            return null;
        });
    }

    static void set(Level level, int x, int y, int z, int id, int data, boolean raw) {
        if (raw) {
            level.setTileAndDataRaw(x, y, z, id, data);
            level.sendTileUpdated(x, y, z);
        } else {
            level.setTileAndData(x, y, z, id, data);
        }
    }

    static String describeShort(Level level, int x, int y, int z) {
        int id = level.getTile(x, y, z);
        int data = level.getData(x, y, z);
        return Registries.blockName(id) + " (id " + id + (data != 0 ? ", data " + data : "") + ")";
    }

    static void describe(Level level, int x, int y, int z, Reply out) {
        int id = level.getTile(x, y, z);
        int data = level.getData(x, y, z);
        out.printf("block %d %d %d: %s", x, y, z, describeShort(level, x, y, z));
        Tile tile = id > 0 ? Tile.tiles[id] : null;
        if (tile != null) {
            out.printf("  name \"%s\", key %s, texture %s, class %s", tile.getName(), tile.getDescriptionId(), tile.getTextureName(), tile.getClass().getSimpleName());
            Material m = tile.material;
            out.printf(
                "  material: solid %s, liquid %s, blocks motion %s, flammable %s, replaceable %s",
                m.isSolid(),
                m.isLiquid(),
                m.blocksMotion(),
                m.isFlammable(),
                m.isReplaceable()
            );
            out.printf(
                "  render shape %d, layer %d, full cube %s, solid render %s, hardness %.2f",
                tile.getRenderShape(),
                tile.getRenderLayer(),
                tile.isCubeShaped(),
                tile.isSolidRender(),
                tile.getDestroySpeed()
            );
            AABB box = tile.getAABB(level, x, y, z);
            if (box != null) {
                out.printf("  collision box %.3f %.3f %.3f .. %.3f %.3f %.3f", box.x0, box.y0, box.z0, box.x1, box.y1, box.z1);
            } else {
                out.line("  no collision box");
            }

            out.printf("  emits light %d, absorbs light %d, random ticks %s", Tile.lightEmission[id], Tile.lightBlock[id], Tile.shouldTick[id]);
        }

        out.printf(
            "  light: block %d, sky %d, combined %d, brightness %.3f; sky visible %s",
            level.getBrightness(LightLayer.Block, x, y, z),
            level.getBrightness(LightLayer.Sky, x, y, z),
            level.getRawBrightness(x, y, z),
            level.getBrightness(x, y, z),
            level.canSeeSky(x, y, z)
        );
        out.printf("  biome %s, redstone power: direct %s, indirect %s", level.getBiomeSource().getBiome(x, z).name, level.hasDirectSignal(x, y, z), level.hasNeighborSignal(x, y, z));
        TileEntity te = level.getTileEntity(x, y, z);
        if (te != null) {
            CompoundTag tag = new CompoundTag();
            te.save(tag);
            out.line("  tile entity " + Snbt.write(tag));
        }
    }

    static String faceName(int face) {
        return face >= 0 && face < FACES.length ? FACES[face] : Integer.toString(face).toLowerCase(Locale.ROOT);
    }
}
