import java.lang.reflect.Field;
import java.lang.reflect.Method;
import java.util.ArrayList;
import java.util.HashMap;
import java.util.IdentityHashMap;
import java.util.List;
import java.util.Map;
import java.util.Random;
import net.minecraft.client.renderer.texture.FlippedIcon;
import net.minecraft.client.renderer.texture.Icon;
import net.minecraft.client.renderer.texture.IconRegister;
import net.minecraft.world.entity.Entity;
import net.minecraft.world.entity.player.Player;
import net.minecraft.world.item.Item;
import net.minecraft.world.item.ItemInstance;
import net.minecraft.world.level.Level;
import net.minecraft.world.level.LevelListener;
import net.minecraft.world.level.LightLayer;
import net.minecraft.world.level.chunk.ChunkSource;
import net.minecraft.world.level.chunk.EmptyLevelChunk;
import net.minecraft.world.level.chunk.LevelChunk;
import net.minecraft.world.level.dimension.Dimension;
import net.minecraft.world.level.material.Material;
import net.minecraft.world.level.material.MaterialTint;
import net.minecraft.world.level.storage.MemoryLevelStorage;
import net.minecraft.world.level.tile.Tile;
import net.minecraft.world.level.tile.entity.TileEntity;
import net.minecraft.world.phys.AABB;
import net.minecraft.world.phys.HitResult;
import net.minecraft.world.phys.Vec3;

/**
 * Prints reference data from the Java game's classes for pc-world's parity tests (crates/world/tests/).
 *
 *   JAVA="C:/Program Files/Java/jdk-25/bin/java.exe"
 *   CP=D:/Downoloads/MinecraftMod/minecraft/bin
 *   "$JAVA" -cp $CP tools/java-ref/WorldRef.java registry | gzip -9n > crates/world/tests/data/world_registry.txt.gz.new
 *   "$JAVA" -cp $CP tools/java-ref/WorldRef.java level | gzip -9n > crates/world/tests/data/world_level.txt.gz.new
 *
 * (then rename each .new file over the old one). Stats print a stack trace on stderr while they look for the
 * achievement list, which is not on this class path; it is caught and does not matter here.
 *
 * Keep this file ASCII. Each line is "<key> <values...>". Floats are raw bits in hex; doubles are Java's shortest
 * decimal, which reads back exactly. Icons are their texture names, with "~u", "~v" or "~uv" when mirrored,
 * "<missing>" for the missing icon and "null" for none. A value a Java call threw on is "ERR:<exception>"; the tests
 * skip those.
 *
 * Nothing here starts the game, a window or LWJGL. A Level runs headless on an in-memory chunk source (RefLevel):
 * a chunk that is not in the map reads as EmptyLevelChunk, as pc-world's Level treats a chunk that is not loaded.
 * Light updates only queue in a Level until updateLights() runs, which this never calls, so the light left in the
 * chunks is what the chunk code wrote itself. RefLevel logs every updateLight request instead.
 */
public class WorldRef {
    static final StringBuilder out = new StringBuilder();

    // ---- Formatting --------------------------------------------------------------------------------------------

    static String f(float v) {
        return Integer.toHexString(Float.floatToRawIntBits(v));
    }

    /** Java's shortest decimal that reads back as the same double (JDK 19 and later), which Rust parses exactly. */
    static String d(double v) {
        return Double.toString(v);
    }

    static String b(boolean v) {
        return v ? "1" : "0";
    }

    static String aabb(AABB a) {
        return a == null ? "none" : d(a.x0) + " " + d(a.y0) + " " + d(a.z0) + " " + d(a.x1) + " " + d(a.y1) + " " + d(a.z1);
    }

    static String hit(HitResult h) {
        if (h == null) {
            return "none";
        }
        return h.x + " " + h.y + " " + h.z + " " + h.f + " " + d(h.pos.x) + " " + d(h.pos.y) + " " + d(h.pos.z);
    }

    static Field iconInner;
    static Field iconFlipU;
    static Field iconFlipV;

    static String icon(Icon icon) {
        if (icon == null) {
            return "null";
        }
        boolean u = false;
        boolean v = false;
        try {
            while (icon instanceof FlippedIcon) {
                u ^= iconFlipU.getBoolean(icon);
                v ^= iconFlipV.getBoolean(icon);
                icon = (Icon) iconInner.get(icon);
            }
        } catch (ReflectiveOperationException e) {
            throw new RuntimeException(e);
        }
        String name = icon.getName();
        if (u || v) {
            name += "~" + (u ? "u" : "") + (v ? "v" : "");
        }
        return name;
    }

