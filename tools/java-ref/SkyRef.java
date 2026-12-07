import java.lang.reflect.Constructor;
import java.lang.reflect.Field;
import java.lang.reflect.Method;
import java.nio.charset.StandardCharsets;
import java.util.List;
import java.util.Random;
import net.minecraft.client.CrashReport;
import net.minecraft.client.Minecraft;
import net.minecraft.client.Options;
import net.minecraft.client.renderer.Atmosphere;
import net.minecraft.client.renderer.LightPollution;
import net.minecraft.client.renderer.StarField;
import net.minecraft.client.renderer.WorldLight;
import net.minecraft.client.renderer.gpu.FrameUniforms;
import net.minecraft.world.entity.animal.Pig;
import net.minecraft.world.level.Level;
import net.minecraft.world.level.dimension.Dimension;
import net.minecraft.world.level.material.Material;
import net.minecraft.world.level.storage.LevelData;

/**
 * Prints reference data from the Java PrimeCraft's sky for pc-render's parity tests (crates/render/tests/sky_parity.rs):
 * the atmosphere ticked and prepared through scripted weather, times, places, light and options; the light pollution;
 * the stars' turn through the day and year; and the star and deep sky catalogues worked out from assets/sky (the same
 * files as minecraft/bin/sky).
 *
 *   "C:/Program Files/Java/jdk-25/bin/java.exe" -cp D:/Downoloads/MinecraftMod/minecraft/bin \
 *       tools/java-ref/SkyRef.java | gzip -9 > crates/render/tests/data/sky_ref.txt.gz
 *
 * The output is a script: lines that set the inputs or call a method, each followed by the lines the Rust test checks
 * against what its port gives. Floats are printed as their bits in hex ("f" then 8 digits), doubles likewise ("d" then
 * 16), so that the test compares bit for bit. The fake world light (FakeLight) is repeated in the Rust test; change both
 * together. Keep this file ASCII.
 */
public class SkyRef {
    static final StringBuilder out = new StringBuilder();
    static sun.misc.Unsafe unsafe;
    static FakeMc mc;
    static Options options;
    static FakeLevel level;
    static LevelData levelData;
    static Pig camera;
    static Atmosphere atm;
    static FakeLight light;
    static String lastState = "";
    static int ticks;

    public static void main(String[] args) throws Exception {
        // The game's classes print as they load (the achievements and recipes they count): not part of the data.
        java.io.PrintStream real = System.out;
        System.setOut(new java.io.PrintStream(java.io.OutputStream.nullOutputStream()));
        Field theUnsafe = sun.misc.Unsafe.class.getDeclaredField("theUnsafe");
        theUnsafe.setAccessible(true);
        unsafe = (sun.misc.Unsafe)theUnsafe.get(null);

        atmosphere();
        pollution();
        starField();
        catalogue();
        real.print(out);
        real.flush();
    }

    // ------------------------------------------------------------------------------------------------ printing

    static String f(float v) {
        return String.format("f%08x", Float.floatToRawIntBits(v));
    }

    static String d(double v) {
        return String.format("d%016x", Double.doubleToRawLongBits(v));
    }

    static void line(Object... parts) {
        for (int i = 0; i < parts.length; i++) {
            if (i > 0) {
                out.append(' ');
            }

            Object p = parts[i];
            if (p instanceof Float) {
                out.append(f((Float)p));
            } else if (p instanceof Double) {
                out.append(d((Double)p));
            } else if (p instanceof float[]) {
                float[] a = (float[])p;
                for (int k = 0; k < a.length; k++) {
                    out.append(k > 0 ? " " : "").append(f(a[k]));
                }
            } else if (p instanceof Boolean) {
                out.append((Boolean)p ? 1 : 0);
            } else {
                out.append(p);
            }
        }

        out.append('\n');
    }

