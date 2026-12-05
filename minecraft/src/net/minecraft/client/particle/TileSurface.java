package net.minecraft.client.particle;

import java.nio.ByteOrder;
import java.util.ArrayList;
import java.util.Arrays;
import java.util.List;
import java.util.Locale;
import java.util.Random;
import net.minecraft.client.renderer.Tesselator;
import net.minecraft.client.renderer.TileRenderer;
import net.minecraft.client.renderer.gpu.RenderSystem;
import net.minecraft.client.renderer.gpu.VertexLayout;
import net.minecraft.client.renderer.texture.AtlasSprite;
import net.minecraft.client.renderer.texture.Icon;
import net.minecraft.client.renderer.texture.TextureAtlas;
import net.minecraft.world.level.Level;
import net.minecraft.world.level.LevelSource;
import net.minecraft.world.level.biome.BiomeSource;
import net.minecraft.world.level.material.Material;
import net.minecraft.world.level.tile.Tile;
import net.minecraft.world.level.tile.entity.TileEntity;
import org.lwjgl.system.MemoryUtil;

/**
 * What a block looks like, for breaking it into chips (see ParticleEngine#destroy and #crack): every face the game draws
 * it with, as the world's mesh draws it but whatever stands beside it; where each lies in the block's place, the texture
 * on it and how that lies across it, the tint it is drawn in, how strongly it glows, and which sixteenths of the texture
 * on it can be seen, where the texture is not see-through.
 * <p>
 * A block breaks into chips of what can be seen of it. A whole block breaks into 64, as it always has, and any other into
 * as many as the surface it shows is of a whole block's six square blocks: a slab into about 43, a torch into 3 or 4, a
 * rose into 6 or 7, a rail into 12. The chips come from places spread evenly over that surface, from within the stuff
 * behind it, and each shows the square of the texture where it came from, a quarter of the texture each way as the
 * game's chips always have, in the tint of the face there: a grass block's top in its biome's green, its sides with
 * their green fringe over the earth, its bottom earth. A chip of a glowing face glows where its square does: a torch's
 * from its flame, not its stick.
 */
final class TileSurface {
    /** How many chips a whole block breaks into: as many as it always has, one for each of its 64 quarter-block cubes. */
    static final int WHOLE_BLOCK_CHIPS = 64;
    /** A whole block's surface, in square blocks: six faces. */
    private static final float WHOLE_BLOCK_SURFACE = 6.0F;
    /** How much of its texture a chip shows each way: a quarter, 4 of its 16 sixteenths, as the game's chips always have. */
    static final int SQUARE = 4;
    /** The least alpha (of 255) a texel is drawn with in the world's cutout, a tenth: any less and it cannot be seen. */
    private static final int SEEN_ALPHA = 26;
    /** How dark a chip is drawn, of its face's colour, as the game's chips always have been: about as a block's side is. */
    private static final float SHADE = 0.6F;
    private static final boolean LITTLE_ENDIAN = ByteOrder.nativeOrder() == ByteOrder.LITTLE_ENDIAN;
    /** The way each of a block's six faces looks: bottom, top, north, south, west, east. */
    private static final int[][] FACE_NORMAL = new int[][]{{0, -1, 0}, {0, 1, 0}, {0, 0, -1}, {0, 0, 1}, {-1, 0, 0}, {1, 0, 0}};
    /** What a block is drawn into, to be looked at: a tesselator of its own, so that nothing being drawn is disturbed. */
    private static Tesselator tesselator;
    private final Tile tile;
    private final TextureAtlas atlas;
    /** The atlas's pixels when the block was looked at: once it is stitched again, the textures have moved. */
    private final int[][] atlasLevels;
    private final List<Face> faces = new ArrayList<>();
    /**
     * The sixteenths of the faces' textures that can be seen, face by face, each covering a little of the block's
     * surface: which face, which sixteenth across and down its texture, its middle in the block's place, and the surface
     * up to and with it, by which the chips are spread over all of it.
     */
    private int seen;
    private int[] seenFace = new int[256];
    private byte[] seenS = new byte[256];
    private byte[] seenT = new byte[256];
    private float[] seenX = new float[256];
    private float[] seenY = new float[256];
    private float[] seenZ = new float[256];
    private float[] upTo = new float[256];
    /** How much of the block's surface can be seen, in square blocks. */
    private float area;
    /** The middle of what can be seen of the block, in its place: where its chips fly out from. */
    private float midX = 0.5F;
    private float midY = 0.5F;
    private float midZ = 0.5F;

