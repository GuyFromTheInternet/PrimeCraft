package net.minecraft.client.harness;

import java.nio.ByteBuffer;
import java.util.ArrayList;
import java.util.List;
import java.util.Locale;
import java.util.Random;
import java.util.concurrent.atomic.AtomicInteger;
import java.util.concurrent.atomic.AtomicReference;
import net.minecraft.client.renderer.Tesselator;
import net.minecraft.client.renderer.TileRenderer;
import net.minecraft.client.renderer.gpu.VertexLayout;
import net.minecraft.client.renderer.terrain.BiomeCache;
import net.minecraft.client.renderer.terrain.BufferArena;
import net.minecraft.client.renderer.terrain.QuadSlicer;
import net.minecraft.client.renderer.terrain.SectionVisibility;
import net.minecraft.client.renderer.terrain.TerrainRenderer;
import net.minecraft.client.renderer.terrain.SectionMesh;
import net.minecraft.client.renderer.terrain.SectionMesher;
import net.minecraft.client.renderer.terrain.SectionSnapshot;
import net.minecraft.client.renderer.terrain.TileCopies;
import net.minecraft.world.entity.Mob;
import net.minecraft.world.level.Level;
import net.minecraft.world.level.Region;
import net.minecraft.world.level.biome.BiomeSource;
import net.minecraft.world.level.tile.Tile;
import org.lwjgl.system.MemoryUtil;
import util.Mth;

/**
 * Tests of the renderer's own machinery, run inside the game where the real blocks, world and graphics are: each
 * compares a fast new way of doing something against the plain old way, on the world as it is, and fails on the first
 * difference, describing it.
 *
 * <ul>
 * <li>{@code selftest mesher}: every section round the camera is built the old way (the game's own world through a
 * Region, its shared blocks and tesselator, exactly as Chunk.rebuild did) and the new way (a {@link SectionSnapshot}
 * and a {@link SectionMesher} with copies of the blocks), and the vertices must match to the byte. Then the new way runs
 * again on several threads at once, each section several times, while the game goes on drawing (and so changing its own
 * blocks' shapes): any sharing between threads shows as a difference.
 * <li>{@code selftest biomes}: the colours of grass and leaves from the {@link BiomeCache} must equal the world's own,
 * column by column, to the last bit.
 * <li>{@code selftest scramble}: fills a box with every kind of block in every state at random, for the mesher test to
 * build, with light worked out as the game does.
 * </ul>
 */
final class SelfTestCommands {
    private SelfTestCommands() {
    }

    static void register(CommandRegistry r) {
        r.group("self-tests");
        r.add("selftest",
            "mesher [radius=<sections>] [threads=<n>] [repeat=<n>] | biomes [radius=<chunks>] | scramble <x y z> <size> [seed=<n>] [exclude=<id>,<id>...] | "
                + "arena [ops=<n>] [seed=<n>] | slices [radius=<chunks>] | faceculling on|off|exact [world|shadow] | occlusion on|off | visibility [radius=<chunks>] [random=<n>] [seed=<n>] | shadowlight | terrain | quads <x y z> [within=<blocks>] | memory",
            "Test the renderer's machinery against the plain old way on the world as it is; fails on the first difference. 'mesher' "
                + "builds every section within 'radius' chunks (default 4) of the camera both ways and compares the vertices to the "
                + "byte, then on 'threads' threads at once (default 4), 'repeat' times each (default 3), while the game keeps drawing. "
                + "'biomes' compares grass and leaf colours from the cache with the world's. 'scramble' fills a box with every kind of "
                + "block in every state, at random (raw placement), for 'mesher' to chew on; settle before testing. 'slices' sorts every "
                + "section's solid quads into groups by the way they face and checks them against a plain reckoning of each quad. "
                + "'faceculling' switches leaving out the groups that cannot show on or off, for comparing pictures ('exact' keeps the "
                + "faces edge on to the light in the shadow map, which then comes out the same to the bit). 'shadowlight' "
                + "checks the way the shadow pass took the light to lie against the shadow map's own.",
            (h, a, out) -> {
                String what = a.next("test");
                switch (what.toLowerCase(Locale.ROOT)) {
                    case "mesher": {
                        int radius = a.optionInt("radius", 4);
                        int threads = a.optionInt("threads", 4);
                        int repeat = a.optionInt("repeat", 3);
                        a.end();
                        return mesher(h, out, radius, threads, repeat);
                    }
                    case "biomes": {
                        int radius = a.optionInt("radius", 8);
                        a.end();
                        biomes(h, out, radius);
                        return null;
                    }
                    case "arena": {
                        int ops = a.optionInt("ops", 100000);
                        int seed = a.optionInt("seed", 1);
                        a.end();
                        arena(out, ops, seed);
                        return null;
                    }
                    case "scramble": {
                        int[] p = a.nextBlockPos();
                        int size = a.nextInt("size");
                        int seed = a.optionInt("seed", 1);
                        String exclude = a.option("exclude");
                        a.end();
                        scramble(h, out, p[0], p[1], p[2], size, seed, exclude);
                        return null;
                    }
                    case "slices": {
                        int radius = a.optionInt("radius", 4);
                        a.end();
                        slices(h, out, radius);
                        return null;
                    }
                    case "faceculling": {
                        String state = a.next("on, off or exact").toLowerCase(Locale.ROOT);
                        String pass = a.hasNext() ? a.next("world or shadow").toLowerCase(Locale.ROOT) : "both";
                        a.end();
                        if (!state.equals("on") && !state.equals("off") && !state.equals("exact")) {
                            throw a.bad("on, off or exact", state);
                        }

                        if (!pass.equals("both") && !pass.equals("world") && !pass.equals("shadow")) {
                            throw a.bad("world or shadow", pass);
                        }

                        boolean on = !state.equals("off");
                        if (!pass.equals("shadow")) {
                            TerrainRenderer.faceCulling = on;
                        }

                        if (!pass.equals("world")) {
                            TerrainRenderer.shadowCulling = on;
                            // 'on' leaves out what the game leaves out; 'exact' keeps the faces edge on to the light
                            // whatever the game does (see TerrainRenderer.shadowEdgeOn).
                            if (state.equals("exact")) {
                                TerrainRenderer.shadowEdgeOn = true;
                            } else if (state.equals("on")) {
                                TerrainRenderer.shadowEdgeOn = DEFAULT_EDGE_ON;
                            }
                        }

                        out.line("face culling by groups: world's pass " + (TerrainRenderer.faceCulling ? "on" : "off")
                            + ", shadow map's " + (!TerrainRenderer.shadowCulling ? "off" : TerrainRenderer.shadowEdgeOn ? "on, edge on kept" : "on"));
                        return null;
                    }
                    case "shadowlight": {
                        a.end();
                        shadowLight(h, out);
                        return null;
                    }
                    case "terrain": {
                        a.end();
                        out.line(h.mc.levelRenderer.gatherTerrainStats());
                        return null;
                    }
                    case "quads": {
                        int[] p = a.nextBlockPos();
                        float within = (float)a.optionDouble("within", 1.0);
                        a.end();
                        quads(h, out, p[0], p[1], p[2], within);
                        return null;
                    }
                    case "memory": {
                        a.end();
                        Runtime runtime = Runtime.getRuntime();
                        for (int i = 0; i < 3; i++) {
                            System.gc();
                        }

                        out.line(String.format(Locale.ROOT, "heap after collecting: %.1f MB used of %.1f MB (at most %.1f MB)",
                            (runtime.totalMemory() - runtime.freeMemory()) / 1048576.0, runtime.totalMemory() / 1048576.0, runtime.maxMemory() / 1048576.0));
                        return null;
                    }
                    case "occlusion": {
                        String state = a.next("on or off").toLowerCase(Locale.ROOT);
                        a.end();
                        if (!state.equals("on") && !state.equals("off")) {
                            throw a.bad("on or off", state);
                        }

                        TerrainRenderer.occlusionCulling = state.equals("on");
                        out.line("occlusion culling " + state);
                        return null;
                    }
                    case "visibility": {
                        int radius = a.optionInt("radius", 4);
                        int random = a.optionInt("random", 2000);
                        int seed = a.optionInt("seed", 1);
                        a.end();
                        visibility(h, out, radius, random, seed);
                        return null;
                    }
                    default:
                        throw a.bad("test (mesher, biomes, scramble, arena, slices, faceculling, occlusion, visibility, shadowlight or terrain)", what);
                }
            });
    }