    /** FNV-1a, 64 bits. */
    static long fnv(byte[] bytes) {
        long h = 0xcbf29ce484222325L;
        for (byte b : bytes) {
            h ^= b & 0xFF;
            h *= 0x100000001b3L;
        }

        return h;
    }

    /** FNV-1a of floats' bits, each as four bytes, low byte first. */
    static long fnv(float[] values, int count) {
        byte[] bytes = new byte[count * 4];
        for (int i = 0; i < count; i++) {
            int bits = Float.floatToRawIntBits(values[i]);
            for (int k = 0; k < 4; k++) {
                bytes[i * 4 + k] = (byte)(bits >> (8 * k));
            }
        }

        return fnv(bytes);
    }

    static String hash(long h) {
        return Long.toUnsignedString(h, 16);
    }

    static Object get(Object target, Class<?> owner, String name) throws Exception {
        Field field = owner.getDeclaredField(name);
        field.setAccessible(true);
        return field.get(target);
    }

    static void set(Object target, Class<?> owner, String name, Object value) throws Exception {
        Field field = owner.getDeclaredField(name);
        field.setAccessible(true);
        field.set(target, value);
    }

    // ------------------------------------------------------------------------------------------------ the atmosphere

    /** A new level: a dimension by id and a seed, at time 0, clear, lit by the full sky. */
    static void world(int dimension, long seed) throws Exception {
        level = (FakeLevel)unsafe.allocateInstance(FakeLevel.class);
        levelData = (LevelData)unsafe.allocateInstance(LevelData.class);
        set(levelData, LevelData.class, "seed", seed);
        set(level, Level.class, "levelData", levelData);
        level.fixedDayTime = -1L;
        level.dayTimeSpeed = 1;
        Dimension dim = Dimension.getNew(dimension);
        set(level, Level.class, "dimension", dim);
        dim.init(level);
        FakeLevel.light = 15 << 20;
        mc.level = level;
        line("world", dimension, seed);
    }

    static void time(long time) throws Exception {
        set(levelData, LevelData.class, "time", time);
    }

    static long time() throws Exception {
        return (Long)get(levelData, LevelData.class, "time");
    }

    static void weather(float oRain, float rain, float oThunder, float thunder) throws Exception {
        set(level, Level.class, "oRainLevel", oRain);
        set(level, Level.class, "rainLevel", rain);
        set(level, Level.class, "oThunderLevel", oThunder);
        set(level, Level.class, "thunderLevel", thunder);
    }

    /** The clock and the ticks fast time has skipped, which change with nearly every line. */
    static String clock() throws Exception {
        return time() + " " + get(level, Level.class, "skippedTicks");
    }

    /** Prints the inputs but the clock, when they have changed since they were last printed. */
    static void state() throws Exception {
        StringBuilder s = new StringBuilder("state");
        s.append(' ').append(level.fixedDayTime).append(' ').append(level.dayTimeSpeed).append(' ').append(level.lightningFlash);
        for (String name : new String[]{"oRainLevel", "rainLevel", "oThunderLevel", "thunderLevel"}) {
            s.append(' ').append(f((Float)get(level, Level.class, name)));
        }

        s.append(' ').append(FakeLevel.light);
        s.append(' ').append(d(camera.x)).append(' ').append(d(camera.y)).append(' ').append(d(camera.z));
        s.append(' ').append(f(camera.getHeadHeight())).append(' ').append(options.lightPollution);
        String now = s.toString();
        if (!now.equals(lastState)) {
            out.append(now).append('\n');
            lastState = now;
        }
    }

    static final String[] TICK_FIELDS = new String[]{
        "flicker", "flickerSpeed", "wind", "oWind", "cloudX", "cloudZ", "oCloudX", "oCloudZ", "wetness", "oWetness",
        "mistLevel", "oMistLevel", "auroraLevel", "oAuroraLevel", "sheetFlash", "oSheetFlash", "sheetFlashTicks",
        "thunderDelay", "tintR", "tintG", "tintB", "tintWeight", "cameraSky", "cameraBlock", "luckDay", "mistyMorning",
        "auroraChance"
    };

