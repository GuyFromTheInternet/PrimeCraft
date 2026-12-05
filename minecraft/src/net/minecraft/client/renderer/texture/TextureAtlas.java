package net.minecraft.client.renderer.texture;

import java.awt.image.BufferedImage;
import java.io.IOException;
import java.io.InputStream;
import java.util.ArrayList;
import java.util.Arrays;
import java.util.IdentityHashMap;
import java.util.LinkedHashMap;
import java.util.List;
import java.util.Map;
import javax.imageio.ImageIO;

/**
 * Builds one texture out of many individual image files.
 *
 * <p>Every texture is its own PNG under the atlas's base path, such as {@link #BLOCKS}, {@link #ITEMS} or
 * {@link #PARTICLES} (for example {@code /textures/blocks/stone.png}). Blocks, items and particles ask for their
 * textures by name through {@link #registerIcon(String)}; when the atlas is built it loads each
 * requested file from the active texture pack, packs them all into a single image and tells every icon where it
 * ended up. Rendering then still binds a single texture per chunk, but no code depends on where a texture sits and
 * any texture can be replaced, resized or added on its own.
 *
 * <p>A texture can have an emission map beside it, named with {@link #EMISSION_SUFFIX} ({@code glowstone_e.png} for
 * {@code glowstone.png}), saying which of its pixels shine by themselves when the block they are on gives off light:
 * the light inside a jack-o'-lantern's cuts but not its rind, a torch's flame but not its stick. A pixel's emission is
 * its alpha times its brightest channel, so a map can be painted in white on a transparent image, in grey, or as the
 * glowing parts of the texture itself cut out. A texture without a map shines all over wherever it shines at all. The
 * atlas lays the maps out like the textures, in {@link #getEmissionLevels()}.
 *
 * <p>The atlas can be built with mipmaps, smaller copies of itself to be read from at a distance, for the Anisotropic
 * Filtering option: every sprite then has its own copies, made as Minecraft 26.1 makes them, and room round it in which
 * its edges are repeated, so that reading it smoothly and along a slant never takes in the sprites beside it (see
 * {@link SpriteMipmaps} and {@link Stitcher}).
 *
 * <p>This class only does the CPU side (loading and layout). Uploading the result is up to the caller, see
 * {@link net.minecraft.client.renderer.Textures#reloadAtlases()}.
 */
public class TextureAtlas implements IconRegister {
    public static final String BLOCKS = "/textures/blocks/";
    public static final String ITEMS = "/textures/items/";
    public static final String PARTICLES = "/textures/particle/";
    /** What a texture's emission map is called: the texture's name followed by this. */
    public static final String EMISSION_SUFFIX = "_e";
    private static final String MISSING = "missingno";
    private final String basePath;
    private final Map<String, AtlasSprite> sprites = new LinkedHashMap<>();
    private final AtlasSprite missing = new AtlasSprite(MISSING);
    private final List<IconRegistrar> registrars = new ArrayList<>();
    private final List<Runnable> reloadListeners = new ArrayList<>();
    private int width;
    private int height;
    /** The atlas and its copies, each half the size of the one before: ARGB, row by row from the top. */
    private int[][] levels;
    private byte[][] emissionLevels;

    public TextureAtlas(String basePath) {
        this.basePath = basePath;
    }

    /** Adds something that registers icons; it is asked again every time the atlas is rebuilt. */
    public void addRegistrar(IconRegistrar registrar) {
        this.registrars.add(registrar);
    }

    /** Runs {@code listener} after each rebuild, once icons have their new coordinates. */
    public void addReloadListener(Runnable listener) {
        this.reloadListeners.add(listener);
    }

    @Override
    public Icon registerIcon(String name) {
        if (name == null || name.isEmpty()) {
            throw new IllegalArgumentException("Texture name must not be empty");
        }

        AtlasSprite sprite = this.sprites.get(name);
        if (sprite == null) {
            sprite = new AtlasSprite(name);
            this.sprites.put(name, sprite);
        }

        return sprite;
    }

    @Override
    public Icon getMissingIcon() {
        return this.missing;
    }

    /** The registered icon called {@code name}, or the missing icon if nothing registered that name. */
    public Icon getIcon(String name) {
        AtlasSprite sprite = this.sprites.get(name);
        return sprite != null ? sprite : this.missing;
    }

    public int getWidth() {
        return this.width;
    }

    public int getHeight() {
        return this.height;
    }