    // ---------------------------------------------------------------- slices

    /** Whether the game keeps the shadow map's faces edge on to the light, as it starts. */
    private static final boolean DEFAULT_EDGE_ON = TerrainRenderer.shadowEdgeOn;

    /** The groups QuadSlicer lays a solid layer out in, as this test reckons them, in order. */
    private static final String[] GROUPS = {"no shadow", "solid +x", "other +x", "other -x", "solid -x", "solid -y", "other -y",
        "other +y", "solid +y", "unaligned", "solid +z", "other +z", "other -z", "solid -z"};
    private static final String[] WAYS = {"+x", "-x", "+y", "-y", "+z", "-z"};

    /**
     * Sorts the solid layer of every section round the camera into groups, and checks the result against this test's
     * own reckoning of each quad: the same quads, each in its group, in the order built within each, the groups where
     * they should start, each way's nearest plane, and which quads solid blocks built (by the blocks the mesher was
     * handed).
     */
    private static void slices(TestHarness h, Reply out, int radius) {
        if (QuadSlicer.SLOTS != GROUPS.length) {
            out.fail("QuadSlicer has " + QuadSlicer.SLOTS + " groups, this test knows " + GROUPS.length);
            return;
        }

        Level level = h.level();
        BiomeCache biomes = new BiomeCache(level.getBiomeSource());
        SectionMesher mesher = new SectionMesher();
        QuadSlicer slicer = new QuadSlicer();
        SectionSnapshot snapshot = new SectionSnapshot();
        final List<Step> steps = new ArrayList<>();
        mesher.trace = (x, y, z, id, layer, before, after) -> steps.add(new Step(x, y, z, id, layer, before, after));
        long[] byGroup = new long[GROUPS.length];
        int sections = 0;
        long quads = 0L;
        try {
            for (int[] s : sectionsAround(h, radius)) {
                steps.clear();
                snapshot.capture(level, s[0] >> 4, s[1] >> 4, s[2] >> 4, biomes);
                SectionMesh mesh = mesher.build(snapshot, s[0], s[1], s[2], TileCopies.generation());
                try {
                    String where = String.format(Locale.ROOT, "section at %d %d %d", s[0], s[1], s[2]);
                    Tesselator.Built layer = mesh.layers[0];
                    if (layer == null || layer.vertexCount == 0) {
                        slicer.slice(mesh);
                        if (mesh.slots != null) {
                            out.fail(where + ": an empty solid layer was sorted into groups");
                            return;
                        }

                        continue;
                    }

                    int n = layer.vertexCount / 4;
                    int quadBytes = 4 * VertexLayout.STRIDE;
                    byte[] before = new byte[n * quadBytes];
                    MemoryUtil.memByteBuffer(MemoryUtil.memAddress0(layer.data), before.length).get(before);
                    // Which quads solid blocks built, by the blocks handed to the block renderer.
                    boolean[] solid = new boolean[n];
                    for (Step step : steps) {
                        if (step.layer == 0) {
                            Tile tile = Tile.tiles[step.id];
                            boolean cube = tile != null && tile.getRenderShape() == 0 && tile.isSolidRender();
                            for (int q = step.before / 4; q < step.after / 4; q++) {
                                solid[q] = cube;
                            }
                        }
                    }

                    if (mesh.solid == null || mesh.solid.length != n) {
                        out.fail(where + ": the mesher marked " + (mesh.solid == null ? "no" : String.valueOf(mesh.solid.length))
                            + " quads as solid or not, of " + n);
                        return;
                    }

                    for (int q = 0; q < n; q++) {
                        if (mesh.solid[q] != solid[q]) {
                            out.fail(where + ": quad " + q + " marked " + (mesh.solid[q] ? "solid" : "not solid") + " by the mesher");
                            return;
                        }
                    }

                    slicer.slice(mesh);
                    byte[] after = new byte[before.length];
                    MemoryUtil.memByteBuffer(MemoryUtil.memAddress0(layer.data), after.length).get(after);
                    int[] group = new int[n];
                    int[] count = new int[GROUPS.length];
                    float[] bounds = new float[6];
                    for (int f = 0; f < 6; f++) {
                        bounds[f] = (f & 1) == 0 ? Float.POSITIVE_INFINITY : Float.NEGATIVE_INFINITY;
                    }

                    ByteBuffer quadsIn = ByteBuffer.wrap(before).order(java.nio.ByteOrder.nativeOrder());
                    List<String> names = java.util.Arrays.asList(GROUPS);
                    for (int q = 0; q < n; q++) {
                        String name = groupOf(quadsIn, q, solid[q]);
                        group[q] = names.indexOf(name);
                        count[group[q]]++;
                        int way = wayOf(name);
                        if (way >= 0) {
                            float plane = quadsIn.getFloat(q * quadBytes + (way >> 1) * 4);
                            bounds[way] = (way & 1) == 0 ? Math.min(bounds[way], plane) : Math.max(bounds[way], plane);
                        }
                    }

                    if (mesh.slots == null) {
                        out.fail(where + ": the solid layer was not sorted into groups");
                        return;
                    }

                    int start = 0;
                    for (int g = 0; g < GROUPS.length; g++) {
                        if (mesh.slots[g] != start || mesh.slots[g + 1] - mesh.slots[g] != count[g]) {
                            out.fail(String.format(Locale.ROOT, "%s: group '%s' starts at %d with %d quads, expected at %d with %d", where,
                                GROUPS[g], mesh.slots[g], mesh.slots[g + 1] - mesh.slots[g], start, count[g]));
                            return;
                        }

                        start += count[g];
                    }

                    // The quads in their groups, in the order built within each.
                    int to = 0;
                    for (int g = 0; g < GROUPS.length; g++) {
                        for (int q = 0; q < n; q++) {
                            if (group[q] != g) {
                                continue;
                            }

                            for (int b = 0; b < quadBytes; b++) {
                                if (after[to * quadBytes + b] != before[q * quadBytes + b]) {
                                    out.fail(String.format(Locale.ROOT, "%s: place %d of the sorted layer should hold quad %d (group '%s'), differs at byte %d",
                                        where, to, q, GROUPS[g], b));
                                    return;
                                }
                            }

                            to++;
                        }
                    }

                    for (int f = 0; f < 6; f++) {
                        if (Float.compare(mesh.bounds[f], bounds[f]) != 0) {
                            out.fail(String.format(Locale.ROOT, "%s: the nearest plane of the %s group is %s, expected %s", where, WAYS[f],
                                mesh.bounds[f], bounds[f]));
                            return;
                        }
                    }

                    for (int g = 0; g < GROUPS.length; g++) {
                        byGroup[g] += count[g];
                    }

                    sections++;
                    quads += n;
                } finally {
                    mesh.free();
                }
            }
        } finally {
            mesher.trace = null;
            mesher.free();
            slicer.free();
        }

        StringBuilder spread = new StringBuilder();
        for (int g = 0; g < GROUPS.length; g++) {
            spread.append(String.format(Locale.ROOT, "%s%s %.1f%%", g == 0 ? "" : ", ", GROUPS[g], quads == 0L ? 0.0 : 100.0 * byGroup[g] / quads));
        }

        out.line(String.format(Locale.ROOT, "ok: %d sections, %d solid quads, each in its group: %s", sections, quads, spread));
    }

