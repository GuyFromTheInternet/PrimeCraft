package net.minecraft.client.renderer.texture;

import java.awt.image.BufferedImage;
import java.io.IOException;
import java.io.InputStream;
import java.util.ArrayList;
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
 * <p>This class only does the CPU side (loading and layout). Uploading the result is up to the caller, see
 * {@link net.minecraft.client.renderer.Textures#reloadAtlases()}.
 */
public class TextureAtlas implements IconRegister {
    public static final String BLOCKS = "/textures/blocks/";
    public static final String ITEMS = "/textures/items/";
    public static final String PARTICLES = "/textures/particle/";
    private static final String MISSING = "missingno";
    private final String basePath;
    private final Map<String, AtlasSprite> sprites = new LinkedHashMap<>();
    private final AtlasSprite missing = new AtlasSprite(MISSING);
    private final List<IconRegistrar> registrars = new ArrayList<>();
    private final List<Runnable> reloadListeners = new ArrayList<>();
    private int width;
    private int height;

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

    /**
     * Collects icons from every registrar, loads their images from {@code source} and lays them out.
     *
     * @param maxSize the largest texture the atlas may become in either direction
     * @return the finished atlas image
     */
    public BufferedImage stitch(TextureAtlas.ResourceSource source, int maxSize) {
        for (IconRegistrar registrar : this.registrars) {
            registrar.registerIcons(this);
        }

        Stitcher stitcher = new Stitcher(maxSize);
        Map<AtlasSprite, int[]> pixels = new IdentityHashMap<>();
        int[] missingPixels = createMissingPixels();
        this.missing.setSize(16, 16);
        pixels.put(this.missing, missingPixels);
        stitcher.add(this.missing);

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
            }

            stitcher.add(sprite);
        }

        stitcher.stitch();
        this.width = stitcher.getWidth();
        this.height = stitcher.getHeight();
        BufferedImage atlas = new BufferedImage(this.width, this.height, BufferedImage.TYPE_INT_ARGB);

        for (Map.Entry<AtlasSprite, int[]> entry : pixels.entrySet()) {
            AtlasSprite sprite = entry.getKey();
            atlas.setRGB(sprite.getX(), sprite.getY(), sprite.getWidth(), sprite.getHeight(), entry.getValue(), 0, sprite.getWidth());
        }

        for (Runnable listener : this.reloadListeners) {
            listener.run();
        }

        return atlas;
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
    }
}
