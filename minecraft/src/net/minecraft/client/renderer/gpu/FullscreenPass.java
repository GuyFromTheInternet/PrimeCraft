package net.minecraft.client.renderer.gpu;

import org.lwjgl.opengl.GL46C;

/**
 * Draws shapes whose corners the vertex shader makes from the vertex number alone, so they need no vertex buffer: one
 * triangle over the whole viewport for passes that work on every pixel ({@code post/fullscreen.vsh}: the sky's dome,
 * the bloom, putting the frame together), or a square for the sun and the moon. Core OpenGL still wants a vertex array
 * bound to draw, so an empty one is.
 */
public final class FullscreenPass {
    private static int emptyArray;

    private FullscreenPass() {
    }

    /** Draws one triangle over the whole viewport with the program in use. */
    public static void draw() {
        drawGenerated(GL46C.GL_TRIANGLES, 3);
    }

    /** Draws count vertices in a mode (an OpenGL one, such as GL_TRIANGLE_STRIP) that the program in use makes itself. */
    public static void drawGenerated(int mode, int count) {
        if (emptyArray == 0) {
            emptyArray = GL46C.glCreateVertexArrays();
        }

        RenderSystem.bindVertexArray(emptyArray);
        GL46C.glDrawArrays(mode, 0, count);
    }
}
