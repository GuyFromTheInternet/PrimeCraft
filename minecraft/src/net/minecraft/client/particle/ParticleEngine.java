package net.minecraft.client.particle;

import java.util.ArrayList;
import java.util.Arrays;
import java.util.List;
import java.util.Locale;
import java.util.Map;
import java.util.Random;
import java.util.TreeMap;
import net.minecraft.client.renderer.Tesselator;
import net.minecraft.client.renderer.Textures;
import net.minecraft.client.renderer.Wind;
import net.minecraft.client.renderer.gpu.RenderSystem;
import net.minecraft.client.renderer.texture.TextureAtlas;
import net.minecraft.world.entity.Entity;
import net.minecraft.world.level.Level;
import net.minecraft.world.level.material.Material;
import net.minecraft.world.level.tile.Tile;
import net.minecraft.world.phys.Vec3;
import util.Mth;

public class ParticleEngine {
    protected Level level;
    private List<Particle>[] particles = new List[4];
    private Textures textures;
    private Random random = new Random();
    /** The wind the particles drift in, as the ground and the blocks round each leave it (see {@link Particle#drift}). */
    private final LocalWind air;
    /** The particles that face the camera, in the order to draw them: see {@link #sort}. */
    private long[] order = new long[256];
    /** The way the camera looks, for the particles that face it: see {@link #face}. */
    private float xa;
    private float ya;
    private float za;
    private float xa2;
    private float za2;
    /** In an entry of {@link #order}: the particle is soft (see {@link Particle#soft}). */
    private static final int SOFT = 1 << 30;
    /** The ticks the particles have moved on, to tell how long ago the last block was looked at. */
    private long ticks;
    /**
     * The last block looked at to break into chips (see {@link #surface}), where it is, its id and data, and when: kept for
     * the blows that follow on it, one each tick, and the chips it breaks into when the last of them breaks it.
     */
    private TileSurface lastSurface;
    private int lastX;
    private int lastY;
    private int lastZ;
    private int lastId;
    private int lastData;
    private long lastAt;

    public ParticleEngine(Level level, Textures textures, Wind wind) {
        if (level != null) {
            this.level = level;
        }

        this.textures = textures;
        this.air = wind == null ? null : new LocalWind(wind);

        for (int i = 0; i < 4; i++) {
            this.particles[i] = new ArrayList<>();
        }
    }

    public void add(Particle p) {
        int t = p.getParticleTexture();
        if (this.particles[t].size() >= 4000) {
            this.particles[t].remove(0);
        }

        this.particles[t].add(p);
    }

    /** Moves the particles on a tick, each on the wind first; drops those that have gone (see {@link Particle#remove}). */
    public void tick() {
        this.ticks++;
        if (this.air != null) {
            this.air.tick(this.level);
        }

        for (int tt = 0; tt < 4; tt++) {
            for (int i = 0; i < this.particles[tt].size(); i++) {
                Particle p = this.particles[tt].get(i);
                p.drift(this.air);
                p.tick();
                if (p.ended()) {
                    this.particles[tt].remove(i--);
                }
            }
        }
    }

    /**
     * Draws the particles that face the camera, before the water: the solid ones, farthest first. Each is a flat square
     * facing the way the camera looks, so two that are as far off (a torch's flame and the smoke that rises from the same
     * spot, or the chips of a block being broken, all as far out from its face) lie in one plane; tested against each
     * other's depth, which of them shows would change from pixel to pixel and from frame to frame. So they are drawn
     * without leaving their depth, farthest first, the nearer over the farther, and tested only against the world's; then
     * their depth is left where they are, colour aside, so that water and rain drawn after them go behind them. The soft
     * ones under the water, or all of them while the camera is in water, are drawn with them, leaving no depth, so that
     * the water drawn over them hides them as it should; the rest are drawn over the water (see {@link #renderSoft}).
     */
    public void render(Entity player, float a) {
        this.face(player, a);
        boolean under = player.isUnderLiquid(Material.water);
        int count = this.sort(player, a, false, under);
        if (count == 0) {
            return;
        }

        boolean blend = RenderSystem.isBlend();
        RenderSystem.enableBlend();
        RenderSystem.blendFunc(770, 771);
        RenderSystem.depthMask(false);
        this.draw(count, a, false, true);
        RenderSystem.depthMask(true);
        RenderSystem.disableBlend();
        RenderSystem.colorMask(false, false, false, false);
        this.draw(count, a, true, false);
        RenderSystem.colorMask(true, true, true, true);
        if (blend) {
            RenderSystem.enableBlend();
        }
    }

