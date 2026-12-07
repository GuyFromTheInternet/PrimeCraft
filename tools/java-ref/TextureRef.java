import java.awt.image.BufferedImage;
import java.io.ByteArrayInputStream;
import java.io.ByteArrayOutputStream;
import java.io.InputStream;
import java.lang.reflect.Constructor;
import java.lang.reflect.Field;
import java.lang.reflect.Method;
import java.util.ArrayList;
import java.util.HashMap;
import java.util.HashSet;
import java.util.List;
import java.util.Map;
import java.util.Random;
import java.util.Set;
import javax.imageio.ImageIO;
import net.minecraft.client.CrashReport;
import net.minecraft.client.Minecraft;
import net.minecraft.client.player.LocalPlayer;
import net.minecraft.client.renderer.ptexture.ClockTexture;
import net.minecraft.client.renderer.ptexture.CompassTexture;
import net.minecraft.client.renderer.ptexture.DynamicTexture;
import net.minecraft.client.renderer.ptexture.FireTexture;
import net.minecraft.client.renderer.ptexture.LavaSideTexture;
import net.minecraft.client.renderer.ptexture.LavaTexture;
import net.minecraft.client.renderer.ptexture.PortalTexture;
import net.minecraft.client.renderer.ptexture.WaterSideTexture;
import net.minecraft.client.renderer.ptexture.WaterTexture;
import net.minecraft.client.renderer.texture.AtlasSprite;
import net.minecraft.client.renderer.texture.Icon;
import net.minecraft.client.renderer.texture.TextureAtlas;
import net.minecraft.world.level.Level;
import net.minecraft.Pos;
import net.minecraft.world.level.dimension.Dimension;
import net.minecraft.world.level.dimension.HellDimension;

/**
 * Prints reference data from the Java PrimeCraft's texture code for pc-render's parity tests
 * (crates/render/tests/texture_parity.rs): the animated textures' frames, and texture atlases (layout, mipmaps,
 * emission maps) built from synthetic images. No texture of the game is read: the clock and compass are given
 * synthetic faces, and the atlases synthetic sprites.
 *
 *   "C:/Program Files/Java/jdk-25/bin/java.exe" -cp D:/Downoloads/MinecraftMod/minecraft/bin \
 *       tools/java-ref/TextureRef.java | gzip -9 > crates/render/tests/data/texture_ref.txt.gz
 *
 * The rules for the synthetic inputs are repeated in the Rust test; change both together. Keep this file ASCII.
 */
public class TextureRef {
    static final StringBuilder out = new StringBuilder();
    static sun.misc.Unsafe unsafe;

    public static void main(String[] args) throws Exception {
        Field theUnsafe = sun.misc.Unsafe.class.getDeclaredField("theUnsafe");
        theUnsafe.setAccessible(true);
        unsafe = (sun.misc.Unsafe)theUnsafe.get(null);

        animations();
        atlases();
        stitchers();
        tables();
        System.out.print(out);
    }

    /** SpriteMipmaps' sRGB tables, whole. */
    static void tables() throws Exception {
        Class<?> mipmaps = Class.forName("net.minecraft.client.renderer.texture.SpriteMipmaps");
        Field toLinear = mipmaps.getDeclaredField("SRGB_TO_LINEAR");
        toLinear.setAccessible(true);
        out.append("srgb_to_linear");
        for (short v : (short[])toLinear.get(null)) {
            out.append(' ').append(v);
        }

        Field toSrgb = mipmaps.getDeclaredField("LINEAR_TO_SRGB");
        toSrgb.setAccessible(true);
        out.append("\nlinear_to_srgb");
        for (byte v : (byte[])toSrgb.get(null)) {
            out.append(' ').append(v & 0xFF);
        }

        out.append('\n');
    }

    // ------------------------------------------------------------------------------------------------ animations

    /** The ticks whose whole frame is printed; every tick's hash is printed up to LAST. */
    static final int FULL = 8;
    static final int LAST = 300;