    static String str(String s) {
        return s == null ? "null" : s;
    }

    /** What a call threw, as "ERR:<class>", so one failing call does not stop the dump. */
    interface Call {
        String run() throws Exception;
    }

    static String call(Call c) {
        try {
            return c.run();
        } catch (Throwable t) {
            return "ERR:" + t.getClass().getSimpleName();
        }
    }

    // ---- Icons -------------------------------------------------------------------------------------------------

    static class NamedIcon implements Icon {
        final String name;

        NamedIcon(String name) {
            this.name = name;
        }

        public String getName() {
            return this.name;
        }

        public int getWidth() {
            return 16;
        }

        public int getHeight() {
            return 16;
        }

        public float getU0() {
            return 0.0F;
        }

        public float getU1() {
            return 1.0F;
        }

        public float getV0() {
            return 0.0F;
        }

        public float getV1() {
            return 1.0F;
        }

        public float getU(double offset) {
            return (float) (offset / 16.0);
        }

        public float getV(double offset) {
            return (float) (offset / 16.0);
        }
    }

    static class NameRegister implements IconRegister {
        final Map<String, Icon> icons = new HashMap<>();
        final Icon missing = new NamedIcon("<missing>");

        public Icon registerIcon(String name) {
            return this.icons.computeIfAbsent(name, NamedIcon::new);
        }

        public Icon getMissingIcon() {
            return this.missing;
        }
    }

    // ---- A headless level --------------------------------------------------------------------------------------

    static class MapSource implements ChunkSource {
        Level level;
        final Map<Long, LevelChunk> chunks = new HashMap<>();

        static long key(int x, int z) {
            return ((long) x << 32) ^ (z & 0xFFFFFFFFL);
        }

        public boolean hasChunk(int x, int z) {
            return this.chunks.containsKey(key(x, z));
        }

        public LevelChunk getChunk(int x, int z) {
            LevelChunk c = this.chunks.get(key(x, z));
            return c != null ? c : new EmptyLevelChunk(this.level, new byte[32768], x, z);
        }

        public LevelChunk create(int x, int z) {
            return this.getChunk(x, z);
        }

        public void postProcess(ChunkSource parent, int x, int z) {
        }

        public boolean save(boolean force, util.ProgressListener listener) {
            return true;
        }

        public boolean tick() {
            return false;
        }

        public boolean shouldSave() {
            return false;
        }

        public String gatherStats() {
            return "WorldRef";
        }
    }

    /** The source the next RefLevel takes: Level's constructor asks for it before RefLevel's fields are set. */
    static MapSource nextSource;

    static class RefLevel extends Level {
        MapSource source;
        boolean logLight = false;

        RefLevel(long seed) {
            super(new MemoryLevelStorage(), "ref", Dimension.getNew(0), seed);
        }

        protected ChunkSource createChunkSource() {
            this.source = nextSource;
            this.source.level = this;
            return this.source;
        }

        public void updateLight(LightLayer layer, int x0, int y0, int z0, int x1, int y1, int z1, boolean join) {
            if (this.logLight) {
                out.append("ev light ").append(layer == LightLayer.Sky ? "sky" : "block").append(' ')
                    .append(x0).append(' ').append(y0).append(' ').append(z0).append(' ')
                    .append(x1).append(' ').append(y1).append(' ').append(z1).append('\n');
            }
            super.updateLight(layer, x0, y0, z0, x1, y1, z1, join);
        }

        void put(LevelChunk chunk) {
            this.source.chunks.put(MapSource.key(chunk.x, chunk.z), chunk);
        }
    }

    static RefLevel newLevel(long seed) {
        nextSource = new MapSource();
        return new RefLevel(seed);
    }

    // ---- Shapes ------------------------------------------------------------------------------------------------

    /** Each tile's shape as its constructor left it. Java kept a tile's last shape; pc-world returns shapes. */
    static final double[][] shapes = new double[256][];

    static void saveShapes() {
        for (Tile t : Tile.tiles) {
            if (t != null) {
                shapes[t.id] = new double[]{t.xx0, t.yy0, t.zz0, t.xx1, t.yy1, t.zz1};
            }
        }
    }

    static void restoreShape(Tile t) {
        double[] s = shapes[t.id];
        t.xx0 = s[0];
        t.yy0 = s[1];
        t.zz0 = s[2];
        t.xx1 = s[3];
        t.yy1 = s[4];
        t.zz1 = s[5];
    }