    /**
     * Which group a quad belongs in, reckoned plainly: no shadow when all four normals are short of half a unit (as
     * shadow.vsh reads them); else one of the six ways when its corners all lie on one plane across an axis and each of
     * its two triangles (0 1 2, 2 3 0) either has two corners in one place or plainly faces the same way along it, as a
     * solid block's face or another's; else unaligned.
     */
    private static String groupOf(ByteBuffer data, int q, boolean solid) {
        int base = q * 4 * VertexLayout.STRIDE;
        boolean lit = true;
        for (int v = 0; v < 4; v++) {
            int n = base + v * VertexLayout.STRIDE + 24;
            float len = 0.0F;
            for (int i = 0; i < 3; i++) {
                float c = Math.max(data.get(n + i) / 127.0F, -1.0F);
                len += c * c;
            }

            lit &= len < 0.25F;
        }

        if (lit) {
            return "no shadow";
        }

        double[][] p = new double[4][3];
        for (int v = 0; v < 4; v++) {
            for (int i = 0; i < 3; i++) {
                p[v][i] = data.getFloat(base + v * VertexLayout.STRIDE + i * 4);
            }
        }

        for (int axis = 0; axis < 3; axis++) {
            if (p[0][axis] != p[1][axis] || p[0][axis] != p[2][axis] || p[0][axis] != p[3][axis]) {
                continue;
            }

            int[] signs = {triangleSign(p[0], p[1], p[2], axis), triangleSign(p[2], p[3], p[0], axis)};
            int sign = 0;
            for (int t : signs) {
                if (t == 2) {
                    return "unaligned";
                }

                if (t != 0) {
                    if (sign != 0 && t != sign) {
                        return "unaligned";
                    }

                    sign = t;
                }
            }

            if (sign == 0) {
                return "unaligned";
            }

            return (solid ? "solid " : "other ") + (sign > 0 ? "+" : "-") + "xyz".charAt(axis);
        }

        return "unaligned";
    }

    /** A triangle's facing along an axis: 1 or -1, 0 if two corners are one point, 2 if too thin to tell. */
    private static int triangleSign(double[] a, double[] b, double[] c, int axis) {
        if (java.util.Arrays.equals(a, b) || java.util.Arrays.equals(b, c) || java.util.Arrays.equals(c, a)) {
            return 0;
        }

        // The normal's part along the axis, (b - a) x (c - a).
        int u = (axis + 1) % 3;
        int w = (axis + 2) % 3;
        double along = (b[u] - a[u]) * (c[w] - a[w]) - (b[w] - a[w]) * (c[u] - a[u]);
        if (Math.abs(along) < 1.0E-6) {
            return 2;
        }

        return along > 0.0 ? 1 : -1;
    }

    /** The way a group's name faces, as QuadSlicer numbers them (+x 0, -x 1, +y 2, ...), or -1. */
    private static int wayOf(String group) {
        for (int f = 0; f < WAYS.length; f++) {
            if (group.endsWith(" " + WAYS[f])) {
                return f;
            }
        }

        return -1;
    }

    /**
     * Checks the way the last shadow pass took the light to lie (from its model-view) against the shadow map's own:
     * across the sun's path nought exactly, and along y and z the same way.
     */
    private static void shadowLight(TestHarness h, Reply out) {
        float[] l = h.mc.levelRenderer.terrain().lastShadowLight();
        float ly = h.mc.levelRenderer.sunShadow.lightY();
        float lz = h.mc.levelRenderer.sunShadow.lightZ();
        String took = String.format(Locale.ROOT, "%s %s %s, the map's 0 %s %s", l[0], l[1], l[2], ly, lz);
        if (l[0] != 0.0F) {
            out.fail("the shadow pass took the light to lie " + took + ": not exactly across x");
            return;
        }

        // The same way along y and z, but for a part of nought: then either may be a rounding off it (at noon the matrix
        // has the cosine of a right angle, 6e-17).
        if (Math.signum(l[1]) != Math.signum(ly) && Math.abs(l[1] - ly) > 1.0E-6F
            || Math.signum(l[2]) != Math.signum(lz) && Math.abs(l[2] - lz) > 1.0E-6F) {
            out.fail("the shadow pass took the light to lie " + took + ": another way");
            return;
        }

        if (Math.abs(l[1] - ly) > 1.0E-4F || Math.abs(l[2] - lz) > 1.0E-4F) {
            out.fail("the shadow pass took the light to lie " + took + ": too far from it");
            return;
        }

        out.line("ok: the light lies " + took);
    }


    // ---------------------------------------------------------------- quads

    /**
     * Prints the quads the mesher builds, in the section holding block x, y, z, that have a corner within the given
     * distance of that block's least corner: their corners exactly (in blocks, from the world's corner), normals and
     * layer. For finding where faces fail to meet.
     */
    private static void quads(TestHarness h, Reply out, int x, int y, int z, float within) {
        Level level = h.level();
        int x0 = x & ~15;
        int y0 = y & ~15;
        int z0 = z & ~15;
        SectionSnapshot snapshot = new SectionSnapshot();
        snapshot.capture(level, x0 >> 4, y0 >> 4, z0 >> 4, new BiomeCache(level.getBiomeSource()));
        SectionMesher mesher = new SectionMesher();
        SectionMesh mesh = mesher.build(snapshot, x0, y0, z0, TileCopies.generation());
        try {
            int shown = 0;
            for (int l = 0; l < SectionMesh.LAYERS; l++) {
                Tesselator.Built layer = mesh.layers[l];
                if (layer == null) {
                    continue;
                }

                ByteBuffer data = MemoryUtil.memByteBuffer(MemoryUtil.memAddress0(layer.data), layer.vertexCount * VertexLayout.STRIDE)
                    .order(java.nio.ByteOrder.nativeOrder());
                for (int q = 0; q < layer.vertexCount / 4; q++) {
                    boolean near = false;
                    StringBuilder line = new StringBuilder();
                    for (int v = 0; v < 4; v++) {
                        int at = (q * 4 + v) * VertexLayout.STRIDE;
                        float vx = data.getFloat(at) + x0;
                        float vy = data.getFloat(at + 4) + y0;
                        float vz = data.getFloat(at + 8) + z0;
                        near |= Math.abs(vx - x) <= within && Math.abs(vy - y) <= within && Math.abs(vz - z) <= within;
                        line.append(String.format(Locale.ROOT, " (%s %s %s)", vx, vy, vz));
                    }

                    if (near) {
                        int n = (q * 4) * VertexLayout.STRIDE + 24;
                        out.line(String.format(Locale.ROOT, "layer %d quad %d normal %d %d %d:%s", l, q, data.get(n), data.get(n + 1), data.get(n + 2), line));
                        if (++shown >= 60) {
                            out.line("(more not shown)");
                            return;
                        }
                    }
                }
            }
        } finally {
            mesh.free();
            mesher.free();
        }
    }