    static void animations() throws Exception {
        play("water", new WaterTexture(), 1L, false);
        play("water", new WaterTexture(), -77L, false);
        play("water_anaglyph", new WaterTexture(), 7L, true);
        play("water_side", new WaterSideTexture(), 2L, false);
        play("lava", new LavaTexture(), 3L, false);
        play("lava", new LavaTexture(), 0x9E3779B97F4A7C15L, false);
        play("lava_side", new LavaSideTexture(), 4L, false);
        play("fire0", new FireTexture(0), 5L, false);
        play("fire1", new FireTexture(1), 6L, false);
        play("portal", new PortalTexture(), 8L, false);
        play("portal_anaglyph", new PortalTexture(), 8L, true);
        play("clock", clock(), 9L, false);
        play("compass", compass(), 10L, false);
        play("compass_anaglyph", compass(), 11L, true);
    }

    static void play(String name, DynamicTexture texture, long seed, boolean anaglyph) throws Exception {
        texture.restart(seed);
        texture.anaglyph3d = anaglyph;
        for (int tick = 1; tick <= LAST; tick++) {
            world(tick);
            texture.tick();
            out.append("frame ").append(name).append(' ').append(seed).append(' ').append(tick).append(' ')
                .append(Long.toUnsignedString(fnv(texture.pixels)));
            if (tick <= FULL) {
                out.append(' ');
                for (byte b : texture.pixels) {
                    out.append(String.format("%02x", b & 0xFF));
                }
            }
            out.append('\n');
        }
    }

    /** The clock and compass's world, a fake one, as it is at each tick (see setWorld). */
    static FakeMc mc;
    static FakeLevel level;
    static LocalPlayer player;

    /**
     * The world at a tick: none for the first 10 of every 50; else the time of day, the player's place and yaw and the
     * fog vary with the tick, every value exact in float and double alike.
     */
    static void world(int tick) throws Exception {
        if (mc == null) {
            return;
        }

        boolean present = tick % 50 >= 10;
        mc.level = present ? level : null;
        mc.player = present ? player : null;
        FakeLevel.timeOfDay = tick * 37 % 1000 / 1000.0F;
        FakeLevel.spawnX = 12;
        FakeLevel.spawnZ = -40;
        set(level.dimension, Dimension.class, "foggy", tick / 40 % 3 == 2);
        player.x = tick * 13 % 200 - 100.5;
        player.z = tick * 7 % 300 - 150.25;
        player.yRot = tick * 29 % 720 - 360.0F + 0.5F;
    }

    static void fakeWorld() throws Exception {
        if (mc != null) {
            return;
        }

        mc = (FakeMc)unsafe.allocateInstance(FakeMc.class);
        level = (FakeLevel)unsafe.allocateInstance(FakeLevel.class);
        set(level, Level.class, "dimension", unsafe.allocateInstance(HellDimension.class));
        player = (LocalPlayer)unsafe.allocateInstance(LocalPlayer.class);
    }

    /** The synthetic 16 by 16 faces the clock and compass are drawn over: see face in the Rust test. */
    static int[] face(long seed, boolean magenta) {
        Random r = new Random(seed);
        int[] argb = new int[256];
        for (int i = 0; i < 256; i++) {
            if (magenta && r.nextInt(3) == 0) {
                int v = r.nextInt(256);
                argb[i] = 0xFF000000 | v << 16 | v;
            } else {
                argb[i] = r.nextInt(4) << 30 | r.nextInt(0x1000000) | (r.nextBoolean() ? 0 : 0x3F000000);
            }
        }

        return argb;
    }

    static DynamicTexture clock() throws Exception {
        fakeWorld();
        ClockTexture clock = (ClockTexture)unsafe.allocateInstance(ClockTexture.class);
        base(clock, DynamicTexture.ITEMS);
        set(clock, ClockTexture.class, "mc", mc);
        set(clock, ClockTexture.class, "raw", face(1001L, true));
        set(clock, ClockTexture.class, "dialRaw", face(1002L, false));
        return clock;
    }

    static DynamicTexture compass() throws Exception {
        fakeWorld();
        CompassTexture compass = (CompassTexture)unsafe.allocateInstance(CompassTexture.class);
        base(compass, DynamicTexture.ITEMS);
        set(compass, CompassTexture.class, "mc", mc);
        set(compass, CompassTexture.class, "raw", face(1003L, false));
        return compass;
    }

    /** What DynamicTexture's constructor and initialisers would have set. */
    static void base(DynamicTexture texture, int atlas) throws Exception {
        set(texture, DynamicTexture.class, "pixels", new byte[1024]);
        set(texture, DynamicTexture.class, "replicate", 1);
        set(texture, DynamicTexture.class, "atlas", atlas);
        set(texture, DynamicTexture.class, "random", new Random());
    }