    private TileSurface(Tile tile, TextureAtlas atlas) {
        this.tile = tile;
        this.atlas = atlas;
        this.atlasLevels = atlas.getLevels();
    }

    /**
     * Looks at a block of the given id and data standing at x, y, z, drawn as the game draws it with its textures in the
     * atlas, beside the blocks that are round it in the world. The block need no longer be there in the world: one broken
     * by another player may be gone before its chips are made.
     */
    static TileSurface of(Level level, TextureAtlas atlas, int x, int y, int z, Tile tile, int data) {
        TileSurface surface = new TileSurface(tile, atlas);
        if (tesselator == null) {
            tesselator = new Tesselator();
        }

        Tesselator t = tesselator;
        TileRenderer renderer = new TileRenderer(new Standing(level, x, y, z, tile.id, data), t);
        t.begin();
        // In the block's place, its corner at nought, so that far out in the world nothing is lost to rounding.
        t.offset(-x, -y, -z);
        try {
            renderer.tesselateWhole(tile, x, y, z);
        } catch (RuntimeException e) {
            // Something drawn amiss: the block shows nothing to break into chips, rather than the game failing.
            t.abandon();
            return surface;
        }

        t.offset(0.0, 0.0, 0.0);
        Tesselator.Built built = t.endBuilt();
        if (built != null) {
            try {
                if (built.mode == RenderSystem.QUADS) {
                    surface.read(built);
                }
            } finally {
                built.free();
            }
        }

        surface.look();
        return surface;
    }

    /** Whether this is still how the block looks with the atlas as it is: not if the atlas has been stitched again since. */
    boolean isCurrent(TextureAtlas atlas) {
        return atlas == this.atlas && atlas.getLevels() == this.atlasLevels;
    }

    /** Takes in the faces drawn, four corners each; one drawn again over another, corner for corner, is drawn over it. */
    private void read(Tesselator.Built built) {
        long base = MemoryUtil.memAddress(built.data);
        float[] corners = new float[12];
        float[] uv = new float[8];
        for (int q = 0; q + 4 <= built.vertexCount; q += 4) {
            long first = base + (long)q * VertexLayout.STRIDE;
            for (int v = 0; v < 4; v++) {
                long at = first + (long)v * VertexLayout.STRIDE;
                corners[v * 3] = MemoryUtil.memGetFloat(at);
                corners[v * 3 + 1] = MemoryUtil.memGetFloat(at + 4L);
                corners[v * 3 + 2] = MemoryUtil.memGetFloat(at + 8L);
                uv[v * 2] = MemoryUtil.memGetFloat(at + 12L);
                uv[v * 2 + 1] = MemoryUtil.memGetFloat(at + 16L);
            }

            int red = MemoryUtil.memGetByte(first + 20L) & 0xFF;
            int green = MemoryUtil.memGetByte(first + 21L) & 0xFF;
            int blue = MemoryUtil.memGetByte(first + 22L) & 0xFF;
            int light = MemoryUtil.memGetInt(first + 28L);
            if (!LITTLE_ENDIAN) {
                light = light << 16 | light >>> 16;
            }

            AtlasSprite sprite = this.atlas.spriteAt((uv[0] + uv[2] + uv[4] + uv[6]) * 0.25F, (uv[1] + uv[3] + uv[5] + uv[7]) * 0.25F);
            Face face = sprite == null ? null : Face.of(corners, uv, sprite, red << 16 | green << 8 | blue, light >> 8 & 0xF);
            if (face == null) {
                continue;
            }

            for (Face under : this.faces) {
                if (under.over == null && !under.overlay && under.sameCorners(face)) {
                    under.over = face;
                    face.overlay = true;
                    break;
                }
            }

            this.faces.add(face);
        }
    }