    /** One tick of the level's clock and the atmosphere; every fifth tick, all that the atmosphere keeps. */
    static void tick() throws Exception {
        state();
        line("tick", clock());
        atm.tick();
        ticks++;
        if (ticks % 5 == 0) {
            StringBuilder s = new StringBuilder("ticked");
            for (String name : TICK_FIELDS) {
                Object v = get(atm, Atmosphere.class, name);
                s.append(' ');
                if (v instanceof Float) {
                    s.append(f((Float)v));
                } else if (v instanceof Double) {
                    s.append(d((Double)v));
                } else if (v instanceof Boolean) {
                    s.append((Boolean)v ? 1 : 0);
                } else {
                    s.append(v);
                }
            }

            s.append(' ').append(f(atm.air == null ? 0.0F : 0.0F));
            out.append(s, 0, s.length() - 10).append('\n');
            stars();
        }
    }

    static void stars() {
        List<Atmosphere.ShootingStar> list = atm.getShootingStars();
        line("stars", list.size());
        for (Atmosphere.ShootingStar s : list) {
            line("star", s.x, s.y, s.z, s.dx, s.dy, s.dz, s.brightness, s.life, s.age);
        }
    }

    static void settle() throws Exception {
        state();
        line("settle", clock());
        atm.settle();
    }

    /** Directions to look at the sky and fog along: all round, up and down, and a few awkward ones. */
    static float[][] directions() {
        float[][] dirs = new float[14][];
        int n = 0;
        for (int k = 0; k < 8; k++) {
            double yaw = k * Math.PI / 4.0 + 0.3;
            double pitch = (k % 4 - 1.5) * 0.45;
            dirs[n++] = new float[]{(float)(Math.cos(yaw) * Math.cos(pitch)), (float)Math.sin(pitch), (float)(Math.sin(yaw) * Math.cos(pitch))};
        }

        dirs[n++] = new float[]{0.0F, 1.0F, 0.0F};
        dirs[n++] = new float[]{0.0F, -1.0F, 0.0F};
        dirs[n++] = new float[]{0.0F, 0.0F, 1.0F};
        dirs[n++] = new float[]{0.6F, 0.0F, -0.8F};
        dirs[n++] = new float[]{0.0F, 0.05F, -0.99875F};
        dirs[n++] = new float[]{-0.2F, -0.1F, 0.9746794F};
        return dirs;
    }

    /** prepare(a), and everything worked out from it. */
    static void prepare(float a) throws Exception {
        state();
        line("prepare", a, clock());
        atm.prepare(a);
        line("frame", atm.sunX, atm.sunY, atm.sunZ, atm.sunHeight, atm.daylight, atm.twilight, atm.night, atm.moonPhase,
            atm.moonLight, atm.rain, atm.thunder, atm.boltFlash, atm.cloudFlash, atm.zenith, atm.horizon, atm.glow,
            atm.glowStrength, atm.halo, atm.haloStrength, atm.sunColor, atm.cloudTop, atm.cloudBottom, atm.cloudAlpha,
            atm.stormTop, atm.stormBottom, atm.stormAlpha, atm.skyLight, atm.skyDarken, atm.stars, atm.rainbow,
            atm.aurora, atm.mist, atm.windX, atm.windZ, atm.windStrength, atm.cloudOffsetX, atm.cloudOffsetZ, atm.time,
            atm.starDrift);
        LightPollution p = atm.pollution;
        line("polluted", p.excess, p.limit, p.horizon, p.domes, p.glow, p.strength);
        float[] c = new float[3];
        for (float[] dir : directions()) {
            atm.skyColor(dir[0], dir[1], dir[2], c);
            line("sky", dir, c);
            atm.fogColor(dir[0], dir[1], dir[2], light, c);
            line("fog", dir, c);
        }

        line("closing", atm.getFogClosing());
        atm.liquidColor(Material.water, light, c);
        line("water", c);
        atm.liquidColor(Material.lava, light, c);
        line("lava", c);
        atm.netherFogColor(c);
        line("nether", c);
        FrameUniforms frame = (FrameUniforms)unsafe.allocateInstance(FrameUniforms.class);
        float[] data = new float[124];
        set(frame, FrameUniforms.class, "data", data);
        atm.writeFrame(frame, light);
        float[] written = new float[52];
        System.arraycopy(data, FrameUniforms.ZENITH, written, 0, 44);
        System.arraycopy(data, FrameUniforms.POLLUTION, written, 44, 8);
        line("uniforms", written);
    }

