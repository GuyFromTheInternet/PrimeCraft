package net.minecraft.client.renderer;

import net.minecraft.client.particle.ParticleSprites;
import net.minecraft.world.item.Item;
import java.awt.Color;
import java.awt.Graphics;
import java.awt.image.BufferedImage;
import java.io.IOException;
import java.io.InputStream;
import java.nio.Buffer;
import java.nio.ByteBuffer;
import java.nio.IntBuffer;
import java.util.ArrayList;
import java.util.HashMap;
import java.util.List;
import java.util.Map;
import javax.imageio.ImageIO;
import net.minecraft.client.MemoryTracker;
import net.minecraft.client.Options;
import net.minecraft.client.renderer.ptexture.DynamicTexture;
import net.minecraft.client.renderer.texture.AtlasSprite;
import net.minecraft.client.renderer.texture.Icon;
import net.minecraft.client.renderer.texture.TextureAtlas;
import net.minecraft.client.skins.TexturePack;
import net.minecraft.client.skins.TexturePackRepository;
import net.minecraft.world.level.tile.Tile;
import org.lwjgl.opengl.GL11;

public class Textures {
    public static boolean MIPMAP = false;
    private HashMap<String, Integer> idMap = new HashMap<>();
    private HashMap<String, int[]> pixelsMap = new HashMap<>();
    private HashMap<Integer, BufferedImage> loadedImages = new HashMap<>();
    private IntBuffer ib = MemoryTracker.createIntBuffer(1);
    private ByteBuffer pixels = MemoryTracker.createByteBuffer(1048576);
    private List<DynamicTexture> dynamicTextures = new ArrayList<>();
    private Map<String, HttpTexture> httpTextures = new HashMap<>();
    private Options options;
    private boolean clamp = false;
    private boolean blur = false;
    private TexturePackRepository skins;
    private BufferedImage missingTexImage = new BufferedImage(64, 64, 2);
    private final Textures.Stitched blockAtlas = new Textures.Stitched(TextureAtlas.BLOCKS);
    private final Textures.Stitched itemAtlas = new Textures.Stitched(TextureAtlas.ITEMS);
    private final Textures.Stitched particleAtlas = new Textures.Stitched(TextureAtlas.PARTICLES);

    public Textures(TexturePackRepository skins, Options options) {
        this.skins = skins;
        this.options = options;
        Graphics g = this.missingTexImage.getGraphics();
        g.setColor(Color.WHITE);
        g.fillRect(0, 0, 64, 64);
        g.setColor(Color.BLACK);
        g.drawString("missingtex", 1, 10);
        g.dispose();
        this.blockAtlas.atlas.addRegistrar(Tile::registerAllIcons);
        this.itemAtlas.atlas.addRegistrar(Item::registerAllIcons);
        this.particleAtlas.atlas.addRegistrar(ParticleSprites::registerIcons);
    }

    /** The atlas all block textures are stitched into. */
    public TextureAtlas getBlockAtlas() {
        return this.blockAtlas.atlas;
    }

    /** The atlas all item textures (other than those of block items, which are block textures) are stitched into. */
    public TextureAtlas getItemAtlas() {
        return this.itemAtlas.atlas;
    }

    /** The atlas all particle sprites are stitched into. */
    public TextureAtlas getParticleAtlas() {
        return this.particleAtlas.atlas;
    }

    /** Binds the block atlas; geometry textured with block {@link Icon}s must be drawn with it bound. */
    public void bindBlockAtlas() {
        this.bind(this.blockAtlas);
    }

    /** Binds the item atlas, for drawing item {@link Icon}s. */
    public void bindItemAtlas() {
        this.bind(this.itemAtlas);
    }

    /** Binds the particle atlas, for drawing {@link ParticleSprites}. */
    public void bindParticleAtlas() {
        this.bind(this.particleAtlas);
    }

    /** Binds whichever atlas {@code item}'s icons are in. */
    public void bindIconAtlas(Item item) {
        if (item.hasBlockIcon()) {
            this.bindBlockAtlas();
        } else {
            this.bindItemAtlas();
        }
    }

    /**
     * (Re)builds every atlas from the selected texture pack and uploads it. Every texture is read from its own file,
     * so a texture pack only needs to contain the textures it actually changes.
     */
    public void reloadAtlases() {
        this.stitch(this.blockAtlas);
        this.stitch(this.itemAtlas);
        this.stitch(this.particleAtlas);
    }