    // ---------------------------------------------------------------- visibility

    /**
     * Checks which faces of a section connect through it (SectionVisibility) against a plain reckoning, face pair by face
     * pair, by a search from all the open cells of one face for any open cell of the other: for every section round the
     * camera, then for random fills of every density and for walls, holes and corners made on purpose.
     */
    private static void visibility(TestHarness h, Reply out, int radius, int random, int seed) {
        SectionVisibility fast = new SectionVisibility();
        Level level = h.level();
        int sections = 0;
        for (int[] s : sectionsAround(h, radius)) {
            boolean[] blocking = new boolean[4096];
            for (int y = 0; y < 16; y++) {
                for (int z = 0; z < 16; z++) {
                    for (int x = 0; x < 16; x++) {
                        int id = level.getTile(s[0] + x, s[1] + y, s[2] + z);
                        Tile tile = id > 0 ? Tile.tiles[id] : null;
                        blocking[y << 8 | z << 4 | x] = tile != null && tile.getRenderShape() == 0 && tile.isSolidRender();
                    }
                }
            }

            String diff = compareVisibility(fast, blocking);
            if (diff != null) {
                out.fail(String.format(Locale.ROOT, "section at %d %d %d: %s", s[0], s[1], s[2], diff));
                return;
            }

            sections++;
        }

        Random r = new Random(seed);
        for (int n = 0; n < random; n++) {
            boolean[] blocking = new boolean[4096];
            int kind = n % 4;
            if (kind == 0) {
                // Noise of some density.
                float density = r.nextFloat();
                for (int i = 0; i < 4096; i++) {
                    blocking[i] = r.nextFloat() < density;
                }
            } else if (kind == 1) {
                // A full wall across an axis, with a few holes, or none.
                int axis = r.nextInt(3);
                int at = r.nextInt(16);
                for (int a = 0; a < 16; a++) {
                    for (int b = 0; b < 16; b++) {
                        blocking[cellOn(axis, at, a, b)] = true;
                    }
                }

                int holes = r.nextInt(3);
                for (int k = 0; k < holes; k++) {
                    blocking[cellOn(axis, at, r.nextInt(16), r.nextInt(16))] = false;
                }
            } else if (kind == 2) {
                // Two walls meeting at a corner (an L across the section), shutting one corner off.
                int a1 = r.nextInt(3);
                int a2 = (a1 + 1 + r.nextInt(2)) % 3;
                int at1 = r.nextInt(16);
                int at2 = r.nextInt(16);
                for (int u = 0; u < 16; u++) {
                    for (int v = 0; v < 16; v++) {
                        blocking[cellOn(a1, at1, u, v)] = true;
                        blocking[cellOn(a2, at2, u, v)] = true;
                    }
                }

                for (int k = r.nextInt(2); k > 0; k--) {
                    blocking[r.nextInt(4096)] = false;
                }
            } else {
                // A hollow box, open or shut, round random empty space.
                int x0 = r.nextInt(12);
                int y0 = r.nextInt(12);
                int z0 = r.nextInt(12);
                int x1 = x0 + 2 + r.nextInt(16 - x0 - 2);
                int y1 = y0 + 2 + r.nextInt(16 - y0 - 2);
                int z1 = z0 + 2 + r.nextInt(16 - z0 - 2);
                for (int y = 0; y < 16; y++) {
                    for (int z = 0; z < 16; z++) {
                        for (int x = 0; x < 16; x++) {
                            boolean shell = x >= x0 && x <= x1 && y >= y0 && y <= y1 && z >= z0 && z <= z1
                                && (x == x0 || x == x1 || y == y0 || y == y1 || z == z0 || z == z1);
                            blocking[y << 8 | z << 4 | x] = shell || r.nextFloat() < 0.6F && !(x > x0 && x < x1 && y > y0 && y < y1 && z > z0 && z < z1);
                        }
                    }
                }
            }

            String diff = compareVisibility(fast, blocking);
            if (diff != null) {
                out.fail("random section " + n + " (kind " + kind + "): " + diff);
                return;
            }
        }

        out.line(String.format(Locale.ROOT, "ok: %d sections of the world and %d made up, every face pair as a plain search finds it", sections, random));
    }

    /** The cell at place 'at' along an axis (0 x, 1 y, 2 z), a and b along the other two. */
    private static int cellOn(int axis, int at, int a, int b) {
        int x = axis == 0 ? at : a;
        int y = axis == 1 ? at : axis == 0 ? a : b;
        int z = axis == 2 ? at : b;
        return y << 8 | z << 4 | x;
    }

    /** Null if the fast reckoning of which faces connect matches the plain one, else the first pair that does not. */
    private static String compareVisibility(SectionVisibility fast, boolean[] blocking) {
        long got = fast.compute(blocking);
        String[] names = {"down", "up", "north", "south", "west", "east"};
        for (int a = 0; a < 6; a++) {
            boolean[] reached = reachFromFace(blocking, a);
            for (int b = 0; b < 6; b++) {
                boolean expected = false;
                for (int i = 0; i < 4096 && !expected; i++) {
                    expected = reached[i] && onFace(i, b);
                }

                boolean actual = (got >>> a * 6 + b & 1L) != 0;
                if (actual != expected) {
                    return names[a] + " to " + names[b] + " is " + (actual ? "connected" : "not connected") + ", a plain search finds "
                        + (expected ? "a way" : "none");
                }
            }
        }

        return null;
    }

    /** The open cells reachable, through open cells side by side, from the open cells of one face. */
    private static boolean[] reachFromFace(boolean[] blocking, int face) {
        boolean[] reached = new boolean[4096];
        java.util.ArrayDeque<Integer> queue = new java.util.ArrayDeque<>();
        for (int i = 0; i < 4096; i++) {
            if (!blocking[i] && onFace(i, face)) {
                reached[i] = true;
                queue.add(i);
            }
        }

        int[][] steps = {{1, 0, 0}, {-1, 0, 0}, {0, 1, 0}, {0, -1, 0}, {0, 0, 1}, {0, 0, -1}};
        while (!queue.isEmpty()) {
            int i = queue.poll();
            int x = i & 15;
            int z = i >> 4 & 15;
            int y = i >> 8;
            for (int[] d : steps) {
                int nx = x + d[0];
                int ny = y + d[1];
                int nz = z + d[2];
                if (nx < 0 || ny < 0 || nz < 0 || nx > 15 || ny > 15 || nz > 15) {
                    continue;
                }

                int j = ny << 8 | nz << 4 | nx;
                if (!blocking[j] && !reached[j]) {
                    reached[j] = true;
                    queue.add(j);
                }
            }
        }

        return reached;
    }