    static void atmosphere() throws Exception {
        mc = (FakeMc)unsafe.allocateInstance(FakeMc.class);
        options = (Options)unsafe.allocateInstance(Options.class);
        options.lightPollution = 1;
        mc.options = options;
        camera = (Pig)unsafe.allocateInstance(Pig.class);
        camera.bbHeight = 1.8F;
        camera.x = 100.5;
        camera.y = 70.0;
        camera.z = -200.5;
        mc.cameraTargetPlayer = camera;
        light = (FakeLight)unsafe.allocateInstance(FakeLight.class);
        atm = new Atmosphere(mc);
        Random script = new Random(20261207L);

        // A day and a night in the overworld, clear, at a run: the clock jumps on 997 ticks a tick, with frames
        // prepared all through it.
        world(0, 42L);
        for (int i = 0; i < 80; i++) {
            time(i * 997L);
            tick();
            if (i % 3 == 0) {
                prepare(i % 2 == 0 ? 0.0F : script.nextFloat());
            }
        }

        // The sky held at times of day by the harness, a frame each: noon, sunset, midnight, sunrise and between.
        for (long held : new long[]{6000L, 12000L, 12500L, 13000L, 18000L, 22500L, 23500L, 0L, 1000L, 3000L}) {
            level.fixedDayTime = held;
            time(time() + 777L);
            settle();
            prepare(0.5F);
            tick();
            prepare(0.25F);
        }

        level.fixedDayTime = -1L;

        // A storm at night: the rain comes, the thunder, lightning in the clouds and thunder rolling, and bolts.
        time(18000L);
        for (int i = 0; i < 1600; i++) {
            float rain = Math.min(1.0F, i / 200.0F);
            float thunder = Math.min(1.0F, Math.max(0.0F, (i - 100) / 200.0F));
            float oRain = Math.min(1.0F, Math.max(0, i - 1) / 200.0F);
            float oThunder = Math.min(1.0F, Math.max(0.0F, (i - 101) / 200.0F));
            weather(oRain, rain, oThunder, thunder);
            level.lightningFlash = i % 97 < 3 ? 2 - i % 97 : 0;
            time(time() + 1L);
            tick();
            if (i % 40 == 7) {
                prepare(script.nextFloat());
            }
        }

        // It clears and dries by day, with a rainbow; then a fast day goes by (fast time skips ticks).
        time(30000L);
        for (int i = 0; i < 300; i++) {
            float rain = Math.max(0.0F, 1.0F - i / 60.0F);
            weather(Math.max(0.0F, 1.0F - Math.max(0, i - 1) / 60.0F), rain, 0.0F, 0.0F);
            level.lightningFlash = 0;
            time(time() + 1L);
            tick();
            if (i % 25 == 3) {
                prepare(script.nextFloat());
            }
        }

        level.dayTimeSpeed = 20;
        for (int i = 0; i < 120; i++) {
            time(time() + 20L);
            set(level, Level.class, "skippedTicks", (Long)get(level, Level.class, "skippedTicks") + 19L);
            tick();
            if (i % 10 == 4) {
                prepare(script.nextFloat());
            }
        }

        level.dayTimeSpeed = 1;

        // Clear nights for the shooting stars and the aurora, the camera wandering over biomes (desert, swamp,
        // taiga, tundra...), up hills and into caves, with the light pollution turned up and down.
        time(24000L * 6L + 13000L);
        weather(0.0F, 0.0F, 0.0F, 0.0F);
        for (int i = 0; i < 2400; i++) {
            if (i % 150 == 0) {
                camera.x = (script.nextInt(40000) - 20000) + 0.5;
                camera.z = (script.nextInt(40000) - 20000) + 0.25;
                camera.y = 40.0 + script.nextInt(100);
            }

            if (i % 300 == 100) {
                options.lightPollution = 1 + script.nextInt(9);
            }

            if (i % 200 == 50) {
                int sky = script.nextInt(16);
                int block = script.nextInt(16);
                FakeLevel.light = sky << 20 | block << 4;
            }

            time(time() + 1L);
            tick();
            if (i % 60 == 11) {
                prepare(script.nextFloat());
            }
        }

        // The harness holding the mist, the aurora and the wetness, and sending shooting stars.
        atm.forcedMist = 1.0F;
        atm.forcedAurora = 1.0F;
        atm.forcedWetness = 0.6F;
        line("force", atm.forcedMist, atm.forcedAurora, atm.forcedWetness);
        atm.applyForced();
        prepare(0.0F);
        for (long seed : new long[]{1L, 2L, -7L, 0x123456789ABCDEFL}) {
            for (float progress : new float[]{0.0F, 0.5F, 0.99F, 1.0F}) {
                Atmosphere.ShootingStar s = atm.addShootingStar(seed, progress);
                line("meteor", seed, progress);
                line("star", s.x, s.y, s.z, s.dx, s.dy, s.dz, s.brightness, s.life, s.age);
            }
        }

        for (int i = 0; i < 30; i++) {
            time(time() + 1L);
            tick();
        }

        line("clear_forced");
        atm.clearForced();
        tick();

        // Another world, so the atmosphere settles anew; then the Nether and the sky dimension.
        world(0, -1234567890123L);
        options.lightPollution = 5;
        camera.x = -3000.5;
        camera.z = 7000.5;
        camera.y = 64.0;
        time(24000L * 3L + 22800L);
        for (int i = 0; i < 400; i++) {
            time(time() + 3L);
            tick();
            if (i % 40 == 0) {
                prepare(script.nextFloat());
            }
        }

        world(-1, 99L);
        for (int i = 0; i < 100; i++) {
            time(time() + 1L);
            tick();
            if (i % 20 == 0) {
                prepare(script.nextFloat());
            }
        }

        world(1, 5L);
        for (int i = 0; i < 100; i++) {
            time(time() + 1L);
            tick();
            if (i % 20 == 0) {
                prepare(script.nextFloat());
            }
        }
    }