    /**
     * Finds which sixteenths of each face's texture can be seen on it: those it covers whose texel is not see-through
     * there, or whose texel of what is drawn over it is not, and which are not hidden inside the block (see
     * {@link #hidden}); how much surface they make, each its share of its face's, and the middle of it.
     */
    private void look() {
        double sumX = 0.0;
        double sumY = 0.0;
        double sumZ = 0.0;
        for (int i = 0; i < this.faces.size(); i++) {
            Face f = this.faces.get(i);
            if (f.overlay) {
                continue;
            }

            int covered = 0;
            for (int t = f.tMin; t < f.tMax; t++) {
                for (int s = f.sMin; s < f.sMax; s++) {
                    if (f.covers(s, t)) {
                        covered++;
                    }
                }
            }

            if (covered == 0) {
                continue;
            }

            f.cell = f.area / covered;
            for (int t = f.tMin; t < f.tMax; t++) {
                for (int s = f.sMin; s < f.sMax; s++) {
                    if (!f.covers(s, t)) {
                        continue;
                    }

                    float a = f.alongA(s + 0.5F, t + 0.5F);
                    float b = f.alongB(s + 0.5F, t + 0.5F);
                    boolean seen = this.atlas.alphaAt(f.sprite, s + 0.5F, t + 0.5F) >= SEEN_ALPHA;
                    if (!seen && f.over != null) {
                        seen = this.atlas.alphaAt(f.over.sprite, f.over.s(a, b), f.over.t(a, b)) >= SEEN_ALPHA;
                    }

                    if (!seen || this.hidden(f, f.x(a, b), f.y(a, b), f.z(a, b))) {
                        continue;
                    }

                    f.seen[s + 16 * t] = true;
                    f.seenArea += f.cell;
                    if (this.seen == this.seenFace.length) {
                        int grown = this.seen * 2;
                        this.seenFace = Arrays.copyOf(this.seenFace, grown);
                        this.seenS = Arrays.copyOf(this.seenS, grown);
                        this.seenT = Arrays.copyOf(this.seenT, grown);
                        this.seenX = Arrays.copyOf(this.seenX, grown);
                        this.seenY = Arrays.copyOf(this.seenY, grown);
                        this.seenZ = Arrays.copyOf(this.seenZ, grown);
                        this.upTo = Arrays.copyOf(this.upTo, grown);
                    }

                    int k = this.seen++;
                    this.seenFace[k] = i;
                    this.seenS[k] = (byte)s;
                    this.seenT[k] = (byte)t;
                    this.seenX[k] = f.x(a, b);
                    this.seenY[k] = f.y(a, b);
                    this.seenZ[k] = f.z(a, b);
                    this.area += f.cell;
                    this.upTo[k] = this.area;
                    sumX += this.seenX[k] * f.cell;
                    sumY += this.seenY[k] * f.cell;
                    sumZ += this.seenZ[k] * f.cell;
                }
            }
        }

        if (this.area > 0.0F) {
            this.midX = (float)(sumX / this.area);
            this.midY = (float)(sumY / this.area);
            this.midZ = (float)(sumZ / this.area);
        }
    }

    /**
     * Whether a point on a face is hidden inside the block: where another face of it lies against it back to back, and
     * cannot be seen there either (where the two halves of a stair meet). Not where the other is the same face drawn the
     * other way round (a plant's leaf, a rail), seen from either side.
     */
    private boolean hidden(Face f, float px, float py, float pz) {
        for (Face g : this.faces) {
            if (g == f || g.overlay || f.nx * g.nx + f.ny * g.ny + f.nz * g.nz > -0.99F) {
                continue;
            }

            if (Math.abs((px - g.ox) * g.nx + (py - g.oy) * g.ny + (pz - g.oz) * g.nz) > 0.001F || g.sameSquare(f)) {
                continue;
            }

            float[] ab = g.along(px, py, pz);
            if (ab != null && this.atlas.alphaAt(g.sprite, g.s(ab[0], ab[1]), g.t(ab[0], ab[1])) >= SEEN_ALPHA) {
                return true;
            }
        }

        return false;
    }

    /** How many chips the block breaks into, as many as the surface it shows is of a whole block's (see the class). */
    float chipsFor() {
        return Math.min(WHOLE_BLOCK_CHIPS * this.area / WHOLE_BLOCK_SURFACE, (float)WHOLE_BLOCK_CHIPS);
    }

    /** As many chips as {@link #chipsFor}, a whole number of them: the fraction over a whole one is the chance of one more. */
    int chips(Random random) {
        float n = this.chipsFor();
        int whole = (int)n;
        return whole + (random.nextFloat() < n - whole ? 1 : 0);
    }

    /** The middle of what can be seen of the block, in its place (0 to 1 each way across it): where its chips fly out from. */
    float midX() {
        return this.midX;
    }

    float midY() {
        return this.midY;
    }

    float midZ() {
        return this.midZ;
    }