    private void bind(Textures.Stitched stitched) {
        if (stitched.id < 0) {
            this.stitch(stitched);
        }

        GL11.glBindTexture(3553, stitched.id);
    }

    private void stitch(Textures.Stitched stitched) {
        TexturePack skin = this.skins.selected;
        BufferedImage image = stitched.atlas.stitch(skin::getResource, GL11.glGetInteger(GL11.GL_MAX_TEXTURE_SIZE));
        if (stitched.id < 0) {
            ((Buffer)this.ib).clear();
            MemoryTracker.genTextures(this.ib);
            stitched.id = this.ib.get(0);
        }

        this.loadTexture(image, stitched.id);
    }

    private ByteBuffer uploadBuffer(int bytes) {
        if (this.pixels.capacity() < bytes) {
            this.pixels = MemoryTracker.createByteBuffer(bytes);
        }

        ((Buffer)this.pixels).clear();
        return this.pixels;
    }

    public int[] loadPixels(String resourceName) {
        TexturePack skin = this.skins.selected;
        int[] cached = this.pixelsMap.get(resourceName);
        if (cached != null) {
            return cached;
        }

        try {
            int[] pixels = null;
            if (resourceName.startsWith("##")) {
                pixels = this.getPixels(this.makeStrip(this.readImage(skin.getResource(resourceName.substring(2)))));
            } else if (resourceName.startsWith("%clamp%")) {
                this.clamp = true;
                pixels = this.getPixels(this.readImage(skin.getResource(resourceName.substring(7))));
                this.clamp = false;
            } else if (resourceName.startsWith("%blur%")) {
                this.blur = true;
                pixels = this.getPixels(this.readImage(skin.getResource(resourceName.substring(6))));
                this.blur = false;
            } else {
                InputStream in = skin.getResource(resourceName);
                if (in == null) {
                    pixels = this.getPixels(this.missingTexImage);
                } else {
                    pixels = this.getPixels(this.readImage(in));
                }
            }

            this.pixelsMap.put(resourceName, pixels);
            return pixels;
        } catch (IOException e) {
            e.printStackTrace();
            int[] pixels = this.getPixels(this.missingTexImage);
            this.pixelsMap.put(resourceName, pixels);
            return pixels;
        }
    }

    private int[] getPixels(BufferedImage img) {
        int width = img.getWidth();
        int height = img.getHeight();
        int[] pixels = new int[width * height];
        img.getRGB(0, 0, width, height, pixels, 0, width);
        return pixels;
    }

    private int[] getPixels(BufferedImage img, int[] pixels) {
        int width = img.getWidth();
        int height = img.getHeight();
        img.getRGB(0, 0, width, height, pixels, 0, width);
        return pixels;
    }

    public int loadTexture(String resourceName) {
        TexturePack skin = this.skins.selected;
        Integer id = this.idMap.get(resourceName);
        if (id != null) {
            return id;
        }

        try {
            ((Buffer)this.ib).clear();
            MemoryTracker.genTextures(this.ib);
            int idx = this.ib.get(0);
            if (resourceName.startsWith("##")) {
                this.loadTexture(this.makeStrip(this.readImage(skin.getResource(resourceName.substring(2)))), idx);
            } else if (resourceName.startsWith("%clamp%")) {
                this.clamp = true;
                this.loadTexture(this.readImage(skin.getResource(resourceName.substring(7))), idx);
                this.clamp = false;
            } else if (resourceName.startsWith("%blur%")) {
                this.blur = true;
                this.loadTexture(this.readImage(skin.getResource(resourceName.substring(6))), idx);
                this.blur = false;
            } else {
                InputStream in = skin.getResource(resourceName);
                if (in == null) {
                    this.loadTexture(this.missingTexImage, idx);
                } else {
                    this.loadTexture(this.readImage(in), idx);
                }
            }

            this.idMap.put(resourceName, idx);
            return idx;
        } catch (IOException e) {
            e.printStackTrace();
            MemoryTracker.genTextures(this.ib);
            int id2 = this.ib.get(0);
            this.loadTexture(this.missingTexImage, id2);
            this.idMap.put(resourceName, id2);
            return id2;
        }
    }