    /**
     * Draws the soft particles, those that thin away as they go (smoke, dust, falling leaves), over the water, farthest
     * first: drawn before it like the rest, one fading in front of the water would either leave a hole in it (where it
     * left its depth) or be hidden behind it (where it did not). Then their depth is left where they are mostly there,
     * for the rain and the snow drawn after them. Those under the water, and all of them while the camera is in water,
     * were drawn before the water ({@link #render}).
     */
    public void renderSoft(Entity player, float a) {
        if (player.isUnderLiquid(Material.water)) {
            return;
        }

        this.face(player, a);
        int count = this.sort(player, a, true, false);
        if (count == 0) {
            return;
        }

        RenderSystem.enableBlend();
        RenderSystem.blendFunc(770, 771);
        RenderSystem.depthMask(false);
        this.draw(count, a, false, true);
        RenderSystem.depthMask(true);
        RenderSystem.disableBlend();
        RenderSystem.colorMask(false, false, false, false);
        RenderSystem.alphaThreshold(0.5F);
        this.draw(count, a, false, false);
        RenderSystem.alphaThreshold(0.1F);
        RenderSystem.colorMask(true, true, true, true);
        RenderSystem.enableBlend();
    }

    /** Takes the way the camera looks, for the particles that face it, and where it is, for where they are drawn. */
    private void face(Entity player, float a) {
        this.xa = Mth.cos(player.yRot * (float) Math.PI / 180.0F);
        this.za = Mth.sin(player.yRot * (float) Math.PI / 180.0F);
        this.xa2 = -this.za * Mth.sin(player.xRot * (float) Math.PI / 180.0F);
        this.za2 = this.xa * Mth.sin(player.xRot * (float) Math.PI / 180.0F);
        this.ya = Mth.cos(player.xRot * (float) Math.PI / 180.0F);
        Particle.xOff = player.xOld + (player.x - player.xOld) * a;
        Particle.yOff = player.yOld + (player.y - player.yOld) * a;
        Particle.zOff = player.zOld + (player.z - player.zOld) * a;
    }

    /**
     * Puts the particles that face the camera in the order to draw them in, farthest first along the way the camera
     * looks (they all face that way); those as far off in the order they were added. Over the water (overWater) the soft
     * ones above it; before it the rest, and every one of them while the camera is under water (under). Returns how many.
     */
    private int sort(Entity player, float a, boolean overWater, boolean under) {
        float yaw = player.yRot * (float) Math.PI / 180.0F;
        float pitch = player.xRot * (float) Math.PI / 180.0F;
        float fx = -Mth.sin(yaw) * Mth.cos(pitch);
        float fy = -Mth.sin(pitch);
        float fz = Mth.cos(yaw) * Mth.cos(pitch);
        int count = 0;
        for (int tt = 0; tt < 3; tt++) {
            count += this.particles[tt].size();
        }

        if (this.order.length < count) {
            this.order = new long[Math.max(count, this.order.length * 2)];
        }

        int n = 0;
        for (int tt = 0; tt < 3; tt++) {
            List<Particle> list = this.particles[tt];
            for (int i = 0; i < list.size(); i++) {
                Particle p = list.get(i);
                boolean over = p.soft && !p.submerged && !under;
                if (over != overWater) {
                    continue;
                }

                float depth = (float)((p.xo + (p.x - p.xo) * a - Particle.xOff) * fx
                    + (p.yo + (p.y - p.yo) * a - Particle.yOff) * fy
                    + (p.zo + (p.z - p.zo) * a - Particle.zOff) * fz);
                // Nearer first as numbers go, so the negated depth; its bits turned so that they sort as the float does.
                int bits = Float.floatToIntBits(-depth);
                bits ^= bits >> 31 & 0x7FFFFFFF;
                int entry = tt << 24 | i | (p.soft ? SOFT : 0);
                this.order[n++] = (long)bits << 32 | (long)entry & 0xFFFFFFFFL;
            }
        }

        Arrays.sort(this.order, 0, n);
        return n;
    }