    /** Whether a cell lies on a face: down, up, north, south, west, east. */
    private static boolean onFace(int i, int face) {
        int x = i & 15;
        int z = i >> 4 & 15;
        int y = i >> 8;
        switch (face) {
            case 0:
                return y == 0;
            case 1:
                return y == 15;
            case 2:
                return z == 0;
            case 3:
                return z == 15;
            case 4:
                return x == 0;
            default:
                return x == 15;
        }
    }


    // ---------------------------------------------------------------- mesher

    /** The sections round the camera that have any block in them, as block corners {x, y, z}. */
    private static List<int[]> sectionsAround(TestHarness h, int radius) {
        Mob camera = h.mc.cameraTargetPlayer;
        int cx = Mth.floor(camera.x) >> 4;
        int cz = Mth.floor(camera.z) >> 4;
        Level level = h.level();
        List<int[]> sections = new ArrayList<>();
        for (int x = cx - radius; x <= cx + radius; x++) {
            for (int z = cz - radius; z <= cz + radius; z++) {
                if (!level.hasChunkAt(x << 4, 64, z << 4)) {
                    continue;
                }

                for (int y = 0; y < 8; y++) {
                    sections.add(new int[]{x << 4, y << 4, z << 4});
                }
            }
        }

        return sections;
    }

    /**
     * Builds a section exactly as Chunk.rebuild did: the game's world through a Region a block wider than the section,
     * its own blocks, the shared tesselator, every block of the layer handed to the block renderer.
     */
    private static SectionMesh buildOldWay(Level level, int x0, int y0, int z0) {
        return buildOldWay(level, x0, y0, z0, null);
    }

    /** One block handed to the block renderer while building, and the vertices built before and after it. */
    static final class Step {
        final int x;
        final int y;
        final int z;
        final int id;
        final int layer;
        final int before;
        final int after;

        Step(int x, int y, int z, int id, int layer, int before, int after) {
            this.x = x;
            this.y = y;
            this.z = z;
            this.id = id;
            this.layer = layer;
            this.before = before;
            this.after = after;
        }
    }

    private static SectionMesh buildOldWay(Level level, int x0, int y0, int z0, List<Step> trace) {
        Tesselator t = Tesselator.instance;
        Region region = new Region(level, x0 - 1, y0 - 1, z0 - 1, x0 + 17, y0 + 17, z0 + 17);
        TileRenderer renderer = new TileRenderer(region);
        SectionMesh mesh = new SectionMesh(x0, y0, z0, TileCopies.generation());
        try {
            buildOldWayInto(mesh, t, region, renderer, x0, y0, z0, trace);
        } catch (RuntimeException e) {
            t.abandon();
            mesh.free();
            throw e;
        }

        return mesh;
    }

    private static void buildOldWayInto(SectionMesh mesh, Tesselator t, Region region, TileRenderer renderer, int x0, int y0, int z0, List<Step> trace) {
        for (int l = 0; l < SectionMesh.LAYERS; l++) {
            boolean nextLayer = false;
            boolean rendered = false;
            boolean started = false;
            for (int y = y0; y < y0 + 16; y++) {
                for (int z = z0; z < z0 + 16; z++) {
                    for (int x = x0; x < x0 + 16; x++) {
                        int id = region.getTile(x, y, z);
                        if (id > 0) {
                            if (!started) {
                                started = true;
                                t.begin();
                                t.offset(-x0, -y0, -z0);
                            }

                            Tile tile = Tile.tiles[id];
                            if (tile.getRenderLayer() != l) {
                                nextLayer = true;
                            } else {
                                int before = t.vertexCount();
                                rendered |= renderer.tesselateInWorld(tile, x, y, z);
                                // Blocks with no shape draw nothing; the new way does not visit them at all.
                                if (trace != null && tile.getRenderShape() != -1) {
                                    trace.add(new Step(x, y, z, id, l, before, t.vertexCount()));
                                }
                            }
                        }
                    }
                }
            }

            if (started) {
                mesh.layers[l] = t.endBuilt();
                t.offset(0.0, 0.0, 0.0);
            } else {
                rendered = false;
            }

            mesh.rendered[l] = rendered;
            if (!nextLayer) {
                break;
            }
        }
    }

    /** Null if the two meshes are the same to the byte, else what differs first. */
    static String difference(SectionMesh expected, SectionMesh actual) {
        if (actual.misses != 0) {
            return actual.misses + " reads beyond the snapshot";
        }

        for (int l = 0; l < SectionMesh.LAYERS; l++) {
            if (expected.rendered[l] != actual.rendered[l]) {
                return "layer " + l + " drawn " + expected.rendered[l] + " vs " + actual.rendered[l];
            }

            Tesselator.Built e = expected.layers[l];
            Tesselator.Built g = actual.layers[l];
            if (e == null || g == null) {
                if (e != g) {
                    return "layer " + l + ": " + (e == null ? "no" : e.vertexCount) + " vertices vs " + (g == null ? "no" : g.vertexCount);
                }

                continue;
            }

            if (e.vertexCount != g.vertexCount || e.mode != g.mode || e.attributes != g.attributes) {
                return String.format(Locale.ROOT, "layer %d: %d vertices (mode %d, attributes %d) vs %d (mode %d, attributes %d)", l,
                    e.vertexCount, e.mode, e.attributes, g.vertexCount, g.mode, g.attributes);
            }

            int bytes = e.vertexCount * VertexLayout.STRIDE;
            long pe = MemoryUtil.memAddress(e.data);
            long pg = MemoryUtil.memAddress(g.data);
            for (int i = 0; i < bytes; i++) {
                if (MemoryUtil.memGetByte(pe + i) != MemoryUtil.memGetByte(pg + i)) {
                    int v = i / VertexLayout.STRIDE;
                    return String.format(Locale.ROOT, "layer %d vertex %d (byte %d): %s vs %s", l, v, i % VertexLayout.STRIDE,
                        describeVertex(e.data, v), describeVertex(g.data, v));
                }
            }
        }

        return null;
    }

    private static String describeVertex(ByteBuffer data, int v) {
        long p = MemoryUtil.memAddress(data) + (long)v * VertexLayout.STRIDE;
        return String.format(Locale.ROOT, "[pos %.5f %.5f %.5f uv %.6f %.6f rgba %08x normal %06x light %08x]",
            MemoryUtil.memGetFloat(p), MemoryUtil.memGetFloat(p + 4), MemoryUtil.memGetFloat(p + 8), MemoryUtil.memGetFloat(p + 12),
            MemoryUtil.memGetFloat(p + 16), MemoryUtil.memGetInt(p + 20), MemoryUtil.memGetInt(p + 24) & 0xFFFFFF, MemoryUtil.memGetInt(p + 28));
    }