    private BufferedImage makeStrip(BufferedImage source) {
        int cols = source.getWidth() / 16;
        BufferedImage out = new BufferedImage(16, source.getHeight() * cols, 2);
        Graphics g = out.getGraphics();

        for (int i = 0; i < cols; i++) {
            g.drawImage(source, -i * 16, i * source.getHeight(), null);
        }

        g.dispose();
        return out;
    }

    public int getTexture(BufferedImage img) {
        ((Buffer)this.ib).clear();
        MemoryTracker.genTextures(this.ib);
        int id = this.ib.get(0);
        this.loadTexture(img, id);
        this.loadedImages.put(id, img);
        return id;
    }

    public void loadTexture(BufferedImage img, int id) {
        GL11.glBindTexture(3553, id);
        if (MIPMAP) {
            GL11.glTexParameteri(3553, 10241, 9986);
            GL11.glTexParameteri(3553, 10240, 9728);
        } else {
            GL11.glTexParameteri(3553, 10241, 9728);
            GL11.glTexParameteri(3553, 10240, 9728);
        }

        if (this.blur) {
            GL11.glTexParameteri(3553, 10241, 9729);
            GL11.glTexParameteri(3553, 10240, 9729);
        }

        if (this.clamp) {
            GL11.glTexParameteri(3553, 10242, 10496);
            GL11.glTexParameteri(3553, 10243, 10496);
        } else {
            GL11.glTexParameteri(3553, 10242, 10497);
            GL11.glTexParameteri(3553, 10243, 10497);
        }

        int w = img.getWidth();
        int h = img.getHeight();
        int[] rawPixels = new int[w * h];
        byte[] newPixels = new byte[w * h * 4];
        img.getRGB(0, 0, w, h, rawPixels, 0, w);

        for (int i = 0; i < rawPixels.length; i++) {
            int a = rawPixels[i] >> 24 & 0xFF;
            int r = rawPixels[i] >> 16 & 0xFF;
            int g = rawPixels[i] >> 8 & 0xFF;
            int b = rawPixels[i] & 0xFF;
            if (this.options != null && this.options.anaglyph3d) {
                int rr = (r * 30 + g * 59 + b * 11) / 100;
                int gg = (r * 30 + g * 70) / 100;
                int bb = (r * 30 + b * 70) / 100;
                r = rr;
                g = gg;
                b = bb;
            }

            newPixels[i * 4 + 0] = (byte)r;
            newPixels[i * 4 + 1] = (byte)g;
            newPixels[i * 4 + 2] = (byte)b;
            newPixels[i * 4 + 3] = (byte)a;
        }

        this.uploadBuffer(newPixels.length).put(newPixels);
        ((Buffer)this.pixels).position(0).limit(newPixels.length);
        GL11.glTexImage2D(3553, 0, 6408, w, h, 0, 6408, 5121, this.pixels);
        if (MIPMAP) {
            for (int level = 1; level <= 4; level++) {
                int ow = w >> level - 1;
                int ww = w >> level;
                int hh = h >> level;

                for (int x = 0; x < ww; x++) {
                    for (int y = 0; y < hh; y++) {
                        int c0 = this.pixels.getInt((x * 2 + 0 + (y * 2 + 0) * ow) * 4);
                        int c1 = this.pixels.getInt((x * 2 + 1 + (y * 2 + 0) * ow) * 4);
                        int c2 = this.pixels.getInt((x * 2 + 1 + (y * 2 + 1) * ow) * 4);
                        int c3 = this.pixels.getInt((x * 2 + 0 + (y * 2 + 1) * ow) * 4);
                        int col = this.crispBlend(this.crispBlend(c0, c1), this.crispBlend(c2, c3));
                        this.pixels.putInt((x + y * ww) * 4, col);
                    }
                }

                GL11.glTexImage2D(3553, level, 6408, ww, hh, 0, 6408, 5121, this.pixels);
            }
        }
    }