    /**
     * Draws the particles in the order sorted, each with its own atlas bound, as one draw for each run of them; but for
     * the soft ones if solidOnly (their depth is not left before the water). In colour, a soft one is drawn down to its
     * faintest, as it thins away to nothing and is not to be cut off at a tenth; a solid one, as ever, from a tenth.
     */
    private void draw(int count, float a, boolean solidOnly, boolean colour) {
        Tesselator t = Tesselator.instance;
        int bound = -1;
        int cut = -1;
        for (int k = 0; k < count; k++) {
            int low = (int)this.order[k];
            boolean soft = (low & SOFT) != 0;
            if (solidOnly && soft) {
                continue;
            }

            int tt = low >>> 24 & 3;
            int softCut = soft ? 1 : 0;
            if (tt != bound || colour && softCut != cut) {
                if (bound >= 0) {
                    t.end();
                }

                if (colour && softCut != cut) {
                    RenderSystem.alphaThreshold(soft ? 0.004F : 0.1F);
                    cut = softCut;
                }

                if (tt == 0) {
                    this.textures.bindParticleAtlas();
                } else if (tt == 1) {
                    this.textures.bindBlockAtlas();
                } else {
                    this.textures.bindItemAtlas();
                }

                bound = tt;
                t.begin();
            }

            this.particles[tt].get(low & 0xFFFFFF).render(t, a, this.xa, this.ya, this.za, this.xa2, this.za2);
        }

        if (bound >= 0) {
            t.end();
        }

        if (colour) {
            RenderSystem.alphaThreshold(0.1F);
        }
    }

    public void renderLit(Entity player, float a) {
        byte tt = 3;
        if (this.particles[tt].size() != 0) {
            Tesselator t = Tesselator.instance;

            for (int i = 0; i < this.particles[tt].size(); i++) {
                Particle p = this.particles[tt].get(i);
                p.render(t, a, 0.0F, 0.0F, 0.0F, 0.0F, 0.0F);
            }
        }
    }

    public void setLevel(Level level) {
        this.level = level;
        this.lastSurface = null;

        for (int tt = 0; tt < 4; tt++) {
            this.particles[tt].clear();
        }
    }

    /**
     * Breaks a block into chips, as it is broken: the block of the id and data given at x, y, z, which may be there still
     * or gone already. It breaks into chips of what can be seen of it, as many as it shows surface for and from where they
     * are on it, each showing the texture there (see {@link TileSurface}). They fly out from the middle of what it was made
     * of, and every way at random besides, as the game's chips always have, as fast as the blow that broke it comes back
     * off its stuff (see {@link TerrainParticle#BLOW}): a stone bursts, earth crumbles, leaves fall apart.
     */
    public void destroy(int x, int y, int z, int tid, int data) {
        Tile tile = tid > 0 ? Tile.tiles[tid] : null;
        if (tile == null) {
            return;
        }

        TileSurface surface = this.surface(x, y, z, tile, data);
        int n = surface.chips(this.random);
        float burst = TerrainParticle.burst(tile.material);
        for (int i = 0; i < n; i++) {
            TileSurface.Piece piece = surface.piece(i, n, TerrainParticle.HALF_WIDTH, this.random);
            if (piece == null) {
                return;
            }

            double dx = piece.x - surface.midX() + (this.random.nextFloat() * 2.0F - 1.0F) * 0.4F;
            double dy = piece.y - surface.midY() + (this.random.nextFloat() * 2.0F - 1.0F) * 0.4F;
            double dz = piece.z - surface.midZ() + (this.random.nextFloat() * 2.0F - 1.0F) * 0.4F;
            double speed = burst * (this.random.nextFloat() + this.random.nextFloat() + 1.0F) * 0.5F / Math.max(Math.sqrt(dx * dx + dy * dy + dz * dz), 1.0E-6);
            this.add(new TerrainParticle(this.level, x + piece.x, y + piece.y, z + piece.z, dx * speed, dy * speed, dz * speed, tile, piece));
        }
    }