    /**
     * Makes the world round the camera stand still for a test: every chunk within radius chunks, and two more, loaded,
     * generated and populated (populating a chunk plants trees into its neighbours, which would else change sections
     * already tested), then the light worked out. Returns how many light updates were left when it gave up (none).
     */
    private static int steady(TestHarness h, int radius) {
        Level level = h.level();
        Mob camera = h.mc.cameraTargetPlayer;
        int cx = Mth.floor(camera.x) >> 4;
        int cz = Mth.floor(camera.z) >> 4;
        for (int pass = 0; pass < 2; pass++) {
            for (int x = cx - radius - 3; x <= cx + radius + 3; x++) {
                for (int z = cz - radius - 3; z <= cz + radius + 3; z++) {
                    level.getChunk(x, z);
                }
            }
        }

        long deadline = System.nanoTime() + 30000000000L;
        while (level.updateLights() && System.nanoTime() < deadline) {
        }

        return level.getPendingLightUpdates();
    }

    private static HarnessCommand.Pending mesher(final TestHarness h, final Reply out, int radius, final int threads, final int repeat) {
        final Level level = h.level();
        int unlit = steady(h, radius);
        if (unlit > 0) {
            out.fail(unlit + " light updates still queued after 30 s; the world is not steady enough to test");
            return null;
        }

        final BiomeCache biomes = new BiomeCache(level.getBiomeSource());
        final List<int[]> sections = sectionsAround(h, radius);
        final int generation = TileCopies.generation();
        // The old way first, on this thread, each result kept to compare against.
        final List<SectionMesh> expected = new ArrayList<>();
        SectionMesher mesher = new SectionMesher();
        long oldNanos = 0L;
        long newNanos = 0L;
        long captureNanos = 0L;
        int quads = 0;
        try {
            for (int[] s : sections) {
                long t0 = System.nanoTime();
                SectionMesh old = buildOldWay(level, s[0], s[1], s[2]);
                long t1 = System.nanoTime();
                SectionSnapshot snapshot = new SectionSnapshot();
                snapshot.capture(level, s[0] >> 4, s[1] >> 4, s[2] >> 4, biomes);
                long t2 = System.nanoTime();
                SectionMesh fresh = mesher.build(snapshot, s[0], s[1], s[2], generation);
                long t3 = System.nanoTime();
                oldNanos += t1 - t0;
                captureNanos += t2 - t1;
                newNanos += t3 - t2;
                String diff = difference(old, fresh);
                fresh.free();
                if (diff != null) {
                    old.free();
                    freeAll(expected);
                    out.line(String.format(Locale.ROOT, "section at %d %d %d differs: %s", s[0], s[1], s[2], diff));
                    out.fail(diagnose(level, biomes, s, generation));
                    return null;
                }

                for (int l = 0; l < SectionMesh.LAYERS; l++) {
                    if (old.layers[l] != null) {
                        quads += old.layers[l].vertexCount / 4;
                    }
                }

                expected.add(old);
            }
        } finally {
            mesher.free();
        }

        out.printf("%d sections, %d quads: the same both ways on the game thread (old way %.3f ms a section, new way %.3f ms + %.3f ms to copy the world)",
            sections.size(), quads, oldNanos / 1.0E6 / Math.max(1, sections.size()), newNanos / 1.0E6 / Math.max(1, sections.size()),
            captureNanos / 1.0E6 / Math.max(1, sections.size()));
        if (threads <= 0) {
            freeAll(expected);
            return null;
        }

        // Then the new way on several threads at once, from snapshots taken now, while the game goes on drawing.
        final List<SectionSnapshot[]> snapshots = new ArrayList<>();
        for (int[] s : sections) {
            SectionSnapshot[] copies = new SectionSnapshot[threads];
            for (int i = 0; i < threads; i++) {
                copies[i] = new SectionSnapshot();
                copies[i].capture(level, s[0] >> 4, s[1] >> 4, s[2] >> 4, biomes);
            }

            snapshots.add(copies);
        }

        final AtomicReference<String> failure = new AtomicReference<>();
        final AtomicReference<int[]> failedSection = new AtomicReference<>();
        final AtomicInteger done = new AtomicInteger();
        final AtomicInteger built = new AtomicInteger();
        final long started = System.nanoTime();
        final Thread[] workers = new Thread[threads];
        for (int i = 0; i < threads; i++) {
            final int index = i;
            workers[i] = new Thread(() -> {
                SectionMesher own = new SectionMesher();
                try {
                    for (int round = 0; round < repeat && failure.get() == null; round++) {
                        // Each thread takes the sections in its own order, so they meet in different places.
                        Random order = new Random(index * 31L + round);
                        int n = sections.size();
                        int startAt = n == 0 ? 0 : order.nextInt(n);
                        for (int k = 0; k < n && failure.get() == null; k++) {
                            int j = (startAt + k * (index * 2 + 1)) % n;
                            int[] s = sections.get(j);
                            SectionMesh fresh = own.build(snapshots.get(j)[index], s[0], s[1], s[2], generation);
                            String diff = difference(expected.get(j), fresh);
                            fresh.free();
                            built.incrementAndGet();
                            if (diff != null && failure.compareAndSet(null, String.format(Locale.ROOT, "thread %d, round %d: section at %d %d %d differs: %s",
                                index, round, s[0], s[1], s[2], diff))) {
                                failedSection.set(s);
                            }
                        }
                    }
                } catch (Throwable t) {
                    failure.compareAndSet(null, "thread " + index + " threw " + t);
                    t.printStackTrace(System.out);
                } finally {
                    own.free();
                    done.incrementAndGet();
                }
            }, "Selftest mesher " + i);
            workers[i].setDaemon(true);
            workers[i].start();
        }

        return new HarnessCommand.Pending() {
            int frames;

            public boolean poll(TestHarness hh, Reply o) {
                this.frames++;
                if (done.get() < threads) {
                    return false;
                }

                freeAll(expected);
                String f = failure.get();
                if (f != null) {
                    o.line(f);
                    int[] at = failedSection.get();
                    o.fail(at != null ? "on the game thread again: " + diagnose(level, biomes, at, generation) : f);
                } else {
                    o.printf("%d builds on %d threads at once, %d each, while %d frames were drawn: all the same (%.1f ms)",
                        built.get(), threads, repeat, this.frames, (System.nanoTime() - started) / 1.0E6);
                }

                return true;
            }

            public boolean busy() {
                return true;
            }
        };
    }

