package net.minecraft.client;

import java.nio.Buffer;
import java.nio.ByteBuffer;
import java.nio.ByteOrder;
import java.nio.FloatBuffer;
import java.nio.IntBuffer;
import java.util.ArrayList;
import java.util.List;
import org.lwjgl.opengl.GL11;

public class MemoryTracker {
    private static List<Integer> lists = new ArrayList<>();
    private static List<Integer> textures = new ArrayList<>();

    public static synchronized int genLists(int count) {
        int id = GL11.glGenLists(count);
        lists.add(id);
        lists.add(count);
        return id;
    }

    public static synchronized void genTextures(IntBuffer ib) {
        GL11.glGenTextures(ib);

        for (int i = ib.position(); i < ib.limit(); i++) {
            textures.add(ib.get(i));
        }
    }

    public static synchronized void release(int id) {
        int index = lists.indexOf(id);
        GL11.glDeleteLists(lists.get(index), lists.get(index + 1));
        lists.remove(index);
        lists.remove(index);
    }

    public static synchronized void release() {
        for (int i = 0; i < lists.size(); i += 2) {
            GL11.glDeleteLists(lists.get(i), lists.get(i + 1));
        }

        IntBuffer ib = createIntBuffer(textures.size());
        ((Buffer)ib).flip();
        GL11.glDeleteTextures(ib);

        for (int i = 0; i < textures.size(); i++) {
            ib.put(textures.get(i));
        }

        ((Buffer)ib).flip();
        GL11.glDeleteTextures(ib);
        lists.clear();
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