    /** Knocks a chip off a block where it is struck, somewhere on its face: see {@link #crack(int, int, int, int, Vec3)}. */
    public void crack(int x, int y, int z, int face) {
        this.crack(x, y, z, face, null);
    }

    /**
     * Knocks a chip off the block at x, y, z with a blow on the face given (one of the six of a block): from about where
     * the blow lands (hit, on the face of the block's shape; anywhere on it if null), within about a chip of it, just out in
     * front of the face, as the game's chips always have been. It shows the texture of the nearest place there that can
     * be seen (see {@link TileSurface#struck}), and flies out of the face toward whoever struck it, and every way at
     * random besides, as fast as the blow comes back off the block's stuff (see {@link TerrainParticle#BLOW}).
     */
    public void crack(int x, int y, int z, int face, Vec3 hit) {
        int tid = this.level.getTile(x, y, z);
        Tile tile = tid > 0 ? Tile.tiles[tid] : null;
        if (tile == null || face < 0 || face > 5) {
            return;
        }

        TileSurface surface = this.surface(x, y, z, tile, this.level.getData(x, y, z));
        tile.updateShape(this.level, x, y, z);
        float r = 0.1F;
        // Within a chip of where the blow lands, on the face, and its width of it clear of the face's edges.
        double reach = 0.125;
        double xp = hit == null ? x + tile.xx0 + r + this.random.nextDouble() * (tile.xx1 - tile.xx0 - r * 2.0F) : hit.x + (this.random.nextDouble() * 2.0 - 1.0) * reach;
        double yp = hit == null ? y + tile.yy0 + r + this.random.nextDouble() * (tile.yy1 - tile.yy0 - r * 2.0F) : hit.y + (this.random.nextDouble() * 2.0 - 1.0) * reach;
        double zp = hit == null ? z + tile.zz0 + r + this.random.nextDouble() * (tile.zz1 - tile.zz0 - r * 2.0F) : hit.z + (this.random.nextDouble() * 2.0 - 1.0) * reach;
        xp = within(xp, x + tile.xx0 + r, x + tile.xx1 - r);
        yp = within(yp, y + tile.yy0 + r, y + tile.yy1 - r);
        zp = within(zp, z + tile.zz0 + r, z + tile.zz1 - r);
        if (face == 0) {
            yp = y + tile.yy0;
        } else if (face == 1) {
            yp = y + tile.yy1;
        } else if (face == 2) {
            zp = z + tile.zz0;
        } else if (face == 3) {
            zp = z + tile.zz1;
        } else if (face == 4) {
            xp = x + tile.xx0;
        } else {
            xp = x + tile.xx1;
        }

        TileSurface.Piece piece = surface.struck(face, (float)(xp - x), (float)(yp - y), (float)(zp - z), this.random);
        if (piece == null) {
            return;
        }

        double nx = face == 4 ? -1.0 : face == 5 ? 1.0 : 0.0;
        double ny = face == 0 ? -1.0 : face == 1 ? 1.0 : 0.0;
        double nz = face == 2 ? -1.0 : face == 3 ? 1.0 : 0.0;
        double dx = nx + (this.random.nextFloat() * 2.0F - 1.0F) * 0.5F;
        double dy = ny + (this.random.nextFloat() * 2.0F - 1.0F) * 0.5F;
        double dz = nz + (this.random.nextFloat() * 2.0F - 1.0F) * 0.5F;
        double speed = TerrainParticle.burst(tile.material) * (this.random.nextFloat() + this.random.nextFloat() + 1.0F) * 0.5F
            / Math.sqrt(dx * dx + dy * dy + dz * dz);
        this.add(new TerrainParticle(this.level, xp + nx * r, yp + ny * r, zp + nz * r, dx * speed, dy * speed, dz * speed, tile, piece).scale(0.6F));
    }