    /** Builds a section both ways again, block by block, and names the first block whose vertices differ. */
    private static String diagnose(Level level, BiomeCache biomes, int[] s, int generation) {
        List<Step> oldSteps = new ArrayList<>();
        final List<Step> newSteps = new ArrayList<>();
        SectionMesh old = buildOldWay(level, s[0], s[1], s[2], oldSteps);
        SectionMesher mesher = new SectionMesher();
        final SectionSnapshot snapshot = new SectionSnapshot();
        final String[] missedBy = new String[1];
        mesher.trace = (x, y, z, id, layer, before, after) -> {
            newSteps.add(new Step(x, y, z, id, layer, before, after));
            if (missedBy[0] == null && snapshot.misses() > 0) {
                missedBy[0] = describeBlock(level, new Step(x, y, z, id, layer, before, after)) + " read " + snapshot.firstMiss()
                    + ", beyond the copy of the world";
            }
        };
        snapshot.capture(level, s[0] >> 4, s[1] >> 4, s[2] >> 4, biomes);
        SectionMesh fresh = mesher.build(snapshot, s[0], s[1], s[2], generation);
        mesher.free();
        if (missedBy[0] != null) {
            old.free();
            fresh.free();
            return missedBy[0];
        }

        try {
            int n = Math.min(oldSteps.size(), newSteps.size());
            for (int i = 0; i < n; i++) {
                Step o = oldSteps.get(i);
                Step g = newSteps.get(i);
                if (o.x != g.x || o.y != g.y || o.z != g.z || o.layer != g.layer) {
                    return String.format(Locale.ROOT, "block %d: the old way drew %d %d %d next, the new way %d %d %d", i, o.x, o.y, o.z, g.x, g.y, g.z);
                }

                String what = describeBlock(level, o);
                if (o.after - o.before != g.after - g.before || o.before != g.before) {
                    return String.format(Locale.ROOT, "%s: the old way built vertices %d to %d, the new way %d to %d", what, o.before, o.after,
                        g.before, g.after);
                }

                Tesselator.Built eb = old.layers[o.layer];
                Tesselator.Built gb = fresh.layers[g.layer];
                for (int v = o.before; v < o.after; v++) {
                    long pe = MemoryUtil.memAddress(eb.data) + (long)v * VertexLayout.STRIDE;
                    long pg = MemoryUtil.memAddress(gb.data) + (long)v * VertexLayout.STRIDE;
                    for (int b = 0; b < VertexLayout.STRIDE; b++) {
                        if (MemoryUtil.memGetByte(pe + b) != MemoryUtil.memGetByte(pg + b)) {
                            return String.format(Locale.ROOT, "%s, its vertex %d of %d: %s vs %s", what, v - o.before, o.after - o.before,
                                describeVertex(eb.data, v), describeVertex(gb.data, v));
                        }
                    }
                }
            }

            return String.format(Locale.ROOT, "no block differs alone: the old way drew %d blocks, the new way %d", oldSteps.size(), newSteps.size());
        } finally {
            old.free();
            fresh.free();
        }
    }

    private static String describeBlock(Level level, Step step) {
        Tile tile = Tile.tiles[step.id];
        return String.format(Locale.ROOT, "block %d %d %d (%s, id %d, data %d, render shape %d; the game's own block's shape now %.4f %.4f %.4f to %.4f %.4f %.4f)",
            step.x, step.y, step.z, tile.getDescriptionId(), step.id, level.getData(step.x, step.y, step.z), tile.getRenderShape(), tile.xx0, tile.yy0,
            tile.zz0, tile.xx1, tile.yy1, tile.zz1);
    }

    private static void freeAll(List<SectionMesh> meshes) {
        for (SectionMesh m : meshes) {
            m.free();
        }

        meshes.clear();
    }

    // ---------------------------------------------------------------- biomes

    private static void biomes(TestHarness h, Reply out, int radius) {
        Level level = h.level();
        BiomeSource world = level.getBiomeSource();
        BiomeCache cache = new BiomeCache(world);
        Mob camera = h.mc.cameraTargetPlayer;
        int cx = Mth.floor(camera.x) >> 4;
        int cz = Mth.floor(camera.z) >> 4;
        // The cache's keys spread over its table: a bin of eight becomes a tree, slow to look up from many threads.
        for (int[] area : new int[][]{{cx, cz, 32}, {0, 0, 64}, {-30000, 30000, 40}}) {
            int worst = BiomeCache.worstBin(area[0], area[1], area[2]);
            if (worst >= 8) {
                out.fail(String.format(Locale.ROOT, "%d of the cache's keys round chunk %d %d share a bin of its table (8 make it a tree)",
                    worst, area[0], area[1]));
                return;
            }
        }

        int columns = 0;
        for (int x = (cx - radius) << 4; x < (cx + radius + 1) << 4; x++) {
            for (int z = (cz - radius) << 4; z < (cz + radius + 1) << 4; z++) {
                world.getBiomeBlock(x, z, 1, 1);
                double t = world.temperatures[0];
                double d = world.downfalls[0];
                double ct = cache.temperature(x, z);
                double cd = cache.downfall(x, z);
                if (Double.doubleToRawLongBits(t) != Double.doubleToRawLongBits(ct) || Double.doubleToRawLongBits(d) != Double.doubleToRawLongBits(cd)) {
                    out.fail(String.format(Locale.ROOT, "column %d %d: temperature %s downfall %s from the world, %s %s from the cache", x, z, t, d, ct, cd));
                    return;
                }

                if (level.getGrassColor(x, z) != cache.grassColor(x, z) || level.getFoliageColor(x, z) != cache.foliageColor(x, z)) {
                    out.fail(String.format(Locale.ROOT, "column %d %d: colours differ", x, z));
                    return;
                }

                columns++;
            }
        }

        out.printf("%d columns: temperature, downfall and colours the same to the bit", columns);
    }

    // ---------------------------------------------------------------- arena

