package net.minecraft.client.renderer.gpu;

import org.lwjgl.opengl.GL46C;

/**
 * What every shader may read about the frame being drawn, the uniform block {@code Frame} at binding 0 (see
 * {@code shaders/include/frame.glsl}, whose layout this must match): the camera, the sky's colours, the fog, and the
 * light of the sun, the sky and the torches. The game fills it in once a frame, before drawing the world.
 */
public final class FrameUniforms {
    public static final int VIEW_INVERSE = 0;
    public static final int CAMERA = 16;
    public static final int VIEWPORT = 20;
    public static final int ZENITH = 24;
    public static final int HORIZON = 28;
    public static final int GLOW = 32;
    public static final int HALO = 36;
    public static final int SUN_DIR = 40;
    public static final int FOG_TINT = 44;
    public static final int MIST = 48;
    public static final int SNOW = 52;
    public static final int CAVE = 56;
    public static final int HAZE = 60;
    public static final int SCATTER = 64;
    public static final int SKY_AMBIENT = 68;
    public static final int SUN_LIGHT = 72;
    public static final int LIGHT_DIR = 76;
    public static final int AMBIENT_FLOOR = 80;
    public static final int TINT = 84;
    public static final int VOLUME = 88;
    public static final int SHADOW = 92;
    public static final int SHADOW_INFO = 108;
    public static final int POLLUTION = 112;
    public static final int POLLUTION_GLOW = 116;
    private static final int FLOATS = 120;
    private final float[] data = new float[FLOATS];
    private final int buffer;

    FrameUniforms() {
        this.buffer = GL46C.glCreateBuffers();
        GL46C.glNamedBufferData(this.buffer, FLOATS * 4L, GL46C.GL_DYNAMIC_DRAW);
        GL46C.glBindBufferBase(GL46C.GL_UNIFORM_BUFFER, 0, this.buffer);
        new Matrix4f().store(this.data, VIEW_INVERSE);
        this.set(FOG_TINT, 1.0F, 1.0F, 1.0F, 0.0F);
        this.set(TINT, 1.0F, 1.0F, 1.0F, 0.0F);
        this.set(SKY_AMBIENT, 1.0F, 1.0F, 1.0F, 0.0F);
        this.set(SUN_LIGHT, 0.0F, 0.0F, 0.0F, 1.0F);
        this.set(LIGHT_DIR, 0.0F, 1.0F, 0.0F, 0.0F);
        this.upload();
    }

    public void set(int offset, float x, float y, float z, float w) {
        this.data[offset] = x;
        this.data[offset + 1] = y;
        this.data[offset + 2] = z;
        this.data[offset + 3] = w;
    }

    /** Sets the first three of a vec4 from an RGB array, and its fourth. */
    public void set(int offset, float[] rgb, float w) {
        this.set(offset, rgb[0], rgb[1], rgb[2], w);
    }

    public void setMatrix(int offset, Matrix4f matrix) {
        matrix.store(this.data, offset);
    }

    /** Sends the values to the graphics card; draws after this see them. */
    public void upload() {
        GL46C.glNamedBufferSubData(this.buffer, 0L, this.data);
    }
}