    static String shape(Tile t) {
        return d(t.xx0) + " " + d(t.yy0) + " " + d(t.zz0) + " " + d(t.xx1) + " " + d(t.yy1) + " " + d(t.zz1);
    }

    // ---- Main --------------------------------------------------------------------------------------------------

    public static void main(String[] args) throws Exception {
        iconInner = FlippedIcon.class.getDeclaredField("icon");
        iconFlipU = FlippedIcon.class.getDeclaredField("flipU");
        iconFlipV = FlippedIcon.class.getDeclaredField("flipV");
        iconInner.setAccessible(true);
        iconFlipU.setAccessible(true);
        iconFlipV.setAccessible(true);

        // Class loading prints counts of achievements and recipes; keep them out of the data.
        java.io.PrintStream stdout = System.out;
        System.setOut(new java.io.PrintStream(java.io.OutputStream.nullOutputStream()));
        Tile.tiles[1].getClass();
        Item.items[256].getClass();
        System.setOut(stdout);
        saveShapes();
        NameRegister register = new NameRegister();
        Tile.registerAllIcons(register);
        Item.registerAllIcons(register);

        String mode = args.length > 0 ? args[0] : "registry";
        if (mode.equals("registry")) {
            registry();
        } else if (mode.equals("level")) {
            level();
        } else {
            throw new IllegalArgumentException("mode: registry or level");
        }
        System.out.print(out);
    }

    // ---- Registry: materials, tiles, items ---------------------------------------------------------------------

    static final IdentityHashMap<Material, String> materialNames = new IdentityHashMap<>();

