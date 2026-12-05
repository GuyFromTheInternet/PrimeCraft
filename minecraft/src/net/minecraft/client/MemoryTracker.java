package net.minecraft.client;

import java.nio.Buffer;
import java.nio.ByteBuffer;
import java.nio.ByteOrder;
import java.nio.FloatBuffer;
import java.nio.IntBuffer;
import java.util.ArrayList;
import java.util.List;
import org.lwjgl.opengl.GL46C;

/** Buffers for talking to OpenGL, and the textures the game has made, so that they can all be freed at the end. */
public class MemoryTracker {
    private static List<Integer> textures = new ArrayList<>();

    /**
     * Makes a 2D texture for each place left in the buffer. They are texture objects from the start (unlike names from
     * glGenTextures, which become one only when first bound), so they can be bound to a unit at once.
     */
    public static synchronized void createTextures(IntBuffer ib) {
        GL46C.glCreateTextures(GL46C.GL_TEXTURE_2D, ib);

        for (int i = ib.position(); i < ib.limit(); i++) {
            textures.add(ib.get(i));
        }
    }

    public static synchronized void release() {
        IntBuffer ib = createIntBuffer(textures.size());
        for (int i = 0; i < textures.size(); i++) {
            ib.put(textures.get(i));
        }

        ((Buffer)ib).flip();
        GL46C.glDeleteTextures(ib);
        textures.clear();
    }

    public static synchronized ByteBuffer createByteBuffer(int size) {
        return ByteBuffer.allocateDirect(size).order(ByteOrder.nativeOrder());
    }

    public static IntBuffer createIntBuffer(int size) {
        return createByteBuffer(size << 2).asIntBuffer();
    }

    public static FloatBuffer createFloatBuffer(int size) {
        return createByteBuffer(size << 2).asFloatBuffer();
    }
}