    /** v within min to max; the middle of them if they are the wrong way round (a face narrower than what keeps clear of its edges). */
    private static double within(double v, double min, double max) {
        return min > max ? (min + max) * 0.5 : Math.max(min, Math.min(v, max));
    }

    /**
     * What a block of the id and data given at x, y, z looks like, to break it into chips (see {@link TileSurface}): looked
     * at afresh, or as it was looked at for the blows on it just before, if it is the same block and the atlas the same.
     */
    private TileSurface surface(int x, int y, int z, Tile tile, int data) {
        TextureAtlas atlas = this.textures.getBlockAtlas();
        if (this.lastSurface == null
            || this.lastX != x
            || this.lastY != y
            || this.lastZ != z
            || this.lastId != tile.id
            || this.lastData != data
            || this.ticks - this.lastAt > 20L
            || !this.lastSurface.isCurrent(atlas)) {
            this.lastSurface = TileSurface.of(this.level, atlas, x, y, z, tile, data);
            this.lastX = x;
            this.lastY = y;
            this.lastZ = z;
            this.lastId = tile.id;
            this.lastData = data;
            this.lastAt = this.ticks;
        }

        return this.lastSurface;
    }

    /** For the test harness: what the block at x, y, z looks like to break into chips (see {@link TileSurface#describe}). */
    public List<String> describeSurface(int x, int y, int z) {
        int tid = this.level.getTile(x, y, z);
        Tile tile = tid > 0 ? Tile.tiles[tid] : null;
        if (tile == null) {
            return List.of("no block at " + x + " " + y + " " + z);
        }

        return TileSurface.of(this.level, this.textures.getBlockAtlas(), x, y, z, tile, this.level.getData(x, y, z)).describe();
    }

    /** For the test harness: how many chips the block at x, y, z breaks into, on average (see {@link TileSurface#chipsFor}); 0 for none. */
    public float chipsFor(int x, int y, int z) {
        int tid = this.level.getTile(x, y, z);
        Tile tile = tid > 0 ? Tile.tiles[tid] : null;
        return tile == null ? 0.0F : TileSurface.of(this.level, this.textures.getBlockAtlas(), x, y, z, tile, this.level.getData(x, y, z)).chipsFor();
    }