    // ------------------------------------------------------------------------------------------------ light pollution

    static void pollution() throws Exception {
        LightPollution p = new LightPollution();
        int[] targets = new int[]{1, 9, 4, 2, 7, 3, 9, 9, 1, 5};
        for (int target : targets) {
            for (int i = 0; i < 6; i++) {
                p.tick(target);
                line("ptick", target, (Float)get(p, LightPollution.class, "bortle"), (Float)get(p, LightPollution.class, "oBortle"));
            }
        }

        for (int target = 1; target <= 9; target++) {
            p.settle(target);
            line("psettle", target);
            for (float a : new float[]{0.0F, 0.3F}) {
                for (float night : new float[]{0.0F, 0.6F, 1.0F}) {
                    float rain = night * 0.5F;
                    p.prepare(a, night, rain);
                    line("pprepare", a, night, rain);
                    line("pstate", p.excess, p.limit, p.horizon, p.domes, p.glow, p.strength, p.zenithGlow());
                }
            }

            for (float[] dir : directions()) {
                line("pglow", dir, p.profile(dir[0], dir[1], dir[2]), p.glowAlong(dir[0], dir[1], dir[2]));
            }

            for (int k = 0; k < 36; k++) {
                float way = k * 10.0F * (float)Math.PI / 180.0F;
                float[] dir = new float[]{(float)Math.cos(way) * 0.99F, 0.14106736F * (k % 3), (float)Math.sin(way) * 0.99F};
                line("pglow", dir, p.profile(dir[0], dir[1], dir[2]), p.glowAlong(dir[0], dir[1], dir[2]));
            }
        }

        // The eased class in between whole ones.
        p.settle(1);
        line("psettle", 1);
        p.tick(9);
        line("ptick", 9, (Float)get(p, LightPollution.class, "bortle"), (Float)get(p, LightPollution.class, "oBortle"));
        for (float a : new float[]{0.0F, 0.25F, 0.5F, 0.75F, 1.0F}) {
            p.prepare(a, 1.0F, 0.0F);
            line("pmid", a, p.excess, p.limit, p.horizon, p.domes, p.glow, p.strength);
        }
    }