    static void set(Object target, Class<?> owner, String name, Object value) throws Exception {
        Field field = owner.getDeclaredField(name);
        field.setAccessible(true);
        field.set(target, value);
    }

    static long fnv(byte[] bytes) {
        long h = 0xcbf29ce484222325L;
        for (byte b : bytes) {
            h ^= b & 0xFF;
            h *= 0x100000001b3L;
        }

        return h;
    }

    static long fnv(int[] ints) {
        long h = 0xcbf29ce484222325L;
        for (int v : ints) {
            for (int k = 0; k < 4; k++) {
                h ^= v >>> k * 8 & 0xFF;
                h *= 0x100000001b3L;
            }
        }

        return h;
    }

    // ------------------------------------------------------------------------------------------------ atlases

    /** A synthetic sprite: a name, a size, the seed of its pixels and whether it has holes. See image in the Rust test. */
    record Spec(String name, int w, int h, long seed, boolean holes) {
    }

    /** Synthetic ARGB pixels: opaque, or with a quarter holes and a third of the rest part clear. */
    static int[] image(int w, int h, long seed, boolean holes) {
        Random r = new Random(seed);
        int[] argb = new int[w * h];
        for (int i = 0; i < argb.length; i++) {
            int a = 255;
            if (holes) {
                a = r.nextInt(4) == 0 ? 0 : r.nextInt(3) == 0 ? r.nextInt(256) : 255;
            }

            argb[i] = a << 24 | r.nextInt(0x1000000);
        }

        return argb;
    }

    static byte[] png(int w, int h, int[] argb) throws Exception {
        BufferedImage image = new BufferedImage(w, h, BufferedImage.TYPE_INT_ARGB);
        image.setRGB(0, 0, w, h, argb, 0, w);
        ByteArrayOutputStream bytes = new ByteArrayOutputStream();
        ImageIO.write(image, "png", bytes);
        return bytes.toByteArray();
    }

    static List<Spec> sprites(boolean tiny) {
        List<Spec> specs = new ArrayList<>();
        specs.add(new Spec("stone", 16, 16, 11L, false));
        specs.add(new Spec("leaves_oak", 16, 16, 12L, true));
        specs.add(new Spec("flower_rose", 16, 16, 13L, true));
        specs.add(new Spec("torch", 16, 16, 14L, true));
        specs.add(new Spec("glass", 16, 16, 15L, true));
        specs.add(new Spec("redstone_dust_line", 16, 16, 16L, true));
        specs.add(new Spec("cactus_side", 16, 16, 17L, true));
        specs.add(new Spec("mushroom_red", 16, 16, 18L, true));
        specs.add(new Spec("big", 32, 32, 19L, false));
        specs.add(new Spec("tall", 16, 48, 20L, true));
        specs.add(new Spec("huge", 64, 64, 21L, true));
        specs.add(new Spec("water_still", 16, 16, 22L, false));
        specs.add(new Spec("glowstone", 16, 16, 23L, false));
        specs.add(new Spec("pumpkin_face", 16, 16, 24L, false));
        specs.add(new Spec("wide", 32, 16, 25L, true));
        if (tiny) {
            specs.add(new Spec("tiny", 8, 8, 26L, true));
        }

        return specs;
    }

    /** The emission maps: glowstone's smaller than it, pumpkin_face's larger. */
    static List<Spec> emissions() {
        List<Spec> specs = new ArrayList<>();
        specs.add(new Spec("glowstone_e", 8, 8, 31L, true));
        specs.add(new Spec("pumpkin_face_e", 32, 32, 32L, true));
        specs.add(new Spec("huge_e", 64, 64, 33L, false));
        return specs;
    }

    static void atlases() throws Exception {
        atlas("plain", sprites(false), 0, 0, Set.of());
        atlas("aniso8", sprites(false), 4, 3, Set.of());
        atlas("aniso2_tiny", sprites(true), 4, 1, Set.of());
        atlas("aniso16", sprites(false), 4, 4, Set.of());
        // A pack replaces glowstone but not its map, so it loses it; and replaces pumpkin_face and its map, so keeps it.
        atlas("replaced", sprites(false), 4, 2, Set.of("glowstone", "pumpkin_face", "pumpkin_face_e"));
    }