    static void registry() throws Exception {
        Field tintField = null;
        for (Field fl : Material.class.getDeclaredFields()) {
            if (fl.getType() == MaterialTint.class) {
                tintField = fl;
                tintField.setAccessible(true);
            }
        }
        for (Field fl : Material.class.getFields()) {
            if (java.lang.reflect.Modifier.isStatic(fl.getModifiers()) && fl.getType() == Material.class) {
                Material m = (Material) fl.get(null);
                materialNames.put(m, fl.getName());
                MaterialTint tint = (MaterialTint) tintField.get(m);
                out.append("material ").append(fl.getName()).append(' ').append(b(m.isLiquid())).append(' ')
                    .append(b(m.isSolid())).append(' ').append(b(m.blocksLight())).append(' ')
                    .append(b(m.blocksMotion())).append(' ').append(b(m.isFlammable())).append(' ')
                    .append(b(m.isReplaceable())).append(' ').append(b(m.isSolidBlocking())).append(' ')
                    .append(b(m.isAlwaysDestroyable())).append(' ').append(m.getPistonReaction()).append(' ')
                    .append(tint.id).append(' ').append(tint.rgb).append('\n');
            }
        }

        Method spawnAux = Tile.class.getDeclaredMethod("getSpawnResourcesAuxValue", int.class);
        spawnAux.setAccessible(true);
        Field destroySpeed = Tile.class.getDeclaredField("destroySpeed");
        Field explosionResistance = Tile.class.getDeclaredField("explosionResistance");
        Field minedStat = Tile.class.getDeclaredField("minedStat");
        Field textureName = Tile.class.getDeclaredField("textureName");
        destroySpeed.setAccessible(true);
        explosionResistance.setAccessible(true);
        minedStat.setAccessible(true);
        textureName.setAccessible(true);

        for (Tile t : Tile.tiles) {
            if (t == null) {
                continue;
            }
            String p = "tile " + t.id + " ";
            int id = t.id;
            out.append(p).append("class ").append(t.getClass().getSimpleName()).append('\n');
            out.append(p).append("desc ").append(str(t.getDescriptionId())).append('\n');
            out.append(p).append("texname ").append(str((String) textureName.get(t))).append('\n');
            out.append(p).append("material ").append(materialNames.get(t.material)).append('\n');
            out.append(p).append("num ").append(f(destroySpeed.getFloat(t))).append(' ')
                .append(f(explosionResistance.getFloat(t))).append(' ').append(f(t.gravity)).append(' ')
                .append(f(t.friction)).append(' ').append(f(t.getDestroySpeed())).append(' ')
                .append(f(t.getExplosionResistance(null))).append('\n');
            Tile.SoundType s = t.soundType;
            out.append(p).append("sound ").append(s.name).append(' ').append(f(s.getVolume())).append(' ')
                .append(f(s.getPitch())).append(' ').append(s.getBreakSound()).append(' ').append(s.getStepSound())
                .append('\n');
            out.append(p).append("arrays ").append(b(Tile.shouldTick[id])).append(' ').append(b(Tile.solid[id]))
                .append(' ').append(b(Tile.isEntityTile[id])).append(' ').append(Tile.lightBlock[id]).append(' ')
                .append(b(Tile.transculent[id])).append(' ').append(Tile.lightEmission[id]).append(' ')
                .append(b(Tile.facedLight[id])).append(' ').append(b(Tile.sendTileData[id])).append('\n');
            out.append(p).append("props ").append(b(minedStat.getBoolean(t))).append(' ').append(b(t.isCubeShaped()))
                .append(' ').append(t.getRenderShape()).append(' ').append(b(t.isSolidRender())).append(' ')
                .append(t.getRenderLayer()).append(' ').append(b(t.mayPick())).append(' ').append(t.getTickDelay())
                .append(' ').append(t.getPistonReaction()).append(' ').append(b(t.isSignalSource())).append(' ')
                .append(b(t.hasMinedStat())).append('\n');

            restoreShape(t);
            out.append(p).append("shape ").append(shape(t)).append('\n');
            t.updateDefaultShape();
            out.append(p).append("defshape ").append(shape(t)).append('\n');
            restoreShape(t);

            out.append(p).append("tex1");
            for (int face = 0; face < 6; face++) {
                final int fc = face;
                out.append(' ').append(call(() -> icon(t.getTexture(fc))));
            }
            out.append('\n');
            for (int face = 0; face < 6; face++) {
                out.append(p).append("tex ").append(face);
                for (int data = 0; data < 16; data++) {
                    final int fc = face;
                    final int dt = data;
                    out.append(' ').append(call(() -> icon(t.getTexture(fc, dt))));
                }
                out.append('\n');
            }
            out.append(p).append("color");
            for (int data = 0; data < 16; data++) {
                final int dt = data;
                out.append(' ').append(call(() -> String.valueOf(t.getColor(dt))));
            }
            out.append('\n');
            out.append(p).append("pick");
            for (int liquid = 0; liquid < 2; liquid++) {
                for (int data = 0; data < 16; data++) {
                    out.append(' ').append(b(t.mayPick(data, liquid == 1)));
                }
            }
            out.append('\n');
            out.append(p).append("spawnaux");
            for (int data = 0; data < 16; data++) {
                final int dt = data;
                out.append(' ').append(call(() -> String.valueOf(spawnAux.invoke(t, dt))));
            }
            out.append('\n');
            out.append(p).append("itemglow");
            for (int face = 0; face < 6; face++) {
                for (int data = 0; data < 16; data++) {
                    final int fc = face;
                    final int dt = data;
                    out.append(' ').append(call(() -> String.valueOf(t.getItemGlow(fc, dt))));
                }
            }
            out.append('\n');
            // Drops: spawnResources draws the count first, then the kind of each item, from one random.
            out.append(p).append("drop");
            for (int data = 0; data < 16; data++) {
                for (int seed = 0; seed < 4; seed++) {
                    final int dt = data;
                    final long sd = 1000L * data + seed;
                    out.append(' ').append(call(() -> {
                        Random r = new Random(sd);
                        int count = t.getResourceCount(r);
                        int res = t.getResource(dt, r);
                        return count + ":" + res;
                    }));
                }
            }
            out.append('\n');
        }

        lone();
        items();
    }