    public void loadTexture(int[] rawPixels, int w, int h, int id) {
        GL11.glBindTexture(3553, id);
        if (MIPMAP) {
            GL11.glTexParameteri(3553, 10241, 9986);
            GL11.glTexParameteri(3553, 10240, 9728);
        } else {
            GL11.glTexParameteri(3553, 10241, 9728);
            GL11.glTexParameteri(3553, 10240, 9728);
        }

        if (this.blur) {
            GL11.glTexParameteri(3553, 10241, 9729);
            GL11.glTexParameteri(3553, 10240, 9729);
        }

        if (this.clamp) {
            GL11.glTexParameteri(3553, 10242, 10496);
            GL11.glTexParameteri(3553, 10243, 10496);
        } else {
            GL11.glTexParameteri(3553, 10242, 10497);
            GL11.glTexParameteri(3553, 10243, 10497);
        }

        byte[] newPixels = new byte[w * h * 4];

        for (int i = 0; i < rawPixels.length; i++) {
            int a = rawPixels[i] >> 24 & 0xFF;
            int r = rawPixels[i] >> 16 & 0xFF;
            int g = rawPixels[i] >> 8 & 0xFF;
            int b = rawPixels[i] & 0xFF;
            if (this.options != null && this.options.anaglyph3d) {
                int rr = (r * 30 + g * 59 + b * 11) / 100;
                int gg = (r * 30 + g * 70) / 100;
                int bb = (r * 30 + b * 70) / 100;
                r = rr;
                g = gg;
                b = bb;
            }

            newPixels[i * 4 + 0] = (byte)r;
            newPixels[i * 4 + 1] = (byte)g;
            newPixels[i * 4 + 2] = (byte)b;
            newPixels[i * 4 + 3] = (byte)a;
        }

        this.uploadBuffer(newPixels.length).put(newPixels);
        ((Buffer)this.pixels).position(0).limit(newPixels.length);
        GL11.glTexSubImage2D(3553, 0, 0, 0, w, h, 6408, 5121, this.pixels);
    }

    public void releaseTexture(int id) {
        this.loadedImages.remove(id);
        ((Buffer)this.ib).clear();
        this.ib.put(id);
        ((Buffer)this.ib).flip();
        GL11.glDeleteTextures(this.ib);
    }

    public int loadHttpTexture(String url, String backup) {
        HttpTexture texture = this.httpTextures.get(url);
        if (texture != null && texture.loadedImage != null && !texture.isLoaded) {
            if (texture.id < 0) {
                texture.id = this.getTexture(texture.loadedImage);
            } else {
                this.loadTexture(texture.loadedImage, texture.id);
            }

            texture.isLoaded = true;
        }

        if (texture != null && texture.id >= 0) {
            return texture.id;
        } else {
            return backup == null ? -1 : this.loadTexture(backup);
        }
    }

    public HttpTexture addHttpTexture(String url, HttpTextureProcessor processor) {
        HttpTexture texture = this.httpTextures.get(url);
        if (texture == null) {
            this.httpTextures.put(url, new HttpTexture(url, processor));
        } else {
            texture.count++;
        }

        return texture;
    }

    public void removeHttpTexture(String url) {
        HttpTexture texture = this.httpTextures.get(url);
        if (texture != null) {
            texture.count--;
            if (texture.count == 0) {
                if (texture.id >= 0) {
                    this.releaseTexture(texture.id);
                }

                this.httpTextures.remove(url);
            }
        }
    }

    public void addDynamicTexture(DynamicTexture dynamicTexture) {
        this.dynamicTextures.add(dynamicTexture);
        dynamicTexture.tick();
    }

