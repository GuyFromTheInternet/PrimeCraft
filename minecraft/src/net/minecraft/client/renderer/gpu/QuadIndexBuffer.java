package net.minecraft.client.renderer.gpu;

import java.nio.IntBuffer;
import org.lwjgl.opengl.GL46C;
import org.lwjgl.system.MemoryUtil;

/**
 * Indices that draw quads as pairs of triangles (0 1 2, 2 3 0, then the same four on), shared by every vertex array.
 * OpenGL's core profile has no quads; the game builds everything from them, so each quad's four vertices are drawn
 * through these indices instead of being repeated.
 */
public final class QuadIndexBuffer {
    private static int buffer;
    private static int quads;

    private QuadIndexBuffer() {
    }

    public static int name() {
        if (buffer == 0) {
            buffer = GL46C.glCreateBuffers();
            grow(16384);
        }

        return buffer;
    }

    /** Makes sure there are indices for at least this many quads. The buffer keeps its name when it grows. */
    public static void ensure(int needed) {
        name();
        if (needed > quads) {
            grow(Math.max(needed, quads * 2));
        }
    }

    private static void grow(int count) {
        IntBuffer indices = MemoryUtil.memAllocInt(count * 6);
        try {
            for (int q = 0; q < count; q++) {
                int v = q * 4;
                indices.put(v).put(v + 1).put(v + 2).put(v + 2).put(v + 3).put(v);
            }

            indices.flip();
            GL46C.glNamedBufferData(buffer, indices, GL46C.GL_STATIC_DRAW);
        } finally {
            MemoryUtil.memFree(indices);
        }

        quads = count;
    }
}