    /** Each tile with each data alone in a loaded chunk, with air round it: what it answers there. */
    static void lone() {
        RefLevel level = newLevel(42L);
        level.put(new LevelChunk(level, new byte[32768], 0, 0));
        int x = 8;
        int y = 64;
        int z = 8;
        int[][] nb = {{0, -1, 0}, {0, 1, 0}, {0, 0, -1}, {0, 0, 1}, {-1, 0, 0}, {1, 0, 0}};
        for (Tile t : Tile.tiles) {
            if (t == null) {
                continue;
            }
            for (int data = 0; data < 16; data++) {
                level.setTileAndDataRaw(x, y, z, t.id, data);
                String p = "lone " + t.id + " " + data + " ";
                restoreShape(t);
                String sh = call(() -> {
                    t.updateShape(level, x, y, z);
                    return shape(t);
                });
                out.append(p).append("shape ").append(sh).append('\n');
                restoreShape(t);
                out.append(p).append("aabb ").append(call(() -> {
                    t.updateShape(level, x, y, z);
                    return aabb(t.getAABB(level, x, y, z));
                })).append('\n');
                restoreShape(t);
                out.append(p).append("tileaabb ").append(call(() -> {
                    t.updateShape(level, x, y, z);
                    return aabb(t.getTileAABB(level, x, y, z));
                })).append('\n');
                out.append(p).append("side");
                for (int face = 0; face < 6; face++) {
                    final int fc = face;
                    out.append(' ').append(call(() -> b(t.hasSolidSide(level, x, y, z, fc))));
                }
                out.append('\n');
                out.append(p).append("texat");
                for (int face = 0; face < 6; face++) {
                    final int fc = face;
                    out.append(' ').append(call(() -> icon(t.getTexture(level, x, y, z, fc))));
                }
                out.append('\n');
                out.append(p).append("render");
                for (int face = 0; face < 6; face++) {
                    final int fc = face;
                    restoreShape(t);
                    out.append(' ').append(call(() -> {
                        t.updateShape(level, x, y, z);
                        return b(t.shouldRenderFace(level, x + nb[fc][0], y + nb[fc][1], z + nb[fc][2], fc));
                    }));
                }
                out.append('\n');
                double[][] rays = {
                    {x + 0.5, y + 1.5, z + 0.5, x + 0.5, y - 0.5, z + 0.5},
                    {x - 0.5, y + 0.3, z + 0.6, x + 1.5, y + 0.3, z + 0.6},
                    {x + 0.4, y + 0.6, z + 1.5, x + 0.4, y + 0.6, z - 0.5},
                    {x + 0.9, y + 0.05, z - 0.5, x + 0.1, y + 0.95, z + 1.5},
                };
                for (int i = 0; i < rays.length; i++) {
                    final double[] ry = rays[i];
                    restoreShape(t);
                    out.append(p).append("clip ").append(i).append(' ').append(call(() -> hit(t.clip(level, x, y, z,
                        Vec3.newTemp(ry[0], ry[1], ry[2]), Vec3.newTemp(ry[3], ry[4], ry[5]))))).append('\n');
                }
                restoreShape(t);
                level.setTileAndDataRaw(x, y, z, 0, 0);
            }
        }
    }

    static void items() throws Exception {
        Field maxDamage = Item.class.getDeclaredField("maxDamage");
        Field handEquipped = Item.class.getDeclaredField("handEquipped");
        maxDamage.setAccessible(true);
        handEquipped.setAccessible(true);
        for (Item it : Item.items) {
            if (it == null) {
                continue;
            }
            String p = "item " + it.id + " ";
            out.append(p).append("class ").append(it.getClass().getSimpleName()).append('\n');
            Item rem = it.getCraftingRemainingItem();
            out.append(p).append("props ").append(it.getMaxStackSize()).append(' ').append(maxDamage.getInt(it))
                .append(' ').append(b(handEquipped.getBoolean(it))).append(' ').append(b(it.isStackedByData()))
                .append(' ').append(rem == null ? -1 : rem.id).append(' ').append(str(it.getTextureName()))
                .append(' ').append(str(it.getDescriptionId())).append('\n');
            out.append(p).append("flags ").append(b(it.hasBlockIcon())).append(' ').append(b(it.isHandEquipped()))
                .append(' ').append(b(it.isMirroredArt())).append(' ').append(b(it.canBeDepleted())).append(' ')
                .append(b(it.hasCraftingRemainingItem())).append(' ').append(call(() -> String.valueOf(it.getAttackDamage(null))))
                .append('\n');
            out.append(p).append("icon");
            for (int aux = 0; aux < 16; aux++) {
                final int a = aux;
                out.append(' ').append(call(() -> icon(it.getIcon(a))));
            }
            out.append('\n');
            out.append(p).append("descfor");
            for (int aux = 0; aux < 16; aux++) {
                final int a = aux;
                out.append(' ').append(call(() -> str(it.getDescriptionId(new ItemInstance(it.id, 1, a)))));
            }
            out.append('\n');
            out.append(p).append("leveldata");
            for (int aux = 0; aux < 16; aux++) {
                final int a = aux;
                out.append(' ').append(call(() -> String.valueOf(it.getLevelDataForAuxValue(a))));
            }
            out.append('\n');
            out.append(p).append("color");
            for (int data = 0; data < 16; data++) {
                final int dt = data;
                out.append(' ').append(call(() -> String.valueOf(it.getColor(dt))));
            }
            out.append('\n');
            out.append(p).append("speed");
            for (Tile t : Tile.tiles) {
                if (t != null) {
                    float sp = it.getDestroySpeed(new ItemInstance(it.id, 1, 0), t);
                    if (sp != 1.0F) {
                        out.append(' ').append(t.id).append(':').append(f(sp));
                    }
                }
            }
            out.append('\n');
            out.append(p).append("special");
            for (Tile t : Tile.tiles) {
                if (t != null && it.canDestroySpecial(t)) {
                    out.append(' ').append(t.id);
                }
            }
            out.append('\n');
        }
    }

