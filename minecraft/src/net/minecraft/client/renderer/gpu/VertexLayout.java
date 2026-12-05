package net.minecraft.client.renderer.gpu;

import org.lwjgl.opengl.GL46C;

/**
 * The one vertex layout everything is drawn with, 32 bytes a vertex, as {@link net.minecraft.client.renderer.Tesselator}
 * writes it:
 * <ul>
 * <li>0 position: three floats at 0
 * <li>1 texture coordinates: two floats at 12
 * <li>2 colour: four unsigned bytes at 20, red first, read as 0 to 1
 * <li>3 normal: three signed bytes at 24, read as -1 to 1 (a zero normal means "lit from all round")
 * <li>4 light: two shorts at 28, a {@link net.minecraft.world.level.LightColor} split in two: block light times 16 plus
 * 256 times the glow (0 to 15) plus 4096 times the place in front of the face at a corner of a block's (0 to 15, so
 * the short is negative from 8), then sky light times 16 plus 256 times the ambient occlusion (0 to 4, in sixteenths)
 * </ul>
 * A vertex buffer without some attribute leaves its array off; the shader then gets a single value for every vertex,
 * which {@link RenderSystem} sets from its current colour, normal and light.
 */
public final class VertexLayout {
    public static final int STRIDE = 32;
    public static final int POSITION = 0;
    public static final int UV = 1;
    public static final int COLOR = 2;
    public static final int NORMAL = 3;
    public static final int LIGHT = 4;
    /**
     * In the terrain's vertex arrays only: the corner of the section a vertex belongs to, relative to the camera, one to
     * a draw of a multi-draw (see {@link #createTerrainVertexArray}).
     */
    public static final int SECTION_OFFSET = 5;
    /** The size of a section offset: three floats. */
    public static final int SECTION_OFFSET_STRIDE = 12;
    public static final int HAS_UV = 1 << UV;
    public static final int HAS_COLOR = 1 << COLOR;
    public static final int HAS_NORMAL = 1 << NORMAL;
    public static final int HAS_LIGHT = 1 << LIGHT;
    static final int OPTIONAL = HAS_UV | HAS_COLOR | HAS_NORMAL | HAS_LIGHT;

    private VertexLayout() {
    }

    /** Makes a vertex array that reads this layout from a buffer, with only the position switched on. */
    static int createVertexArray(int buffer) {
        int vao = GL46C.glCreateVertexArrays();
        GL46C.glVertexArrayVertexBuffer(vao, 0, buffer, 0L, STRIDE);
        GL46C.glVertexArrayAttribFormat(vao, POSITION, 3, GL46C.GL_FLOAT, false, 0);
        GL46C.glVertexArrayAttribFormat(vao, UV, 2, GL46C.GL_FLOAT, false, 12);
        GL46C.glVertexArrayAttribFormat(vao, COLOR, 4, GL46C.GL_UNSIGNED_BYTE, true, 20);
        GL46C.glVertexArrayAttribFormat(vao, NORMAL, 3, GL46C.GL_BYTE, true, 24);
        GL46C.glVertexArrayAttribFormat(vao, LIGHT, 2, GL46C.GL_SHORT, false, 28);
        for (int attribute = POSITION; attribute <= LIGHT; attribute++) {
            GL46C.glVertexArrayAttribBinding(vao, attribute, 0);
        }

        GL46C.glEnableVertexArrayAttrib(vao, POSITION);
        GL46C.glVertexArrayElementBuffer(vao, QuadIndexBuffer.name());
        return vao;
    }

    /**
     * A vertex array for the terrain's multi-draws: vertices in this layout from one buffer, every attribute on (a
     * section's blocks always carry them all), and the section offset from a second buffer, three floats a draw, the
     * draw's base instance picking which (an attribute advancing once per instance). Indices are the shared quad indices.
     */
    public static int createTerrainVertexArray(int vertexBuffer, int offsetBuffer) {
        int vao = GL46C.glCreateVertexArrays();
        GL46C.glVertexArrayAttribFormat(vao, POSITION, 3, GL46C.GL_FLOAT, false, 0);
        GL46C.glVertexArrayAttribFormat(vao, UV, 2, GL46C.GL_FLOAT, false, 12);
        GL46C.glVertexArrayAttribFormat(vao, COLOR, 4, GL46C.GL_UNSIGNED_BYTE, true, 20);
        GL46C.glVertexArrayAttribFormat(vao, NORMAL, 3, GL46C.GL_BYTE, true, 24);
        GL46C.glVertexArrayAttribFormat(vao, LIGHT, 2, GL46C.GL_SHORT, false, 28);
        for (int attribute = POSITION; attribute <= LIGHT; attribute++) {
            GL46C.glVertexArrayAttribBinding(vao, attribute, 0);
            GL46C.glEnableVertexArrayAttrib(vao, attribute);
        }

        GL46C.glVertexArrayAttribFormat(vao, SECTION_OFFSET, 3, GL46C.GL_FLOAT, false, 0);
        GL46C.glVertexArrayAttribBinding(vao, SECTION_OFFSET, 1);
        GL46C.glVertexArrayBindingDivisor(vao, 1, 1);
        GL46C.glEnableVertexArrayAttrib(vao, SECTION_OFFSET);
        setTerrainBuffers(vao, vertexBuffer, offsetBuffer);
        GL46C.glVertexArrayElementBuffer(vao, QuadIndexBuffer.name());
        return vao;
    }

    /** Points a terrain vertex array at other buffers: after a buffer grew into a new one. */
    public static void setTerrainBuffers(int vao, int vertexBuffer, int offsetBuffer) {
        GL46C.glVertexArrayVertexBuffer(vao, 0, vertexBuffer, 0L, STRIDE);
        GL46C.glVertexArrayVertexBuffer(vao, 1, offsetBuffer, 0L, SECTION_OFFSET_STRIDE);
    }

    /** Switches a vertex array's optional attributes on or off to match a set of HAS_ bits; returns the new set. */
    static int setAttributes(int vao, int current, int wanted) {
        int changed = (current ^ wanted) & OPTIONAL;
        for (int attribute = UV; attribute <= LIGHT; attribute++) {
            int bit = 1 << attribute;
            if ((changed & bit) != 0) {
                if ((wanted & bit) != 0) {
                    GL46C.glEnableVertexArrayAttrib(vao, attribute);
                } else {
                    GL46C.glDisableVertexArrayAttrib(vao, attribute);
                }
            }
        }

        return wanted & OPTIONAL;
    }
}
