package net.minecraft.client.renderer.gpu;

import java.nio.ByteBuffer;
import org.lwjgl.opengl.GL46C;

/**
 * Geometry kept on the graphics card and drawn as often as needed: a model's box, a section of the world. Build it
 * with {@link net.minecraft.client.renderer.Tesselator#end(Mesh)}; it draws with whatever state is current, the way a
 * display list did.
 */
public final class Mesh {
    private int buffer;
    private int vertexArray;
    private int attributes;
    private int mode;
    private int vertexCount;

    /** Replaces the mesh's geometry: vertices in {@link VertexLayout}, the attributes they carry, and how to draw them. */
    public void upload(ByteBuffer vertices, int vertexCount, int mode, int attributes) {
        if (this.buffer == 0) {
            this.buffer = GL46C.glCreateBuffers();
            this.vertexArray = VertexLayout.createVertexArray(this.buffer);
        }

        this.vertexCount = vertexCount;
        this.mode = mode;
        if (vertexCount == 0) {
            GL46C.glNamedBufferData(this.buffer, 0L, GL46C.GL_STATIC_DRAW);
            return;
        }

        GL46C.glNamedBufferData(this.buffer, vertices, GL46C.GL_STATIC_DRAW);
        FrameProfiler.upload(vertices.remaining());
        this.attributes = VertexLayout.setAttributes(this.vertexArray, this.attributes, attributes);
        if (mode == RenderSystem.QUADS) {
            QuadIndexBuffer.ensure(vertexCount / 4);
        }
    }

    public boolean isEmpty() {
        return this.vertexCount == 0;
    }

    /** Draws the mesh with the current state: matrices, colour, texture, lighting, fog. */
    public void draw() {
        if (this.vertexCount > 0) {
            RenderSystem.drawVertexArray(this.vertexArray, this.attributes, this.mode, 0, this.vertexCount);
        }
    }

    /** Frees the mesh's buffers; it can be filled again afterwards. */
    public void delete() {
        if (this.buffer != 0) {
            GL46C.glDeleteVertexArrays(this.vertexArray);
            GL46C.glDeleteBuffers(this.buffer);
            this.buffer = 0;
            this.vertexArray = 0;
            this.attributes = 0;
            this.vertexCount = 0;
        }
    }
}