    // ---- Level: a hand-built world, then edits, logged -------------------------------------------------------------

    /**
     * The terrain of chunk (cx, cz), in b1.7.3's flat layout (x << 11 | z << 7 | y). The Rust test builds the same
     * blocks from the same random; the block hashes printed below check that it did. Its blocks block light by 0
     * (air, glass), 1 (web), 3 (ice) and all of it (stone, dirt, grass, glowstone), and none of them reacts to a
     * neighbour's change (water and leaves would, and that is WP05's).
     */
    static byte[] terrain(int cx, int cz) {
        Random r = new Random(20261207L + cx * 341873128712L + cz * 132897987541L);
        byte[] blocks = new byte[32768];
        for (int x = 0; x < 16; x++) {
            for (int z = 0; z < 16; z++) {
                int h = r.nextInt(50) == 0 ? 0 : 30 + r.nextInt(60);
                for (int y = 0; y < h; y++) {
                    int roll = r.nextInt(100);
                    int t;
                    if (roll < 5) {
                        t = 0;
                    } else if (roll < 7) {
                        t = 20;
                    } else if (roll < 9) {
                        t = 30;
                    } else if (roll < 11) {
                        t = 79;
                    } else if (roll < 13) {
                        t = 89;
                    } else if (y >= h - 1) {
                        t = 2;
                    } else if (y >= h - 4) {
                        t = 3;
                    } else {
                        t = 1;
                    }
                    blocks[x << 11 | z << 7 | y] = (byte) t;
                }
                if (r.nextInt(8) == 0) {
                    int y = h + 3 + r.nextInt(20);
                    int[] kinds = {1, 30, 20, 79, 89};
                    blocks[x << 11 | z << 7 | Math.min(y, 127)] = (byte) kinds[r.nextInt(kinds.length)];
                }
                if (x == 5 && z == 9) {
                    blocks[x << 11 | z << 7 | 127] = 1;
                }
            }
        }
        return blocks;
    }

    static void chunkState(RefLevel level, String tag) {
        for (int cx = -1; cx <= 1; cx++) {
            for (int cz = -1; cz <= 1; cz++) {
                chunkLine(level.source.chunks.get(MapSource.key(cx, cz)), tag);
            }
        }
    }

    static void chunkLine(LevelChunk c, String tag) {
        out.append("chunk ").append(tag).append(' ').append(c.x).append(' ').append(c.z).append(' ')
            .append(c.minHeight).append(' ').append(java.util.Arrays.hashCode(c.blocks)).append(' ')
            .append(java.util.Arrays.hashCode(c.data.data)).append(' ')
            .append(java.util.Arrays.hashCode(c.skyLight.data)).append(' ')
            .append(java.util.Arrays.hashCode(c.blockLight.data)).append(" h");
        for (int i = 0; i < 256; i++) {
            out.append(' ').append(c.heightmap[i] & 255);
        }
        out.append('\n');
    }