    /**
     * The chip i of n the block breaks into, of half the width given: from a place on what can be seen of it, the places
     * spread evenly over all of it (taken in the order the faces are drawn and, on each, row by row down its texture, so
     * that each face has its share of them and each its rows, and a chip lies anywhere within its stretch of them), set
     * into the stuff behind it as far as halfway to where that comes out again (so that a whole block's chips fill it, as
     * they always have, and a flat thing's lie in it), and within the block's place, clear of the blocks beside it. Null
     * if nothing of the block can be seen.
     */
    Piece piece(int i, int n, float halfWidth, Random random) {
        if (this.seen == 0) {
            return null;
        }

        float at = (i + random.nextFloat()) / n * this.area;
        int k = Arrays.binarySearch(this.upTo, 0, this.seen, at);
        k = k < 0 ? -k - 1 : k;
        k = Math.min(k, this.seen - 1);
        Face f = this.faces.get(this.seenFace[k]);
        int s = this.seenS[k];
        int t = this.seenT[k];
        float atS = s + random.nextFloat();
        float atT = t + random.nextFloat();
        float a = clamp(f.alongA(atS, atT), 0.0F, 1.0F);
        float b = clamp(f.alongB(atS, atT), 0.0F, 1.0F);
        float px = f.x(a, b);
        float py = f.y(a, b);
        float pz = f.z(a, b);
        float into = random.nextFloat() * 0.5F * this.depthBehind(f, px, py, pz);
        Piece piece = this.pieceOf(f, s, t, a, b, random);
        piece.x = clamp(px - f.nx * into, halfWidth, 1.0F - halfWidth);
        piece.y = clamp(py - f.ny * into, halfWidth, 1.0F - halfWidth);
        piece.z = clamp(pz - f.nz * into, halfWidth, 1.0F - halfWidth);
        return piece;
    }

    /**
     * A chip knocked off the block where it is struck, at x, y, z in its place on its face that looks the way given (one of
     * the six of a block): it shows the square of texture of the place nearest there that can be seen on a face of the
     * block that looks that way, or on any face if none does (a plant, whose faces stand aslant). Its place is left to
     * the blow (see ParticleEngine#crack). Null if nothing of the block can be seen.
     */
    Piece struck(int face, float x, float y, float z, Random random) {
        int[] n = FACE_NORMAL[face];
        int nearest = -1;
        for (int pass = 0; pass < 2 && nearest < 0; pass++) {
            float best = Float.MAX_VALUE;
            for (int k = 0; k < this.seen; k++) {
                Face f = this.faces.get(this.seenFace[k]);
                if (pass == 0 && f.nx * n[0] + f.ny * n[1] + f.nz * n[2] < 0.5F) {
                    continue;
                }

                float dx = this.seenX[k] - x;
                float dy = this.seenY[k] - y;
                float dz = this.seenZ[k] - z;
                float d = dx * dx + dy * dy + dz * dz;
                if (d < best) {
                    best = d;
                    nearest = k;
                }
            }
        }

        if (nearest < 0) {
            return null;
        }

        Face f = this.faces.get(this.seenFace[nearest]);
        int s = this.seenS[nearest];
        int t = this.seenT[nearest];
        return this.pieceOf(f, s, t, f.alongA(s + 0.5F, t + 0.5F), f.alongB(s + 0.5F, t + 0.5F), random);
    }

    /**
     * What a chip from the sixteenth s, t of a face's texture shows, from the point a, b along the face: the square of the
     * texture a quarter of it each way round that sixteenth (see {@link #square}), and the same of what is drawn over it;
     * in the face's tint, as dark as chips are drawn; glowing as the face does, as much as the square shines by itself.
     */
    private Piece pieceOf(Face f, int s, int t, float a, float b, Random random) {
        Piece piece = new Piece();
        piece.sprite = f.sprite;
        int square = this.square(f, s, t, random);
        piece.squareS = square & 0xFF;
        piece.squareT = square >> 8;
        piece.tint = f.tint;
        if (f.over != null) {
            piece.over = f.over.sprite;
            piece.overS = (int)Math.floor(f.over.s(a, b)) + piece.squareS - s;
            piece.overT = (int)Math.floor(f.over.t(a, b)) + piece.squareT - t;
            piece.overTint = f.over.tint;
        }

        // Glowing, it shines as much as its square does where it can be seen: a torch's flame wholly, its stick not at all.
        // What shines is drawn fully lit, as bright as the block's face, not in a chip's shade.
        float shine = 0.0F;
        if (f.glow > 0) {
            int count = 0;
            for (int j = piece.squareT; j < piece.squareT + SQUARE; j++) {
                for (int i = piece.squareS; i < piece.squareS + SQUARE; i++) {
                    if (i >= 0 && i < 16 && j >= 0 && j < 16 && f.seen[i + 16 * j]) {
                        shine += this.atlas.emissionAt(f.sprite, i + 0.5F, j + 0.5F) / 255.0F;
                        count++;
                    }
                }
            }

            shine = count > 0 ? shine / count : 0.0F;
        }

        piece.glow = shine > 0.0F ? f.glow : 0;
        piece.shade = SHADE + (1.0F - SHADE) * shine;
        return piece;
    }