    public void tick() {
        for (int i = 0; i < this.dynamicTextures.size(); i++) {
            DynamicTexture dynamicTexture = this.dynamicTextures.get(i);
            dynamicTexture.anaglyph3d = this.options.anaglyph3d;
            dynamicTexture.tick();
            this.uploadAnimation(dynamicTexture.atlas == DynamicTexture.ITEMS ? this.itemAtlas : this.blockAtlas, dynamicTexture);
        }

        for (int i = 0; i < this.dynamicTextures.size(); i++) {
            DynamicTexture dynamicTexture = this.dynamicTextures.get(i);
            if (dynamicTexture.copyTo > 0) {
                this.uploadBuffer(dynamicTexture.pixels.length).put(dynamicTexture.pixels);
                ((Buffer)this.pixels).position(0).limit(dynamicTexture.pixels.length);
                GL11.glBindTexture(3553, dynamicTexture.copyTo);
                GL11.glTexSubImage2D(3553, 0, 0, 0, 16, 16, 6408, 5121, this.pixels);
                if (MIPMAP) {
                    for (int level = 1; level <= 4; level++) {
                        int os = 16 >> level - 1;
                        int s = 16 >> level;

                        for (int x = 0; x < s; x++) {
                            for (int y = 0; y < s; y++) {
                                int c0 = this.pixels.getInt((x * 2 + 0 + (y * 2 + 0) * os) * 4);
                                int c1 = this.pixels.getInt((x * 2 + 1 + (y * 2 + 0) * os) * 4);
                                int c2 = this.pixels.getInt((x * 2 + 1 + (y * 2 + 1) * os) * 4);
                                int c3 = this.pixels.getInt((x * 2 + 0 + (y * 2 + 1) * os) * 4);
                                int col = this.smoothBlend(this.smoothBlend(c0, c1), this.smoothBlend(c2, c3));
                                this.pixels.putInt((x + y * s) * 4, col);
                            }
                        }

                        GL11.glTexSubImage2D(3553, level, 0, 0, s, s, 6408, 5121, this.pixels);
                    }
                }
            }
        }
    }

    /**
     * Copies a procedurally animated 16x16 frame into the atlas sprite it animates. The frame is tiled
     * {@code replicate} times in each direction and scaled to the sprite's real size, so animations keep working when
     * a texture pack uses larger textures.
     */
    private void uploadAnimation(Textures.Stitched stitched, DynamicTexture dynamicTexture) {
        Icon target = dynamicTexture.getTargetIcon();
        if (stitched.id < 0 || !(target instanceof AtlasSprite)) {
            return;
        }

        AtlasSprite sprite = (AtlasSprite)target;
        int w = sprite.getWidth();
        int h = sprite.getHeight();
        int cellW = Math.max(1, w / dynamicTexture.replicate);
        int cellH = Math.max(1, h / dynamicTexture.replicate);
        byte[] frame = new byte[w * h * 4];

        for (int y = 0; y < h; y++) {
            int sy = y % cellH * 16 / cellH;

            for (int x = 0; x < w; x++) {
                int sx = x % cellW * 16 / cellW;
                System.arraycopy(dynamicTexture.pixels, (sx + sy * 16) * 4, frame, (x + y * w) * 4, 4);
            }
        }

        GL11.glBindTexture(3553, stitched.id);
        ByteBuffer buffer = this.uploadBuffer(frame.length);
        buffer.put(frame);
        ((Buffer)buffer).position(0).limit(frame.length);
        GL11.glTexSubImage2D(3553, 0, sprite.getX(), sprite.getY(), w, h, 6408, 5121, buffer);
        if (MIPMAP) {
            for (int level = 1; level <= 4 && w >> level > 0 && h >> level > 0; level++) {
                int pw = w >> level - 1;
                int lw = w >> level;
                int lh = h >> level;
                byte[] mip = new byte[lw * lh * 4];

                for (int x = 0; x < lw; x++) {
                    for (int y = 0; y < lh; y++) {
                        int c0 = readPixel(frame, x * 2 + 0 + (y * 2 + 0) * pw);
                        int c1 = readPixel(frame, x * 2 + 1 + (y * 2 + 0) * pw);
                        int c2 = readPixel(frame, x * 2 + 1 + (y * 2 + 1) * pw);
                        int c3 = readPixel(frame, x * 2 + 0 + (y * 2 + 1) * pw);
                        writePixel(mip, x + y * lw, this.smoothBlend(this.smoothBlend(c0, c1), this.smoothBlend(c2, c3)));
                    }
                }

                frame = mip;
                buffer = this.uploadBuffer(frame.length);
                buffer.put(frame);
                ((Buffer)buffer).position(0).limit(frame.length);
                GL11.glTexSubImage2D(3553, level, sprite.getX() >> level, sprite.getY() >> level, lw, lh, 6408, 5121, buffer);
            }
        }
    }

    private static int readPixel(byte[] rgba, int index) {
        int i = index * 4;
        return (rgba[i + 3] & 0xFF) << 24 | (rgba[i] & 0xFF) << 16 | (rgba[i + 1] & 0xFF) << 8 | rgba[i + 2] & 0xFF;
    }