    static void queries(RefLevel level, String tag, long seed) {
        Random r = new Random(seed);
        for (int i = 0; i < 300; i++) {
            int x = r.nextInt(64) - 32;
            int y = r.nextInt(134) - 3;
            int z = r.nextInt(64) - 32;
            out.append("q ").append(tag).append(' ').append(x).append(' ').append(y).append(' ').append(z).append(' ')
                .append(level.getTile(x, y, z)).append(' ').append(level.getData(x, y, z)).append(' ')
                .append(level.getRawBrightness(x, y, z)).append(' ').append(b(level.isSkyLit(x, y, z))).append(' ')
                .append(b(level.canSeeSky(x, y, z))).append(' ').append(level.getHeightmap(x, z)).append(' ')
                .append(level.getTopSolidBlock(x, z)).append(' ').append(level.getBrightness(LightLayer.Sky, x, y, z))
                .append(' ').append(level.getBrightness(LightLayer.Block, x, y, z)).append(' ')
                .append(level.getLightColor(x, y, z, 0)).append(' ').append(level.getLightColor(x, y, z, 7)).append(' ')
                .append(f(level.getBrightness(x, y, z))).append(' ').append(level.getUndarkenedRawBrightness(x, y, z))
                .append('\n');
        }
        for (int i = 0; i < 150; i++) {
            double x0 = r.nextDouble() * 50.0 - 25.0;
            double y0 = r.nextDouble() * 120.0;
            double z0 = r.nextDouble() * 50.0 - 25.0;
            AABB box = AABB.newTemp(x0, y0, z0, x0 + r.nextDouble() * 3.0, y0 + r.nextDouble() * 3.0,
                z0 + r.nextDouble() * 3.0);
            List<AABB> cubes = level.getCubes(null, box);
            out.append("cubes ").append(tag).append(' ').append(aabb(box)).append(" n ").append(cubes.size());
            for (AABB c : cubes) {
                out.append(" | ").append(aabb(c));
            }
            out.append('\n');
        }
        for (int i = 0; i < 300; i++) {
            double ax = r.nextDouble() * 40.0 - 20.0;
            double ay = r.nextDouble() * 130.0;
            double az = r.nextDouble() * 40.0 - 20.0;
            double bx = ax + r.nextGaussian() * 30.0;
            double by = ay + r.nextGaussian() * 30.0;
            double bz = az + r.nextGaussian() * 30.0;
            boolean liquid = r.nextBoolean();
            boolean solidOnly = r.nextInt(4) == 0;
            HitResult h = level.clip(Vec3.newTemp(ax, ay, az), Vec3.newTemp(bx, by, bz), liquid, solidOnly);
            out.append("ray ").append(tag).append(' ').append(d(ax)).append(' ').append(d(ay)).append(' ')
                .append(d(az)).append(' ').append(d(bx)).append(' ').append(d(by)).append(' ').append(d(bz))
                .append(' ').append(b(liquid)).append(' ').append(b(solidOnly)).append(' ').append(hit(h))
                .append('\n');
        }
    }

    static class LogListener implements LevelListener {
        public void tileChanged(int x, int y, int z) {
            out.append("ev tileChanged ").append(x).append(' ').append(y).append(' ').append(z).append('\n');
        }

        public void setTilesDirty(int x0, int y0, int z0, int x1, int y1, int z1) {
            out.append("ev setTilesDirty ").append(x0).append(' ').append(y0).append(' ').append(z0).append(' ')
                .append(x1).append(' ').append(y1).append(' ').append(z1).append('\n');
        }

        public void playSound(String name, double x, double y, double z, float volume, float pitch) {
            out.append("ev playSound ").append(name).append(' ').append(d(x)).append(' ').append(d(y)).append(' ')
                .append(d(z)).append(' ').append(f(volume)).append(' ').append(f(pitch)).append('\n');
        }

        public void addParticle(String name, double x, double y, double z, double xa, double ya, double za) {
            out.append("ev addParticle ").append(name).append(' ').append(d(x)).append(' ').append(d(y)).append(' ')
                .append(d(z)).append(' ').append(d(xa)).append(' ').append(d(ya)).append(' ').append(d(za))
                .append('\n');
        }

        public void entityAdded(Entity entity) {
            out.append("ev entityAdded\n");
        }

        public void entityRemoved(Entity entity) {
            out.append("ev entityRemoved\n");
        }

        public void skyColorChanged() {
            out.append("ev skyColorChanged\n");
        }

        public void playStreamingMusic(String name, int x, int y, int z) {
            out.append("ev playStreamingMusic ").append(name).append(' ').append(x).append(' ').append(y).append(' ')
                .append(z).append('\n');
        }

        public void tileEntityChanged(int x, int y, int z, TileEntity te) {
            out.append("ev tileEntityChanged ").append(x).append(' ').append(y).append(' ').append(z).append('\n');
        }

        public void levelEvent(Player source, int type, int x, int y, int z, int data) {
            out.append("ev levelEvent ").append(type).append(' ').append(x).append(' ').append(y).append(' ')
                .append(z).append(' ').append(data).append('\n');
        }
    }

    /**
     * Blocks whose Java classes add nothing to placing, removing or a neighbour's change (pc-world ports those
     * reactions in WP05), plus a chest for block entities. Air is listed often, to dig holes.
     */
    static final int[] SAFE_TILES = {0, 0, 0, 0, 1, 1, 2, 3, 4, 5, 7, 14, 20, 20, 35, 41, 45, 47, 49, 54, 79, 82,
        87, 89, 91, 91};