    // ------------------------------------------------------------------------------------------------ the star field

    static void starField() throws Exception {
        Field turnField = StarField.class.getDeclaredField("TURN");
        turnField.setAccessible(true);
        float[] turn = (float[])turnField.get(null);
        line("turn", turn);

        Method starTurn = StarField.class.getDeclaredMethod("starTurn", float.class);
        starTurn.setAccessible(true);
        Random r = new Random(77L);
        for (int i = 0; i < 400; i++) {
            float sun = i < 360 ? i * 1.0F + (i % 7) * 0.13F : r.nextFloat() * 2000.0F - 1000.0F;
            line("star_turn", sun, (Float)starTurn.invoke(null, sun));
        }

        Method rotationX = StarField.class.getDeclaredMethod("rotationX", float.class, float[].class);
        rotationX.setAccessible(true);
        for (int i = 0; i < 60; i++) {
            float degrees = i * 6.5F - 30.0F;
            float[] m = new float[9];
            rotationX.invoke(null, degrees, m);
            line("rotation", degrees, m);
        }

        // galacticFromWorld, on a field the catalogue never filled.
        StarField field = (StarField)unsafe.allocateInstance(StarField.class);
        Method galactic = StarField.class.getDeclaredMethod("galacticFromWorld");
        galactic.setAccessible(true);
        for (int i = 0; i < 12; i++) {
            float[] galaxy = new float[9];
            for (int k = 0; k < 9; k++) {
                galaxy[k] = r.nextFloat() * 2.0F - 1.0F;
            }

            float[] year = new float[9];
            float[] starDay = new float[9];
            rotationX.invoke(null, r.nextFloat() * 360.0F, year);
            rotationX.invoke(null, r.nextFloat() * 360.0F, starDay);
            set(field, StarField.class, "galaxy", galaxy);
            set(field, StarField.class, "year", year);
            set(field, StarField.class, "starDay", starDay);
            set(field, StarField.class, "galactic", new float[9]);
            galactic.invoke(field);
            line("galactic", galaxy, starDay, year, (float[])get(field, StarField.class, "galactic"));
        }

        for (int i = 0; i < 40; i++) {
            double ra = r.nextDouble() * 360.0;
            double dec = r.nextDouble() * 180.0 - 90.0;
            float sun = r.nextFloat() * 360.0F;
            float drift = r.nextFloat() * 360.0F;
            double[] v = StarField.skyDirection(ra, dec, sun, drift);
            line("sky_direction", ra, dec, sun, drift, v[0], v[1], v[2]);
        }

        for (String name : new String[]{"M31", "m 31", "NGC 224", "ngc0224", "Andromeda Galaxy", "Pleiades", "M45",
            "orion nebula", "Crab", "nebula", "LMC", "Large Magellanic Cloud", "C 14", "xyzzy", "M1", "IC 434"}) {
            Object[] found = StarField.findDeepSky(name);
            if (found == null) {
                line("find", name.replace(' ', '_'), "none");
            } else {
                line("find", name.replace(' ', '_'), ((String)found[0]).replace(' ', '_'), ((String)found[1]).replace(' ', '_'),
                    found[2], found[3], found[4], found[5], found[6]);
            }
        }
    }