    /** How many smaller copies of itself the atlas has (0 for none): see {@link #stitch(ResourceSource, int, int, int)}. */
    public int getMipLevels() {
        return this.levels == null ? 0 : this.levels.length - 1;
    }

    /**
     * The last stitched atlas and its smaller copies, each half the size of the one before (the first the atlas
     * itself, {@link #getWidth()} by {@link #getHeight()}): ARGB, row by row from the top.
     */
    public int[][] getLevels() {
        return this.levels;
    }

    /**
     * How strongly each pixel of the last stitched atlas shines by itself, 0 to 255 as unsigned bytes, row by row from
     * the top, laid out and copied like {@link #getLevels()}; or null if no texture in it has an emission map, so that
     * all of it does.
     */
    public byte[][] getEmissionLevels() {
        return this.emissionLevels;
    }

    /**
     * The sprite whose place in the last stitched atlas holds the point u, v of it (0 to 1 across and down it), as a quad
     * drawn with a texture of this atlas has its texture coordinates; or null if no sprite's place does.
     */
    public AtlasSprite spriteAt(float u, float v) {
        int px = (int)Math.floor(u * this.width);
        int py = (int)Math.floor(v * this.height);
        if (holds(this.missing, px, py)) {
            return this.missing;
        }

        for (AtlasSprite sprite : this.sprites.values()) {
            if (holds(sprite, px, py)) {
                return sprite;
            }
        }

        return null;
    }

    private static boolean holds(AtlasSprite sprite, int px, int py) {
        return px >= sprite.getX() && px < sprite.getX() + sprite.getWidth() && py >= sprite.getY() && py < sprite.getY() + sprite.getHeight();
    }

    /**
     * How opaque a sprite of this atlas is, 0 to 255, at so many sixteenths across and down it (as {@link Icon#getU} and
     * {@link Icon#getV} take them), in the atlas as last stitched; 255 if it has not been.
     */
    public int alphaAt(AtlasSprite sprite, double s, double t) {
        if (this.levels == null) {
            return 255;
        }

        return this.levels[0][this.pixelOf(sprite, s, t)] >>> 24;
    }

    /**
     * How strongly a sprite of this atlas shines by itself where the block it is on gives off light (see the emission maps
     * above), 0 to 255, at so many sixteenths across and down it; 255 if no texture in the atlas has a map, as then all of
     * every one shines.
     */
    public int emissionAt(AtlasSprite sprite, double s, double t) {
        if (this.levels == null || this.emissionLevels == null) {
            return 255;
        }

        return this.emissionLevels[0][this.pixelOf(sprite, s, t)] & 0xFF;
    }

    /** The pixel of the atlas, as an index into its first level, at so many sixteenths across and down a sprite of it. */
    private int pixelOf(AtlasSprite sprite, double s, double t) {
        int px = Math.min(Math.max((int)Math.floor(s / 16.0 * sprite.getWidth()), 0), sprite.getWidth() - 1);
        int py = Math.min(Math.max((int)Math.floor(t / 16.0 * sprite.getHeight()), 0), sprite.getHeight() - 1);
        return (sprite.getY() + py) * this.width + sprite.getX() + px;
    }

    /**
     * Collects icons from every registrar, loads their images from {@code source} and lays them out, without mipmaps.
     *
     * @param maxSize the largest texture the atlas may become in either direction
     * @return the finished atlas image
     */
    public BufferedImage stitch(TextureAtlas.ResourceSource source, int maxSize) {
        this.stitch(source, maxSize, 0, 0);
        BufferedImage atlas = new BufferedImage(this.width, this.height, BufferedImage.TYPE_INT_ARGB);
        atlas.setRGB(0, 0, this.width, this.height, this.levels[0], 0, this.width);
        return atlas;
    }

