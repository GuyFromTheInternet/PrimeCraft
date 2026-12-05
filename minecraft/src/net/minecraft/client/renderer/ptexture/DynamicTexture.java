package net.minecraft.client.renderer.ptexture;

import java.awt.image.BufferedImage;
import java.io.IOException;
import java.io.InputStream;
import java.util.Arrays;
import java.util.Random;
import javax.imageio.ImageIO;
import net.minecraft.client.renderer.texture.Icon;

/**
 * A procedurally animated 16x16 texture, regenerated every tick and copied into the sprite named by
 * {@link #getTargetIcon()}, which lives in the block atlas ({@link #BLOCKS}) or in the item atlas ({@link #ITEMS}).
 */
public class DynamicTexture {
    public static final int BLOCKS = 0;
    public static final int ITEMS = 1;
    public byte[] pixels = new byte[1024];
    public boolean anaglyph3d = false;
    public int copyTo = 0;
    public int replicate = 1;
    /** The atlas the target sprite is in: {@link #BLOCKS} or {@link #ITEMS}. */
    public final int atlas;
    /**
     * The randoms this animation draws on. {@link #restart(long)} seeds them, so that an animation started over plays
     * out the same way every time.
     */
    protected final Random random = new Random();

    /** An animation for a block texture. */
    protected DynamicTexture() {
        this(BLOCKS);
    }

    protected DynamicTexture(int atlas) {
        this.atlas = atlas;
    }

    public void tick() {
    }

    /**
     * Starts the animation over from its first state, drawing from then on on randoms seeded with {@code seed}, so that it
     * plays the same frames every time, as the test harness wants (see Textures.resetAnimations). An animation with
     * state of its own clears that as well.
     */
    public void restart(long seed) {
        this.random.setSeed(seed);
    }

    /** Sets every value in the given arrays back to 0, for {@link #restart(long)}. */
    protected static void clear(float[]... arrays) {
        for (float[] array : arrays) {
            Arrays.fill(array, 0.0F);
        }
    }

    /** The atlas sprite this animation draws into, or null while there is none yet. */
    public Icon getTargetIcon() {
        return null;
    }

    /** Reads the 16x16 image at {@code path} on the classpath into {@code argb}, resampling it if it has another size. */
    protected static void readImage16(String path, int[] argb) {
        try (InputStream in = DynamicTexture.class.getResourceAsStream(path)) {
            if (in == null) {
                throw new IOException("Missing " + path);
            }

            BufferedImage image = ImageIO.read(in);
            for (int y = 0; y < 16; y++) {
                for (int x = 0; x < 16; x++) {
                    argb[x + y * 16] = image.getRGB(x * image.getWidth() / 16, y * image.getHeight() / 16);
                }
            }
        } catch (IOException e) {
            e.printStackTrace();
        }
    }
}