    private static void writePixel(byte[] rgba, int index, int argb) {
        int i = index * 4;
        rgba[i] = (byte)(argb >> 16);
        rgba[i + 1] = (byte)(argb >> 8);
        rgba[i + 2] = (byte)argb;
        rgba[i + 3] = (byte)(argb >> 24);
    }

    private int smoothBlend(int c0, int c1) {
        int a0 = (c0 & 0xFF000000) >> 24 & 0xFF;
        int a1 = (c1 & 0xFF000000) >> 24 & 0xFF;
        return (a0 + a1 >> 1 << 24) + ((c0 & 16711422) + (c1 & 16711422) >> 1);
    }

    private int crispBlend(int c0, int c1) {
        int a0 = (c0 & 0xFF000000) >> 24 & 0xFF;
        int a1 = (c1 & 0xFF000000) >> 24 & 0xFF;
        short a = 255;
        if (a0 + a1 == 0) {
            a0 = 1;
            a1 = 1;
            a = 0;
        }

        int r0 = (c0 >> 16 & 0xFF) * a0;
        int g0 = (c0 >> 8 & 0xFF) * a0;
        int b0 = (c0 & 0xFF) * a0;
        int r1 = (c1 >> 16 & 0xFF) * a1;
        int g1 = (c1 >> 8 & 0xFF) * a1;
        int b1 = (c1 & 0xFF) * a1;
        int r = (r0 + r1) / (a0 + a1);
        int g = (g0 + g1) / (a0 + a1);
        int b = (b0 + b1) / (a0 + a1);
        return a << 24 | r << 16 | g << 8 | b;
    }

    public void reloadAll() {
        TexturePack skin = this.skins.selected;

        for (int id : this.loadedImages.keySet()) {
            BufferedImage image = this.loadedImages.get(id);
            this.loadTexture(image, id);
        }

        for (HttpTexture httpTexture : this.httpTextures.values()) {
            httpTexture.isLoaded = false;
        }

        for (String name : this.idMap.keySet()) {
            try {
                BufferedImage image;
                if (name.startsWith("##")) {
                    image = this.makeStrip(this.readImage(skin.getResource(name.substring(2))));
                } else if (name.startsWith("%clamp%")) {
                    this.clamp = true;
                    image = this.readImage(skin.getResource(name.substring(7)));
                } else if (name.startsWith("%blur%")) {
                    this.blur = true;
                    image = this.readImage(skin.getResource(name.substring(6)));
                } else {
                    image = this.readImage(skin.getResource(name));
                }

                int id = this.idMap.get(name);
                this.loadTexture(image, id);
                this.blur = false;
                this.clamp = false;
            } catch (IOException e) {
                e.printStackTrace();
            }
        }

        for (String name : this.pixelsMap.keySet()) {
            try {
                BufferedImage img;
                if (name.startsWith("##")) {
                    img = this.makeStrip(this.readImage(skin.getResource(name.substring(2))));
                } else if (name.startsWith("%clamp%")) {
                    this.clamp = true;
                    img = this.readImage(skin.getResource(name.substring(7)));
                } else if (name.startsWith("%blur%")) {
                    this.blur = true;
                    img = this.readImage(skin.getResource(name.substring(6)));
                } else {
                    img = this.readImage(skin.getResource(name));
                }

                this.getPixels(img, this.pixelsMap.get(name));
                this.blur = false;
                this.clamp = false;
            } catch (IOException e) {
                e.printStackTrace();
            }
        }

        for (Textures.Stitched stitched : new Textures.Stitched[]{this.blockAtlas, this.itemAtlas, this.particleAtlas}) {
            if (stitched.id >= 0) {
                this.stitch(stitched);
            }
        }
    }

    private BufferedImage readImage(InputStream in) throws IOException {
        BufferedImage img = ImageIO.read(in);
        in.close();
        return img;
    }

    public void bind(int id) {
        if (id >= 0) {
            GL11.glBindTexture(3553, id);
        }
    }

    /** An atlas and the GL texture it is uploaded to (-1 until it is first built). */
    private static final class Stitched {
        final TextureAtlas atlas;
        int id = -1;

        Stitched(String basePath) {
            this.atlas = new TextureAtlas(basePath);
        }
    }
}