    /**
     * The square of a face's texture, a quarter of it each way, that a chip from the sixteenth s, t of it shows, as its
     * corner's sixteenths across plus 256 times down: of the squares that hold that sixteenth and lie within what the
     * face covers of its texture, the one that shows most of what can be seen of the face, and of those the one most
     * nearly centred on that sixteenth. A face that covers less than a quarter of its texture some way (a torch's top)
     * shows the square centred on what it covers.
     */
    private int square(Face f, int s, int t, Random random) {
        int sLow = f.sMax - f.sMin >= SQUARE ? Math.max(f.sMin, s - SQUARE + 1) : centred(f.sMin, f.sMax);
        int sHigh = f.sMax - f.sMin >= SQUARE ? Math.min(f.sMax - SQUARE, s) : sLow;
        int tLow = f.tMax - f.tMin >= SQUARE ? Math.max(f.tMin, t - SQUARE + 1) : centred(f.tMin, f.tMax);
        int tHigh = f.tMax - f.tMin >= SQUARE ? Math.min(f.tMax - SQUARE, t) : tLow;
        int bestSeen = -1;
        float bestOff = 0.0F;
        int bestS = sLow;
        int bestT = tLow;
        for (int ws = sLow; ws <= sHigh; ws++) {
            for (int wt = tLow; wt <= tHigh; wt++) {
                int count = 0;
                for (int j = wt; j < wt + SQUARE; j++) {
                    for (int i = ws; i < ws + SQUARE; i++) {
                        if (i >= 0 && i < 16 && j >= 0 && j < 16 && f.seen[i + 16 * j]) {
                            count++;
                        }
                    }
                }

                // Off its middle, and a hair at random between squares as far off, so that none is favoured.
                float off = Math.abs(ws + (SQUARE - 1) * 0.5F - s) + Math.abs(wt + (SQUARE - 1) * 0.5F - t) + random.nextFloat() * 0.01F;
                if (count > bestSeen || count == bestSeen && off < bestOff) {
                    bestSeen = count;
                    bestOff = off;
                    bestS = ws;
                    bestT = wt;
                }
            }
        }

        return bestS | bestT << 8;
    }

    /** The corner of the square of texture centred on the stretch min to max of it, narrower than the square. */
    private static int centred(int min, int max) {
        return Math.max(0, Math.min(Math.round((min + max - SQUARE) * 0.5F), 16 - SQUARE));
    }

    /**
     * How far the stuff of the block goes back from a point on a face, the way the face looks into it: to the nearest
     * face it comes out of again, one that looks on the way it goes and can be seen there (the far side of a whole block,
     * a full block away; the other side of a torch's stick; the face drawn back to back with a plant's, at once); none, if
     * nothing is found.
     */
    private float depthBehind(Face from, float px, float py, float pz) {
        float dx = -from.nx;
        float dy = -from.ny;
        float dz = -from.nz;
        float best = Float.MAX_VALUE;
        for (Face f : this.faces) {
            if (f == from || f.overlay) {
                continue;
            }

            float facing = dx * f.nx + dy * f.ny + dz * f.nz;
            if (facing < 0.1F) {
                continue;
            }

            float d = ((f.ox - px) * f.nx + (f.oy - py) * f.ny + (f.oz - pz) * f.nz) / facing;
            if (d < -0.001F || d >= best) {
                continue;
            }

            float[] ab = f.along(px + dx * d, py + dy * d, pz + dz * d);
            if (ab == null) {
                continue;
            }

            if (d < 0.002F) {
                // Drawn back to back with it: a thin sheet, a plant's leaf, no thicker than its face.
                return 0.0F;
            }

            if (!f.seenAt(ab[0], ab[1])) {
                continue;
            }

            best = d;
        }

        return best == Float.MAX_VALUE ? 0.0F : best;
    }