    /**
     * Takes and gives back ranges of a {@link BufferArena} at random, growing it now and then, and checks every answer
     * against a plain model of which units are taken: a range given out must be free and the best fit (the smallest
     * free stretch that holds it, from its start); a refusal must mean no free stretch is big enough; and the free
     * stretches must always be the same in both.
     */
    private static void arena(Reply out, int ops, int seed) {
        Random random = new Random(seed);
        int capacity = 4096;
        BufferArena arena = new BufferArena(capacity);
        boolean[] taken = new boolean[1 << 20];
        List<long[]> live = new ArrayList<>();
        int allocations = 0;
        int refusals = 0;
        int frees = 0;
        int grows = 0;
        for (int op = 0; op < ops; op++) {
            int kind = random.nextInt(100);
            // Grows now and then up to 16k units: the model checks every unit for every request.
            if (kind < 1 && capacity < 16384) {
                int newCapacity = capacity + 1 + random.nextInt(capacity);
                arena.grow(newCapacity);
                capacity = newCapacity;
                grows++;
            } else if (kind < 55 || live.isEmpty()) {
                // Mostly small sizes, now and then a big one, as sections are.
                int size = random.nextInt(10) == 0 ? 1 + random.nextInt(capacity) : 1 + random.nextInt(64);
                long start = arena.allocate(size);
                // The model: every maximal free stretch.
                int best = -1;
                int bestLength = Integer.MAX_VALUE;
                for (int i = 0; i < capacity; ) {
                    if (taken[i]) {
                        i++;
                        continue;
                    }

                    int j = i;
                    while (j < capacity && !taken[j]) {
                        j++;
                    }

                    int length = j - i;
                    if (length >= size && (length < bestLength || length == bestLength && i < best)) {
                        best = i;
                        bestLength = length;
                    }

                    i = j;
                }

                if (start < 0) {
                    if (best >= 0) {
                        out.fail(String.format(Locale.ROOT, "op %d: refused %d units, but %d free from %d", op, size, bestLength, best));
                        return;
                    }

                    refusals++;
                } else {
                    if (best < 0) {
                        out.fail(String.format(Locale.ROOT, "op %d: gave %d units at %d, but no free stretch is that big", op, size, start));
                        return;
                    }

                    // The stretch it came from must be a best fit (equal sizes may be picked either way) and start there.
                    int from = (int)start;
                    while (from > 0 && !taken[from - 1]) {
                        from--;
                    }

                    int to = (int)start;
                    while (to < capacity && !taken[to]) {
                        to++;
                    }

                    if (from != start || to - from != bestLength) {
                        out.fail(String.format(Locale.ROOT, "op %d: gave %d units at %d from a free stretch %d+%d, the best fit is %d long",
                            op, size, start, from, to - from, bestLength));
                        return;
                    }

                    for (int i = 0; i < size; i++) {
                        taken[(int)start + i] = true;
                    }

                    live.add(new long[]{start, size});
                    allocations++;
                }
            } else {
                long[] range = live.remove(random.nextInt(live.size()));
                arena.free(range[0], range[1]);
                for (int i = 0; i < range[1]; i++) {
                    taken[(int)range[0] + i] = false;
                }

                frees++;
            }

            if (op % 1000 == 0 || op == ops - 1) {
                arena.verify();
                long used = 0;
                int stretches = 0;
                for (int i = 0; i < capacity; i++) {
                    if (taken[i]) {
                        used++;
                    } else if (i == 0 || taken[i - 1]) {
                        stretches++;
                    }
                }

                if (used != arena.used() || stretches != arena.freeRanges() || arena.capacity() != capacity) {
                    out.fail(String.format(Locale.ROOT, "op %d: arena says %d used in %d free stretches of %d, the model %d in %d of %d",
                        op, arena.used(), arena.freeRanges(), arena.capacity(), used, stretches, capacity));
                    return;
                }
            }
        }

        // Everything given back must leave one free stretch the size of the whole.
        for (long[] range : live) {
            arena.free(range[0], range[1]);
        }

        arena.verify();
        if (arena.used() != 0 || arena.freeRanges() != 1 || arena.largestFree() != capacity) {
            out.fail("after giving everything back: " + arena.used() + " used, " + arena.freeRanges() + " free stretches");
            return;
        }

        out.printf("%d operations: %d ranges given, %d refused, %d given back, %d growths; every answer as the model has it",
            ops, allocations, refusals, frees, grows);
    }

    // ---------------------------------------------------------------- scramble

    /**
     * Fills the box from x, y, z, size blocks a side, with blocks of every kind in every state at random, placed raw (no
     * reactions), so that the mesher meets every shape beside every other: stairs on fences, water against glass, doors
     * half in the box, rails on slopes, levers on every face. Light is worked out as the game does.
     */
    private static void scramble(TestHarness h, Reply out, int x0, int y0, int z0, int size, int seed, String exclude) {
        if (size < 1 || size > 64) {
            throw new HarnessException("size must be 1 to 64");
        }

        Level level = h.level();
        // Held still from here on: the world would react to blocks in states it never makes (a piston facing nowhere
        // crashes when told of a neighbour), and the test is of drawing them, not of what they do. Freezing a world that
        // ran, it starts the animated textures over and settles the torches' flicker, as 'freeze on' does, so that the
        // pictures taken of it do not depend on how long it ran.
        if (!h.worldFrozen) {
            h.worldFrozen = true;
            h.restartAnimations();
            h.mc.gameRenderer.atmosphere.settle();
        }
        int[] excluded = new int[2];
        List<int[]> states = drawableStates(level, x0, Math.min(y0 + size + 4, 120), z0, excluded);
        // Blocks left out on request: those whose look changes from run to run (fire's flames), for pictures to compare.
        if (exclude != null) {
            java.util.Set<Integer> ids = new java.util.HashSet<>();
            for (String id : exclude.split(",")) {
                ids.add(Integer.parseInt(id.trim()));
            }

            states.removeIf(state -> ids.contains(state[0]));
        }
        Random random = new Random(seed);
        int placed = 0;
        for (int x = x0; x < x0 + size; x++) {
            for (int y = Math.max(y0, 1); y < Math.min(y0 + size, 127); y++) {
                for (int z = z0; z < z0 + size; z++) {
                    // A third air, so that faces show and light gets in; the rest any block in any state it can be drawn in.
                    int[] state = random.nextInt(3) == 0 ? new int[]{0, 0} : states.get(random.nextInt(states.size()));
                    level.setTileAndDataRaw(x, y, z, state[0], state[1]);
                    placed++;
                }
            }
        }

        out.printf("placed %d blocks in %d states the game draws the same every time (left out: %d that crash its renderer, %d that draw "
            + "with whatever shape was left before; the game never makes either); world held still", placed, states.size(), excluded[0], excluded[1]);
    }

    /**
     * Every block in every data value the game's own block renderer draws, and draws the same whatever it drew before,
     * found by drawing each alone, the old way, at x, y, z (which is left as air). Some values are never made by the
     * game: some crash its renderer (a piston facing a seventh way), and some set no shape of their own (a button facing
     * up), so they take whatever shape the last block of their kind left, on whichever thread draws them. Those are left
     * out; the counts are reported.
     */
    private static List<int[]> drawableStates(Level level, int x, int y, int z, int[] excluded) {
        List<int[]> states = new ArrayList<>();
        int sx = x & ~15;
        int sy = y & ~15;
        int sz = z & ~15;
        // The section's first corner: blocks are drawn bottom to top, row by row, so nothing in the section is drawn
        // before the block put there, and nothing can set its shape first. Whatever was there is put back after.
        x = sx;
        y = sy;
        z = sz;
        int oldId = level.getTile(x, y, z);
        int oldData = level.getData(x, y, z);
        for (int id = 1; id < Tile.tiles.length; id++) {
            Tile tile = Tile.tiles[id];
            if (tile == null) {
                continue;
            }

            double[] shape = {tile.xx0, tile.yy0, tile.zz0, tile.xx1, tile.yy1, tile.zz1};
            for (int data = 0; data < 16; data++) {
                level.setTileAndDataRaw(x, y, z, id, data);
                try {
                    // Drawn after two different shapes were left on the block: the same both times, or it depends on
                    // what was drawn before it.
                    tile.setShape(0.11F, 0.13F, 0.17F, 0.71F, 0.73F, 0.77F);
                    SectionMesh first = buildOldWay(level, sx, sy, sz);
                    tile.setShape(0.21F, 0.23F, 0.27F, 0.61F, 0.63F, 0.67F);
                    SectionMesh second = buildOldWay(level, sx, sy, sz);
                    boolean same = difference(first, second) == null;
                    first.free();
                    second.free();
                    if (same) {
                        states.add(new int[]{id, data});
                    } else {
                        excluded[1]++;
                    }
                } catch (RuntimeException e) {
                    excluded[0]++;
                } finally {
                    tile.xx0 = shape[0];
                    tile.yy0 = shape[1];
                    tile.zz0 = shape[2];
                    tile.xx1 = shape[3];
                    tile.yy1 = shape[4];
                    tile.zz1 = shape[5];
                }
            }
        }

        level.setTileAndDataRaw(x, y, z, oldId, oldData);
        return states;
    }
}