    static void atlas(String name, List<Spec> specs, int mips, int aniso, Set<String> replaced) throws Exception {
        Map<String, byte[]> files = new HashMap<>();
        List<Spec> all = new ArrayList<>(specs);
        all.addAll(emissions());
        for (Spec s : all) {
            files.put(TextureAtlas.BLOCKS + s.name() + ".png", png(s.w(), s.h(), image(s.w(), s.h(), s.seed(), s.holes())));
        }

        Set<String> replacedPaths = new HashSet<>();
        for (String r : replaced) {
            replacedPaths.add(TextureAtlas.BLOCKS + r + ".png");
        }

        TextureAtlas atlas = new TextureAtlas(TextureAtlas.BLOCKS);
        atlas.addRegistrar(register -> {
            for (Spec s : specs) {
                register.registerIcon(s.name());
            }

            register.registerIcon("nothing");
        });
        TextureAtlas.ResourceSource source = new TextureAtlas.ResourceSource() {
            @Override
            public InputStream getResource(String path) {
                byte[] bytes = files.get(path);
                return bytes == null ? null : new ByteArrayInputStream(bytes);
            }

            @Override
            public boolean replaces(String path) {
                return replacedPaths.contains(path);
            }
        };
        atlas.stitch(source, 8192, mips, aniso);
        out.append("atlas ").append(name).append(' ').append(atlas.getWidth()).append(' ').append(atlas.getHeight())
            .append(' ').append(atlas.getMipLevels()).append('\n');
        List<String> names = new ArrayList<>();
        names.add("missingno");
        for (Spec s : specs) {
            names.add(s.name());
        }

        names.add("nothing");
        for (String n : names) {
            AtlasSprite sprite = (AtlasSprite)(n.equals("missingno") ? atlas.getMissingIcon() : atlas.getIcon(n));
            Method strategy = AtlasSprite.class.getDeclaredMethod("getStrategy");
            strategy.setAccessible(true);
            out.append("sprite ").append(name).append(' ').append(n).append(' ').append(sprite.getX()).append(' ')
                .append(sprite.getY()).append(' ').append(sprite.getWidth()).append(' ').append(sprite.getHeight())
                .append(' ').append(sprite.getPadding()).append(' ').append(strategy.invoke(sprite)).append(' ')
                .append(Integer.toHexString(Float.floatToRawIntBits(sprite.getU0()))).append(' ')
                .append(Integer.toHexString(Float.floatToRawIntBits(sprite.getV1()))).append(' ')
                .append(Integer.toHexString(Float.floatToRawIntBits(sprite.getU(5.5)))).append('\n');
        }

        int[][] levels = atlas.getLevels();
        for (int l = 0; l < levels.length; l++) {
            out.append("level ").append(name).append(' ').append(l).append(' ').append(Long.toUnsignedString(fnv(levels[l])))
                .append('\n');
        }

        byte[][] emission = atlas.getEmissionLevels();
        if (emission == null) {
            out.append("emission ").append(name).append(" none\n");
        } else {
            for (int l = 0; l < emission.length; l++) {
                out.append("emission ").append(name).append(' ').append(l).append(' ')
                    .append(Long.toUnsignedString(fnv(emission[l]))).append('\n');
            }
        }

        // Queries at points across each sprite.
        for (String n : names) {
            AtlasSprite sprite = (AtlasSprite)(n.equals("missingno") ? atlas.getMissingIcon() : atlas.getIcon(n));
            for (int k = 0; k < 6; k++) {
                double s = k * 3.1;
                double t = 15.9 - k * 2.7;
                out.append("query ").append(name).append(' ').append(n).append(' ').append(k).append(' ')
                    .append(atlas.alphaAt(sprite, s, t)).append(' ').append(atlas.emissionAt(sprite, s, t)).append(' ')
                    .append(atlas.leastAlphaIn(sprite, s, s * 0.5, s + 2.5, t)).append('\n');
            }

            float u = (sprite.getU0() + sprite.getU1()) * 0.5F;
            float v = (sprite.getV0() + sprite.getV1()) * 0.5F;
            AtlasSprite at = atlas.spriteAt(u, v);
            out.append("at ").append(name).append(' ').append(n).append(' ').append(at == null ? "null" : at.getName())
                .append('\n');
        }

        // An animated frame's copies, as Textures.uploadAnimation makes them, for the stone sprite.
        AtlasSprite stone = (AtlasSprite)atlas.getIcon("leaves_oak");
        int[][] copies = atlas.spriteLevels(stone, image(16, 16, 99L, true));
        for (int l = 0; l < copies.length; l++) {
            out.append("frame_levels ").append(name).append(' ').append(l).append(' ').append(copies[l].length).append(' ')
                .append(Long.toUnsignedString(fnv(copies[l]))).append('\n');
        }
    }