    private static float clamp(float v, float min, float max) {
        return v < min ? min : v > max ? max : v;
    }

    /**
     * For the test harness: the surface the block shows, how many chips it breaks into and where they fly out from; and
     * each face, the texture on it, how much of it can be seen, which way it looks, its tint and glow, and what is drawn
     * over it.
     */
    List<String> describe() {
        List<String> lines = new ArrayList<>();
        String name = this.tile.getDescriptionId();
        lines.add(String.format(Locale.ROOT, "%s shows %.3f square blocks on %d faces: %.2f chips, flying out from %.3f %.3f %.3f",
            name == null ? "#" + this.tile.id : name, this.area, this.faces.size(), this.chipsFor(), this.midX, this.midY, this.midZ));
        for (Face f : this.faces) {
            lines.add(String.format(Locale.ROOT, "  %s%s %.3f of %.3f seen, looking %.2f %.2f %.2f, sixteenths %d-%d across %d-%d down, tint #%06x%s%s",
                f.overlay ? "over: " : "", f.sprite.getName(), f.seenArea, f.area, f.nx, f.ny, f.nz, f.sMin, f.sMax, f.tMin, f.tMax, f.tint,
                f.glow > 0 ? ", glow " + f.glow : "", f.over != null ? ", under " + f.over.sprite.getName() : ""));
        }

        return lines;
    }

    /** What a chip shows and, for one the block breaks into, where it is in the block's place (see TileSurface). */
    static final class Piece {
        /** Where the chip is, in the block's place, 0 to 1 each way across it (see {@link #piece}). */
        float x;
        float y;
        float z;
        /** The texture the chip shows, and the square of it a quarter of it each way: its corner's sixteenths across and down. */
        Icon sprite;
        int squareS;
        int squareT;
        /** The tint of the face it is from, 0xRRGGBB, and how dark it is drawn of it. */
        int tint;
        float shade;
        /** What is drawn over that texture there (the grass's fringe), the same square of it, and its tint; or null. */
        Icon over;
        int overS;
        int overT;
        int overTint;
        /** How strongly the chip glows, 0 to 15: as its face does, where its square shines by itself. */
        int glow;
    }

    /** One face the block is drawn with: a flat piece of it with four corners, its opposite sides alike. */
    private static final class Face {
        /** Its first corner, in the block's place (0 to 1 each way across it), and its sides from there to its second and its fourth. */
        float ox;
        float oy;
        float oz;
        float ax;
        float ay;
        float az;
        float bx;
        float by;
        float bz;
        /** The way it looks, as its corners go round anticlockwise seen from in front: a unit vector. */
        float nx;
        float ny;
        float nz;
        /** Its surface, in square blocks; and how much of it can be seen. */
        float area;
        float seenArea;
        AtlasSprite sprite;
        /** How its texture lies across it, in sixteenths of the texture across and down: at the first corner, and along each side. */
        float s0;
        float t0;
        float sa;
        float ta;
        float sb;
        float tb;
        float det;
        /** The sixteenths of its texture it covers each way: from the least to short of the most. */
        int sMin;
        int sMax;
        int tMin;
        int tMax;
        /** How much of the block's surface a sixteenth of its texture each way covers, in square blocks. */
        float cell;
        int tint;
        int glow;
        /** The face drawn over it, corner for corner, with a texture of its own (the grass's tinted fringe); or null. */
        Face over;
        /** Whether it is drawn over another face, corner for corner (see {@link #over}). */
        boolean overlay;
        /** Which sixteenths of its texture can be seen on it, each way across and down: at s + 16 t. */
        final boolean[] seen = new boolean[256];

