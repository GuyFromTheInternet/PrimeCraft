package net.minecraft.client.renderer.texture;

/**
 * One texture stitched into a {@link TextureAtlas}.
 *
 * <p>A sprite object lives as long as its atlas: rebuilding the atlas (for example after a texture pack change) only
 * moves and resizes it, so anything holding an {@link Icon} keeps seeing the current texture.
 */
public class AtlasSprite implements Icon {
    private final String name;
    private int x;
    private int y;
    private int width = 16;
    private int height = 16;
    private float u0;
    private float u1 = 1.0F;
    private float v0;
    private float v1 = 1.0F;
    /** The texels round it in the atlas that repeat its edges: 1 in an atlas without mipmaps, more in one with them. */
    private int padding;
    /** How its mipmaps are made, for an atlas with them: the same for each frame of an animated one. */
    private SpriteMipmaps.Strategy strategy = SpriteMipmaps.Strategy.MEAN;

    AtlasSprite(String name) {
        this.name = name;
    }

    void setSize(int width, int height) {
        this.width = width;
        this.height = height;
    }

    void place(int x, int y, int atlasWidth, int atlasHeight, int padding) {
        this.x = x;
        this.y = y;
        this.padding = padding;
        this.u0 = (float)x / atlasWidth;
        this.u1 = (float)(x + this.width) / atlasWidth;
        this.v0 = (float)y / atlasHeight;
        this.v1 = (float)(y + this.height) / atlasHeight;
    }

    @Override
    public String getName() {
        return this.name;
    }

    /** Left edge of the sprite in atlas pixels. */
    public int getX() {
        return this.x;
    }

    /** Top edge of the sprite in atlas pixels. */
    public int getY() {
        return this.y;
    }

    /** How many texels round the sprite in the atlas repeat its edges (see {@link Stitcher}). */
    public int getPadding() {
        return this.padding;
    }

    SpriteMipmaps.Strategy getStrategy() {
        return this.strategy;
    }

    void setStrategy(SpriteMipmaps.Strategy strategy) {
        this.strategy = strategy;
    }

    @Override
    public int getWidth() {
        return this.width;
    }

    @Override
    public int getHeight() {
        return this.height;
    }

    @Override
    public float getU0() {
        return this.u0;
    }

    @Override
    public float getU1() {
        return this.u1;
    }

    @Override
    public float getV0() {
        return this.v0;
    }

    @Override
    public float getV1() {
        return this.v1;
    }

    @Override
    public float getU(double offset) {
        return this.u0 + (float)((this.u1 - this.u0) * offset / 16.0);
    }

    @Override
    public float getV(double offset) {
        return this.v0 + (float)((this.v1 - this.v0) * offset / 16.0);
    }

    @Override
    public String toString() {
        return "AtlasSprite{" + this.name + " @ " + this.x + "," + this.y + " " + this.width + "x" + this.height + "}";
    }
}