    // ------------------------------------------------------------------------------------------------ the catalogues

    static void catalogue() throws Exception {
        Class<?> catalogueClass = Class.forName("net.minecraft.client.renderer.StarCatalogue");
        Constructor<?> make = catalogueClass.getDeclaredConstructor();
        make.setAccessible(true);
        Object stars = make.newInstance();
        int count = (Integer)get(stars, catalogueClass, "count");
        float[] directions = (float[])get(stars, catalogueClass, "directions");
        byte[] colors = (byte[])get(stars, catalogueClass, "colors");
        byte[] looks = (byte[])get(stars, catalogueClass, "looks");
        byte[] milky = (byte[])get(stars, catalogueClass, "milkyWay");
        line("catalogue", count, hash(fnv(directions, count * 3)), hash(fnv(java.util.Arrays.copyOf(colors, count * 4))),
            hash(fnv(java.util.Arrays.copyOf(looks, count * 4))), hash(fnv(milky)));
        for (int i = 0; i < count; i += i < 64 ? 1 : 1013) {
            line("point", i, directions[i * 3], directions[i * 3 + 1], directions[i * 3 + 2],
                colors[i * 4] & 0xFF, colors[i * 4 + 1] & 0xFF, colors[i * 4 + 2] & 0xFF, colors[i * 4 + 3] & 0xFF,
                looks[i * 4] & 0xFF, looks[i * 4 + 1] & 0xFF, looks[i * 4 + 2] & 0xFF, looks[i * 4 + 3] & 0xFF);
        }

        double[] centre = (double[])get(stars, catalogueClass, "centre");
        double[] side = (double[])get(stars, catalogueClass, "side");
        double[] pole = (double[])get(stars, catalogueClass, "pole");
        line("galaxy", centre[0], centre[1], centre[2], side[0], side[1], side[2], pole[0], pole[1], pole[2]);

        Class<?> deepClass = Class.forName("net.minecraft.client.renderer.DeepSkyCatalogue");
        Class<?> thingClass = Class.forName("net.minecraft.client.renderer.DeepSkyCatalogue$Thing");
        Object deep = get(stars, catalogueClass, "deepSky");
        List<?> things = (List<?>)get(deep, deepClass, "things");
        StringBuilder all = new StringBuilder();
        for (Object t : things) {
            all.append(thing(t, thingClass)).append('\n');
        }

        line("deep", things.size(), get(deep, deepClass, "smallCount"), get(deep, deepClass, "largeCount"),
            hash(fnv(all.toString().getBytes(StandardCharsets.UTF_8))), hash(fnv((byte[])get(deep, deepClass, "small"))),
            hash(fnv((byte[])get(deep, deepClass, "large"))));
        for (int i = 0; i < things.size(); i += 97) {
            line("thing", i, thing(things.get(i), thingClass));
        }

        Method list = deepClass.getDeclaredMethod("list", int.class);
        list.setAccessible(true);
        for (int kind = -1; kind < 8; kind++) {
            StringBuilder ids = new StringBuilder();
            for (Object t : (List<?>)list.invoke(deep, kind)) {
                ids.append((String)get(t, thingClass, "id")).append('\n');
            }

            line("list", kind, ((List<?>)list.invoke(deep, kind)).size(), hash(fnv(ids.toString().getBytes(StandardCharsets.UTF_8))));
        }

        // StarField.uploadDeepSky's instances, worked out as it does.
        Method equatorial = catalogueClass.getDeclaredMethod("equatorial", double.class, double.class, double[].class);
        equatorial.setAccessible(true);
        Method eastAndNorth = catalogueClass.getDeclaredMethod("eastAndNorth", double.class, double.class, double[].class);
        eastAndNorth.setAccessible(true);
        java.util.List<Object> drawn = new java.util.ArrayList<>();
        for (Object t : things) {
            if ((Integer)get(t, thingClass, "sheet") == 0) {
                drawn.add(t);
            }
        }

        int smallDrawn = drawn.size();
        for (Object t : things) {
            if ((Integer)get(t, thingClass, "sheet") == 1) {
                drawn.add(t);
            }
        }

        float[] data = new float[drawn.size() * 16];
        double[] c = new double[3];
        double[] ways = new double[6];
        int o = 0;
        for (Object t : drawn) {
            float ra = (Float)get(t, thingClass, "rightAscension");
            float dec = (Float)get(t, thingClass, "declination");
            float tile = (Float)get(t, thingClass, "tile");
            float gain = (Float)get(t, thingClass, "gain");
            int index = (Integer)get(t, thingClass, "index");
            float magnitude = (Float)get(t, thingClass, "magnitude");
            equatorial.invoke(null, ra / 15.0, (double)dec, c);
            eastAndNorth.invoke(null, ra / 15.0, (double)dec, ways);
            data[o++] = (float)c[0];
            data[o++] = (float)c[1];
            data[o++] = (float)c[2];
            data[o++] = (float)Math.toRadians(tile * 0.5);
            data[o++] = (float)ways[0];
            data[o++] = (float)ways[1];
            data[o++] = (float)ways[2];
            data[o++] = gain;
            data[o++] = (float)ways[3];
            data[o++] = (float)ways[4];
            data[o++] = (float)ways[5];
            data[o++] = index;
            data[o++] = Math.max(0.0F, Math.min((magnitude + 1.5F) / 8.0F, 1.0F));
            o += 3;
        }

        line("deep_instances", drawn.size(), smallDrawn, hash(fnv(data, data.length)));
        for (int i = 0; i < drawn.size(); i += 53) {
            float[] row = new float[16];
            System.arraycopy(data, i * 16, row, 0, 16);
            line("instance", i, row);
        }
    }