    static void level() {
        RefLevel level = newLevel(42L);
        level.logLight = true;
        out.append("skydarken ").append(level.skyDarken).append('\n');
        out.append("section build\n");
        for (int cx = -1; cx <= 1; cx++) {
            for (int cz = -1; cz <= 1; cz++) {
                LevelChunk c = new LevelChunk(level, terrain(cx, cz), cx, cz);
                level.put(c);
                c.recalcHeightmap();
            }
        }
        chunkState(level, "built");
        queries(level, "built", 7L);

        out.append("section ops\n");
        level.addListener(new LogListener());
        Random r = new Random(99L);
        for (int i = 0; i < 600; i++) {
            int x = r.nextInt(52) - 26;
            int z = r.nextInt(52) - 26;
            int y;
            int roll = r.nextInt(20);
            if (roll == 0) {
                y = r.nextBoolean() ? -1 : 128;
            } else if (roll < 8) {
                y = level.getHeightmap(x, z) + r.nextInt(5) - 2;
            } else {
                y = r.nextInt(128);
            }
            if (r.nextInt(40) == 0) {
                x += 40;
            }
            int t = SAFE_TILES[r.nextInt(SAFE_TILES.length)];
            int data = r.nextInt(16);
            int op = r.nextInt(16);
            String line;
            boolean result;
            switch (op) {
                case 0, 1, 2, 3 -> {
                    line = "settile " + x + " " + y + " " + z + " " + t;
                    out.append("op ").append(line).append('\n');
                    result = level.setTile(x, y, z, t);
                }
                case 4, 5, 6 -> {
                    line = "settiledata " + x + " " + y + " " + z + " " + t + " " + data;
                    out.append("op ").append(line).append('\n');
                    result = level.setTileAndData(x, y, z, t, data);
                }
                case 7, 8 -> {
                    line = "setdata " + x + " " + y + " " + z + " " + data;
                    out.append("op ").append(line).append('\n');
                    level.setData(x, y, z, data);
                    result = true;
                }
                case 9 -> {
                    line = "settilenoupdate " + x + " " + y + " " + z + " " + t;
                    out.append("op ").append(line).append('\n');
                    result = level.setTileNoUpdate(x, y, z, t);
                }
                case 10 -> {
                    line = "settiledatanoupdate " + x + " " + y + " " + z + " " + t + " " + data;
                    out.append("op ").append(line).append('\n');
                    result = level.setTileAndDataNoUpdate(x, y, z, t, data);
                }
                case 11 -> {
                    line = "setdatanoupdate " + x + " " + y + " " + z + " " + data;
                    out.append("op ").append(line).append('\n');
                    result = level.setDataNoUpdate(x, y, z, data);
                }
                case 12 -> {
                    line = "raw " + x + " " + y + " " + z + " " + t + " " + data;
                    out.append("op ").append(line).append('\n');
                    result = level.setTileAndDataRaw(x, y, z, t, data);
                }
                case 13 -> {
                    boolean sky = r.nextBoolean();
                    line = "brightness " + (sky ? "sky" : "block") + " " + x + " " + y + " " + z + " " + data;
                    out.append("op ").append(line).append('\n');
                    level.setBrightness(sky ? LightLayer.Sky : LightLayer.Block, x, y, z, data);
                    result = true;
                }
                case 14 -> {
                    line = "levelevent " + (1000 + data) + " " + x + " " + y + " " + z + " " + t;
                    out.append("op ").append(line).append('\n');
                    level.levelEvent(1000 + data, x, y, z, t);
                    result = true;
                }
                default -> {
                    line = "tileevent " + x + " " + y + " " + z + " " + data + " " + t;
                    out.append("op ").append(line).append('\n');
                    level.tileEvent(x, y, z, data, t);
                    result = true;
                }
            }
            out.append("result ").append(b(result)).append(' ').append(level.getTile(x, y, z)).append(' ')
                .append(level.getData(x, y, z)).append(' ').append(level.getHeightmap(x, z)).append(' ')
                .append(level.getBrightness(LightLayer.Sky, x, y, z)).append(' ')
                .append(b(y >= 0 && y < 128 && level.getTileEntity(x, y, z) != null)).append('\n');
        }
        out.append("section after\n");
        level.logLight = false;
        chunkState(level, "after");
        queries(level, "after", 8L);

        // A level source calls recalcHeightmap on the chunk it has just made, before the chunk cache holds it: the
        // level does not see the chunk, so its own columns read height 0 in lightGap. One chunk beside the others,
        // one at a corner, one far from all.
        out.append("section detached\n");
        level.logLight = true;
        int[][] places = {{2, 0}, {-2, 2}, {7, -5}};
        for (int[] p : places) {
            out.append("detached ").append(p[0]).append(' ').append(p[1]).append('\n');
            LevelChunk c = new LevelChunk(level, terrain(p[0], p[1]), p[0], p[1]);
            c.recalcHeightmap();
            level.put(c);
            chunkLine(c, "detached");
        }
        queries(level, "detached", 9L);
    }
}