    /**
     * For the test harness: how many particles there are, and of them the soft ones and those going; for each kind (the
     * chips of each block by themselves) how many, what one weighs and how fast it falls through still air at most (see
     * {@link Particle#drift}), or whether it is of the air itself or no thing in the air at all, and how fast they move on
     * average (blocks a tick); the falling leaves flying, lying and afloat, and the mean speed of the flying ones; and the wind.
     */
    public List<String> describe() {
        // For each kind: how many; what they weigh, in all, the least and the most; how fast they fall at most, in all;
        // their velocity, in all; whether they are of the air; how many are in the air, lying on a block and against one;
        // the air's speed where they are, along the ground, in all; how many are going up; the speed along the ground of
        // those lying, in all.
        Map<String, double[]> kinds = new TreeMap<>();
        // For the chips of each block, how many show each texture.
        Map<String, Map<String, Integer>> chipTextures = new TreeMap<>();
        int all = 0;
        int soft = 0;
        int going = 0;
        int[] leaves = new int[3];
        double driftX = 0.0;
        double driftZ = 0.0;
        double fall = 0.0;
        for (int tt = 0; tt < 4; tt++) {
            for (Particle p : this.particles[tt]) {
                all++;
                double[] k = kinds.computeIfAbsent(p.kind(), n -> new double[]{0.0, 0.0, Double.MAX_VALUE, 0.0, 0.0, 0.0, 0.0, 0.0, 0.0, 0.0, 0.0, 0.0, 0.0, 0.0, 0.0});
                k[0]++;
                k[1] += p.mass();
                k[2] = Math.min(k[2], p.mass());
                k[3] = Math.max(k[3], p.mass());
                k[4] += p.fallSpeed();
                k[5] += p.xd;
                k[6] += p.yd;
                k[7] += p.zd;
                k[8] = p.ofAir() ? 1.0 : 0.0;
                k[9 + p.contact()]++;
                k[12] += Math.sqrt(p.airX * p.airX + p.airZ * p.airZ);
                k[13] += p.yd > 0.005 ? 1.0 : 0.0;
                k[14] += p.contact() == 1 ? Math.sqrt(p.xd * p.xd + p.zd * p.zd) : 0.0;
                soft += p.soft ? 1 : 0;
                going += p.isEnding() ? 1 : 0;
                if (p instanceof TerrainParticle) {
                    chipTextures.computeIfAbsent(p.kind(), n -> new TreeMap<>()).merge(((TerrainParticle)p).texture(), 1, Integer::sum);
                }

                if (p instanceof FallingLeafParticle) {
                    int state = ((FallingLeafParticle)p).state();
                    leaves[state]++;
                    if (state == 0) {
                        driftX += p.xd;
                        driftZ += p.zd;
                        fall += p.yd;
                    }
                }
            }
        }

        List<String> lines = new ArrayList<>();
        lines.add("particles " + all + " soft " + soft + " going " + going);
        for (Map.Entry<String, double[]> e : kinds.entrySet()) {
            double[] k = e.getValue();
            double n = k[0];
            String body = k[1] > 0.0
                ? "weighs " + weight(k[1] / n) + " (" + weight(k[2]) + " to " + weight(k[3]) + String.format(Locale.ROOT, "), falls at most %.1f m/s", k[4] / n)
                : k[8] > 0.0 ? "of the air" : "not in the air";
            lines.add(String.format(Locale.ROOT, "  %s %d: %s, moving %.4f %.4f %.4f, %d going up; in the air %d, lying %d (sliding %.4f), against a block %d; wind on them %.4f",
                e.getKey(), (int)n, body, k[5] / n, k[6] / n, k[7] / n, (int)k[13], (int)k[9], (int)k[10], k[14] / Math.max(k[10], 1.0), (int)k[11], k[12] / n));
            Map<String, Integer> textures = chipTextures.get(e.getKey());
            if (textures != null) {
                StringBuilder shown = new StringBuilder();
                for (Map.Entry<String, Integer> t : textures.entrySet()) {
                    shown.append(shown.length() == 0 ? "" : ", ").append(t.getKey()).append(' ').append(t.getValue());
                }

                lines.add("    showing " + shown);
            }
        }

        int flying = Math.max(leaves[0], 1);
        lines.add(String.format(Locale.ROOT, "leaves flying %d lying %d afloat %d, flying drift %.4f %.4f fall %.4f",
            leaves[0], leaves[1], leaves[2], driftX / flying, driftZ / flying, fall / flying));
        if (this.air != null) {
            Wind wind = this.air.weather();
            lines.add(String.format(Locale.ROOT, "wind strength %.3f toward %.3f %.3f, %.4f blocks a tick in the open 2 m up",
                wind.strength(), wind.dirX(), wind.dirZ(), wind.strength() * Wind.SPEED));
            lines.add(this.air.cost());
        }

        return lines;
    }

    /** The wind the particles drift in, at each place (see {@link LocalWind}); null if there is none. */
    public LocalWind air() {
        return this.air;
    }

    /** A weight, for {@link #describe}: in kilograms, grams or milligrams, whichever it comes to. */
    private static String weight(double kilograms) {
        if (kilograms >= 1.0) {
            return String.format(Locale.ROOT, "%.1f kg", kilograms);
        } else if (kilograms >= 0.001) {
            return String.format(Locale.ROOT, "%.1f g", kilograms * 1000.0);
        } else {
            return String.format(Locale.ROOT, "%.2f mg", kilograms * 1.0e6);
        }
    }

    public String countParticles() {
        return "" + (this.particles[0].size() + this.particles[1].size() + this.particles[2].size());
    }
}