        /** A face with these corners, in order round it, and texture coordinates at them, in the sprite; null if it has no surface, or its texture none. */
        static Face of(float[] c, float[] uv, AtlasSprite sprite, int tint, int glow) {
            Face f = new Face();
            f.ox = c[0];
            f.oy = c[1];
            f.oz = c[2];
            f.ax = c[3] - c[0];
            f.ay = c[4] - c[1];
            f.az = c[5] - c[2];
            f.bx = c[9] - c[0];
            f.by = c[10] - c[1];
            f.bz = c[11] - c[2];
            float cx = f.ay * f.bz - f.az * f.by;
            float cy = f.az * f.bx - f.ax * f.bz;
            float cz = f.ax * f.by - f.ay * f.bx;
            float length = (float)Math.sqrt(cx * cx + cy * cy + cz * cz);
            if (length < 1.0E-6F) {
                return null;
            }

            f.area = length;
            f.nx = cx / length;
            f.ny = cy / length;
            f.nz = cz / length;
            float uSpan = sprite.getU1() - sprite.getU0();
            float vSpan = sprite.getV1() - sprite.getV0();
            float[] s = new float[4];
            float[] t = new float[4];
            for (int i = 0; i < 4; i++) {
                s[i] = (uv[i * 2] - sprite.getU0()) / uSpan * 16.0F;
                t[i] = (uv[i * 2 + 1] - sprite.getV0()) / vSpan * 16.0F;
            }

            f.s0 = s[0];
            f.t0 = t[0];
            f.sa = s[1] - s[0];
            f.ta = t[1] - t[0];
            f.sb = s[3] - s[0];
            f.tb = t[3] - t[0];
            f.det = f.sa * f.tb - f.ta * f.sb;
            if (Math.abs(f.det) < 1.0E-3F) {
                // Its texture drawn along a line, or at a point: nothing of it to see.
                return null;
            }

            f.sMin = (int)clamp((float)Math.floor(Math.min(Math.min(s[0], s[1]), Math.min(s[2], s[3])) + 0.01F), 0.0F, 16.0F);
            f.sMax = (int)clamp((float)Math.ceil(Math.max(Math.max(s[0], s[1]), Math.max(s[2], s[3])) - 0.01F), 0.0F, 16.0F);
            f.tMin = (int)clamp((float)Math.floor(Math.min(Math.min(t[0], t[1]), Math.min(t[2], t[3])) + 0.01F), 0.0F, 16.0F);
            f.tMax = (int)clamp((float)Math.ceil(Math.max(Math.max(t[0], t[1]), Math.max(t[2], t[3])) - 0.01F), 0.0F, 16.0F);
            f.sprite = sprite;
            f.tint = tint;
            f.glow = glow;
            return f;
        }

        /** Whether another face has the same corners, in the same order: the same piece of the block, drawn again over it. */
        boolean sameCorners(Face o) {
            return near(this.ox, o.ox) && near(this.oy, o.oy) && near(this.oz, o.oz)
                && near(this.ax, o.ax) && near(this.ay, o.ay) && near(this.az, o.az)
                && near(this.bx, o.bx) && near(this.by, o.by) && near(this.bz, o.bz);
        }

        private static boolean near(float a, float b) {
            return Math.abs(a - b) < 1.0E-4F;
        }

        /** Whether another face has the same four corners, in whatever order: the same piece, drawn the same way or the other. */
        boolean sameSquare(Face o) {
            for (int i = 0; i < 4; i++) {
                float x = o.ox + ((i == 1 || i == 2) ? o.ax : 0.0F) + (i >= 2 ? o.bx : 0.0F);
                float y = o.oy + ((i == 1 || i == 2) ? o.ay : 0.0F) + (i >= 2 ? o.by : 0.0F);
                float z = o.oz + ((i == 1 || i == 2) ? o.az : 0.0F) + (i >= 2 ? o.bz : 0.0F);
                boolean found = false;
                for (int j = 0; j < 4 && !found; j++) {
                    found = near(x, this.ox + ((j == 1 || j == 2) ? this.ax : 0.0F) + (j >= 2 ? this.bx : 0.0F))
                        && near(y, this.oy + ((j == 1 || j == 2) ? this.ay : 0.0F) + (j >= 2 ? this.by : 0.0F))
                        && near(z, this.oz + ((j == 1 || j == 2) ? this.az : 0.0F) + (j >= 2 ? this.bz : 0.0F));
                }

                if (!found) {
                    return false;
                }
            }

            return true;
        }

        /** Whether the middle of the sixteenth s, t of its texture lies on it: whether it covers that sixteenth. */
        boolean covers(int s, int t) {
            float a = this.alongA(s + 0.5F, t + 0.5F);
            float b = this.alongB(s + 0.5F, t + 0.5F);
            return a >= -0.001F && a <= 1.001F && b >= -0.001F && b <= 1.001F;
        }