    /**
     * Collects icons from every registrar, loads their images from {@code source} and lays them out, into
     * {@link #getLevels()} and {@link #getEmissionLevels()}.
     *
     * @param maxSize the largest texture the atlas may become in either direction
     * @param mipLevels how many smaller copies of the atlas to make, 0 for none; fewer if a sprite's size does not halve
     *        that many times
     * @param anisotropyBit how far along a slant the atlas is read, as the power of two of the anisotropic filtering
     *        (1 for 2x, 3 for 8x), which sets how far round each sprite its edges are repeated, as 26.1 sets it
     */
    public void stitch(TextureAtlas.ResourceSource source, int maxSize, int mipLevels, int anisotropyBit) {
        for (IconRegistrar registrar : this.registrars) {
            registrar.registerIcons(this);
        }

        Map<AtlasSprite, int[]> pixels = new IdentityHashMap<>();
        Map<AtlasSprite, byte[]> emissions = new IdentityHashMap<>();
        int[] missingPixels = createMissingPixels();
        this.missing.setSize(16, 16);
        pixels.put(this.missing, missingPixels);

        for (AtlasSprite sprite : this.sprites.values()) {
            BufferedImage image = this.loadImage(source, sprite.getName());
            if (image == null) {
                sprite.setSize(16, 16);
                pixels.put(sprite, missingPixels);
            } else {
                int w = image.getWidth();
                int h = image.getHeight();
                sprite.setSize(w, h);
                pixels.put(sprite, image.getRGB(0, 0, w, h, null, 0, w));
                byte[] emission = this.loadEmission(source, sprite.getName(), w, h);
                if (emission != null) {
                    emissions.put(sprite, emission);
                }
            }
        }

        // As many copies as every sprite's size halves into: a 16 by 16 texture makes four, down to a single texel.
        int levels = Math.max(mipLevels, 0);
        for (AtlasSprite sprite : pixels.keySet()) {
            levels = Math.min(levels, Integer.numberOfTrailingZeros(sprite.getWidth() | sprite.getHeight()));
        }

        // Every sprite has a border of its own edge texels round it. A face's texture lookups along its edges can land a
        // hair outside its sprite (at an inside corner, where two faces meet, the rounding puts some there), and would
        // otherwise read the next sprite, or the empty atlas, whose alpha of 0 the cutout test throws away: a line of
        // holes along the corner. A texel is enough for that; mipmaps need a border still a texel wide in their smallest
        // copy, and anisotropic filtering reads further out still.
        int padding = levels > 0 ? 1 << levels << Math.min(Math.max(anisotropyBit - 1, 0), 4) : 1;
        Stitcher stitcher = new Stitcher(maxSize, padding, 1 << levels);
        stitcher.add(this.missing);
        for (AtlasSprite sprite : this.sprites.values()) {
            stitcher.add(sprite);
        }

        stitcher.stitch();
        this.width = stitcher.getWidth();
        this.height = stitcher.getHeight();
        this.levels = new int[levels + 1][];
        for (int level = 0; level <= levels; level++) {
            this.levels[level] = new int[(this.width >> level) * (this.height >> level)];
        }

        for (Map.Entry<AtlasSprite, int[]> entry : pixels.entrySet()) {
            AtlasSprite sprite = entry.getKey();
            sprite.setStrategy(levels > 0 ? SpriteMipmaps.strategyFor(sprite.getName(), entry.getValue()) : SpriteMipmaps.Strategy.MEAN);
            int[][] copies = this.spriteLevels(sprite, entry.getValue());
            for (int level = 0; level <= levels; level++) {
                this.blit(copies[level], sprite, level, this.levels[level]);
            }
        }

        this.emissionLevels = null;
        if (!emissions.isEmpty()) {
            // Full everywhere a texture has no map of its own.
            this.emissionLevels = new byte[levels + 1][];
            for (int level = 0; level <= levels; level++) {
                this.emissionLevels[level] = new byte[(this.width >> level) * (this.height >> level)];
                Arrays.fill(this.emissionLevels[level], (byte)-1);
            }

            for (Map.Entry<AtlasSprite, byte[]> entry : emissions.entrySet()) {
                AtlasSprite sprite = entry.getKey();
                int w = sprite.getWidth();
                int h = sprite.getHeight();
                byte[][] copies = SpriteMipmaps.generateEmission(entry.getValue(), w, h, levels);
                for (int level = 0; level <= levels; level++) {
                    int pad = sprite.getPadding() >> level;
                    byte[] padded = pad > 0 ? SpriteMipmaps.pad(copies[level], w >> level, h >> level, pad) : copies[level];
                    int pw = (w >> level) + pad * 2;
                    int ph = (h >> level) + pad * 2;
                    int x0 = sprite.getX() - sprite.getPadding() >> level;
                    int y0 = sprite.getY() - sprite.getPadding() >> level;
                    int stride = this.width >> level;
                    for (int y = 0; y < ph; y++) {
                        System.arraycopy(padded, y * pw, this.emissionLevels[level], x0 + (y0 + y) * stride, pw);
                    }
                }
            }
        }

        for (Runnable listener : this.reloadListeners) {
            listener.run();
        }
    }