    // ------------------------------------------------------------------------------------------------ stitcher

    /** Sizes from a seed: see stitcherSizes in the Rust test. */
    static void stitchers() throws Exception {
        stitcher("pow2", 501L, 60, 4096, 1, 1, true);
        stitcher("any", 502L, 80, 4096, 1, 1, false);
        stitcher("padded", 503L, 40, 8192, 64, 16, true);
        stitcher("aligned", 504L, 50, 8192, 8, 4, false);
        stitcher("same", 505L, 30, 4096, 2, 1, true);
    }

    static void stitcher(String name, long seed, int count, int maxSize, int padding, int align, boolean pow2) throws Exception {
        Class<?> stitcherClass = Class.forName("net.minecraft.client.renderer.texture.Stitcher");
        Constructor<?> make = stitcherClass.getDeclaredConstructor(int.class, int.class, int.class);
        make.setAccessible(true);
        Object stitcher = make.newInstance(maxSize, padding, align);
        Method add = stitcherClass.getDeclaredMethod("add", AtlasSprite.class);
        add.setAccessible(true);
        Method stitch = stitcherClass.getDeclaredMethod("stitch");
        stitch.setAccessible(true);
        Method width = stitcherClass.getDeclaredMethod("getWidth");
        width.setAccessible(true);
        Method height = stitcherClass.getDeclaredMethod("getHeight");
        height.setAccessible(true);
        Constructor<AtlasSprite> sprite = AtlasSprite.class.getDeclaredConstructor(String.class);
        sprite.setAccessible(true);
        Method setSize = AtlasSprite.class.getDeclaredMethod("setSize", int.class, int.class);
        setSize.setAccessible(true);
        Random r = new Random(seed);
        List<AtlasSprite> sprites = new ArrayList<>();
        for (int i = 0; i < count; i++) {
            int w;
            int h;
            if (name.equals("same")) {
                w = 16;
                h = 16;
            } else if (pow2) {
                w = 1 << r.nextInt(7);
                h = 1 << r.nextInt(7);
            } else {
                w = r.nextInt(100) + 1;
                h = r.nextInt(100) + 1;
            }

            AtlasSprite s = sprite.newInstance("s" + (count - i) + (i % 3 == 0 ? "_b" : ""));
            setSize.invoke(s, w, h);
            sprites.add(s);
            add.invoke(stitcher, s);
        }

        stitch.invoke(stitcher);
        out.append("stitcher ").append(name).append(' ').append(width.invoke(stitcher)).append(' ').append(height.invoke(stitcher))
            .append('\n');
        for (AtlasSprite s : sprites) {
            out.append("placed ").append(name).append(' ').append(s.getName()).append(' ').append(s.getX()).append(' ')
                .append(s.getY()).append(' ').append(s.getWidth()).append(' ').append(s.getHeight()).append('\n');
        }
    }

    // ------------------------------------------------------------------------------------------------ fakes

    /** Never constructed: allocated without its constructor, for its level and player fields. */
    static class FakeMc extends Minecraft {
        FakeMc() {
            super(0, 0, false);
        }

        @Override
        public void onCrash(CrashReport crashReport) {
        }
    }

    /** Never constructed: a level whose time of day and spawn are what the test says. */
    static class FakeLevel extends Level {
        static float timeOfDay;
        static int spawnX;
        static int spawnZ;

        FakeLevel() {
            super(null, null, 0L);
        }

        @Override
        public float getTimeOfDay(float a) {
            return timeOfDay;
        }

        @Override
        public Pos getSharedSpawnPos() {
            return new Pos(spawnX, 64, spawnZ);
        }
    }
}