    /** A deep sky object as one line: what both sides hash. */
    static String thing(Object t, Class<?> thingClass) throws Exception {
        StringBuilder s = new StringBuilder();
        s.append((String)get(t, thingClass, "id")).append('|').append((String)get(t, thingClass, "label")).append('|');
        s.append(String.join(",", (String[])get(t, thingClass, "aliases"))).append('|');
        s.append(get(t, thingClass, "kind"));
        for (String name : new String[]{"rightAscension", "declination", "major", "minor", "angle", "magnitude"}) {
            s.append('|').append(f((Float)get(t, thingClass, name)));
        }

        s.append('|').append(get(t, thingClass, "sheet")).append('|').append(get(t, thingClass, "index"));
        s.append('|').append(f((Float)get(t, thingClass, "tile"))).append('|').append(f((Float)get(t, thingClass, "gain")));
        return s.toString().replace(' ', '_');
    }

    // ------------------------------------------------------------------------------------------------ fakes

    static class FakeMc extends Minecraft {
        FakeMc() {
            super(0, 0, false);
        }

        @Override
        public void onCrash(CrashReport crashReport) {
        }
    }

    /** Never constructed: a level whose light is what the script says, and which prints the sounds played in it. */
    static class FakeLevel extends Level {
        static int light;

        FakeLevel() {
            super(null, null, 0L);
        }

        @Override
        public int getLightColor(int x, int y, int z, int minBlock) {
            return light;
        }

        @Override
        public void playSound(double x, double y, double z, String name, float volume, float pitch) {
            line("sound", name, x, y, z, volume, pitch);
        }
    }

    /** Never constructed: the colour of light at a sky and block level, by a rule the Rust test repeats. */
    static class FakeLight extends WorldLight {
        FakeLight() {
            super(null);
        }

        @Override
        public float[] colorAt(float sky, float block) {
            return new float[]{0.1F + sky * 0.05F, 0.05F + block * 0.06F, 0.2F + sky * 0.01F + block * 0.02F};
        }
    }
}