        /**
         * How far along its sides, a and b, a point in its plane lies, as {a, b}; null if that is off it. (By how far the
         * point lies along each side, so for a face whose sides are not square to each other too.)
         */
        float[] along(float px, float py, float pz) {
            float hx = px - this.ox;
            float hy = py - this.oy;
            float hz = pz - this.oz;
            float aa = this.ax * this.ax + this.ay * this.ay + this.az * this.az;
            float bb = this.bx * this.bx + this.by * this.by + this.bz * this.bz;
            float ab = this.ax * this.bx + this.ay * this.by + this.az * this.bz;
            float ha = hx * this.ax + hy * this.ay + hz * this.az;
            float hb = hx * this.bx + hy * this.by + hz * this.bz;
            float det = aa * bb - ab * ab;
            if (det < 1.0E-9F) {
                return null;
            }

            float a = (ha * bb - hb * ab) / det;
            float b = (hb * aa - ha * ab) / det;
            return a < -0.001F || a > 1.001F || b < -0.001F || b > 1.001F ? null : new float[]{a, b};
        }

        /** The sixteenths of its texture across and down at the point a, b along its sides (each 0 to 1). */
        float s(float a, float b) {
            return this.s0 + this.sa * a + this.sb * b;
        }

        float t(float a, float b) {
            return this.t0 + this.ta * a + this.tb * b;
        }

        /** How far along its sides, a and b (each 0 to 1 across it), the sixteenths s, t of its texture lie. */
        float alongA(float s, float t) {
            return ((s - this.s0) * this.tb - (t - this.t0) * this.sb) / this.det;
        }

        float alongB(float s, float t) {
            return (this.sa * (t - this.t0) - this.ta * (s - this.s0)) / this.det;
        }

        /** The point a, b along its sides, in the block's place. */
        float x(float a, float b) {
            return this.ox + this.ax * a + this.bx * b;
        }

        float y(float a, float b) {
            return this.oy + this.ay * a + this.by * b;
        }

        float z(float a, float b) {
            return this.oz + this.az * a + this.bz * b;
        }

        /** Whether it can be seen at the point a, b along its sides. */
        boolean seenAt(float a, float b) {
            int s = (int)Math.floor(this.s(a, b));
            int t = (int)Math.floor(this.t(a, b));
            return s >= 0 && s < 16 && t >= 0 && t < 16 && this.seen[s + 16 * t];
        }
    }

    /**
     * The world as it is, but with the block that breaks still standing in its place, where it may be gone already: as
     * the game draws it, beside the blocks that are round it.
     */
    private static final class Standing implements LevelSource {
        private final Level level;
        private final int x;
        private final int y;
        private final int z;
        private final int id;
        private final int data;

        Standing(Level level, int x, int y, int z, int id, int data) {
            this.level = level;
            this.x = x;
            this.y = y;
            this.z = z;
            this.id = id;
            this.data = data;
        }

        private boolean at(int x, int y, int z) {
            return x == this.x && y == this.y && z == this.z;
        }

        @Override
        public int getTile(int x, int y, int z) {
            return this.at(x, y, z) ? this.id : this.level.getTile(x, y, z);
        }

        @Override
        public TileEntity getTileEntity(int x, int y, int z) {
            return this.level.getTileEntity(x, y, z);
        }

        @Override
        public float getBrightness(int x, int y, int z, int min) {
            return this.level.getBrightness(x, y, z, min);
        }

        @Override
        public float getBrightness(int x, int y, int z) {
            return this.level.getBrightness(x, y, z);
        }

        @Override
        public int getLightColor(int x, int y, int z, int minBlock) {
            return this.level.getLightColor(x, y, z, minBlock);
        }

        @Override
        public int getData(int x, int y, int z) {
            return this.at(x, y, z) ? this.data : this.level.getData(x, y, z);
        }

        @Override
        public Material getMaterial(int x, int y, int z) {
            return this.at(x, y, z) ? Tile.tiles[this.id].material : this.level.getMaterial(x, y, z);
        }

        @Override
        public boolean isSolidRenderTile(int x, int y, int z) {
            return this.at(x, y, z) ? Tile.tiles[this.id].isSolidRender() : this.level.isSolidRenderTile(x, y, z);
        }

        @Override
        public boolean isSolidTile(int x, int y, int z) {
            if (this.at(x, y, z)) {
                Tile tile = Tile.tiles[this.id];
                return tile.material.isSolidBlocking() && tile.isCubeShaped();
            }

            return this.level.isSolidTile(x, y, z);
        }

        @Override
        public BiomeSource getBiomeSource() {
            return this.level.getBiomeSource();
        }
    }
}