    /**
     * A sprite in the atlas as it is drawn at each level (one for an atlas without mipmaps), from its pixels (as many as
     * it has, ARGB): each copy with the sprite's padding round it, the edges repeated, for {@link #blit} and for the
     * frames of an animated texture.
     */
    public int[][] spriteLevels(AtlasSprite sprite, int[] argb) {
        int levels = this.getMipLevels();
        int w = sprite.getWidth();
        int h = sprite.getHeight();
        int[][] copies = levels == 0
            ? new int[][]{argb}
            : SpriteMipmaps.generate(argb, w, h, levels, sprite.getStrategy(), SpriteMipmaps.cutoffBias(sprite.getName()));
        for (int level = 0; level <= levels; level++) {
            int pad = sprite.getPadding() >> level;
            if (pad > 0) {
                copies[level] = SpriteMipmaps.pad(copies[level], w >> level, h >> level, pad);
            }
        }

        return copies;
    }

    /** Copies a sprite's copy at a level (see {@link #spriteLevels}) into its place in that level of the atlas. */
    private void blit(int[] copy, AtlasSprite sprite, int level, int[] into) {
        int pad = sprite.getPadding() >> level;
        int pw = (sprite.getWidth() >> level) + pad * 2;
        int ph = (sprite.getHeight() >> level) + pad * 2;
        int x0 = sprite.getX() - sprite.getPadding() >> level;
        int y0 = sprite.getY() - sprite.getPadding() >> level;
        int stride = this.width >> level;
        for (int y = 0; y < ph; y++) {
            System.arraycopy(copy, y * pw, into, x0 + (y0 + y) * stride, pw);
        }
    }

    private BufferedImage loadImage(TextureAtlas.ResourceSource source, String name) {
        String path = this.basePath + name + ".png";
        InputStream in = source.getResource(path);
        if (in == null) {
            System.out.println("Missing texture: " + path);
            return null;
        }

        try {
            BufferedImage image = ImageIO.read(in);
            if (image == null) {
                System.out.println("Unreadable texture: " + path);
            }

            return image;
        } catch (IOException e) {
            System.out.println("Failed to load texture: " + path);
            e.printStackTrace();
            return null;
        } finally {
            try {
                in.close();
            } catch (IOException e) {
            }
        }
    }

    /**
     * The emission map of the texture {@code name}, w by h, as 0 to 255 per pixel, or null if it has none. A map
     * belongs to the texture it was drawn for: a texture pack's own texture does not take the game's map for the texture
     * it replaces, only a map of its own.
     */
    private byte[] loadEmission(TextureAtlas.ResourceSource source, String name, int w, int h) {
        String path = this.basePath + name + EMISSION_SUFFIX + ".png";
        if (source.replaces(this.basePath + name + ".png") && !source.replaces(path)) {
            return null;
        }

        InputStream in = source.getResource(path);
        if (in == null) {
            return null;
        }

        BufferedImage image;
        try {
            image = ImageIO.read(in);
        } catch (IOException e) {
            System.out.println("Failed to load emission map: " + path);
            e.printStackTrace();
            return null;
        } finally {
            try {
                in.close();
            } catch (IOException e) {
            }
        }

        if (image == null) {
            System.out.println("Unreadable emission map: " + path);
            return null;
        }

        // A map of another size than its texture is stretched over it.
        int mw = image.getWidth();
        int mh = image.getHeight();
        int[] argb = image.getRGB(0, 0, mw, mh, null, 0, mw);
        byte[] emission = new byte[w * h];

        for (int y = 0; y < h; y++) {
            for (int x = 0; x < w; x++) {
                int c = argb[x * mw / w + y * mh / h * mw];
                int brightest = Math.max(c >> 16 & 0xFF, Math.max(c >> 8 & 0xFF, c & 0xFF));
                emission[x + y * w] = (byte)((c >>> 24) * brightest / 255);
            }
        }

        return emission;
    }

    private static int[] createMissingPixels() {
        int[] pixels = new int[256];

        for (int y = 0; y < 16; y++) {
            for (int x = 0; x < 16; x++) {
                pixels[x + y * 16] = (x < 8) ^ (y < 8) ? 0xFFF800F8 : 0xFF000000;
            }
        }

        return pixels;
    }

    /** Where an atlas reads its image files from, normally the selected texture pack. */
    public interface ResourceSource {
        InputStream getResource(String path);

        /** Whether the file at {@code path} is the source's own, in place of the game's that it otherwise falls back on. */
        default boolean replaces(String path) {
            return false;
        }
    }
}
