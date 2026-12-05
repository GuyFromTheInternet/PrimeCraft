package net.minecraft.client.harness;

import net.minecraft.client.renderer.gpu.RenderSystem;
import org.lwjgl.opengl.GL46C;

/**
 * An offscreen framebuffer (colour and depth renderbuffers) that the game draws into instead of its window.
 * Its size is independent of the window, and reading it back is not affected by the window being hidden or covered.
 */
final class RenderTarget {
    private int framebuffer;
    private int colour;
    private int depth;
    int width;
    int height;

    void resize(int width, int height) {
        this.delete();
        this.width = width;
        this.height = height;
        this.framebuffer = GL46C.glGenFramebuffers();
        RenderSystem.bindFramebuffer(this.framebuffer);
        this.colour = GL46C.glGenRenderbuffers();
        GL46C.glBindRenderbuffer(GL46C.GL_RENDERBUFFER, this.colour);
        GL46C.glRenderbufferStorage(GL46C.GL_RENDERBUFFER, GL46C.GL_RGBA8, width, height);
        GL46C.glFramebufferRenderbuffer(GL46C.GL_FRAMEBUFFER, GL46C.GL_COLOR_ATTACHMENT0, GL46C.GL_RENDERBUFFER, this.colour);
        this.depth = GL46C.glGenRenderbuffers();
        GL46C.glBindRenderbuffer(GL46C.GL_RENDERBUFFER, this.depth);
        GL46C.glRenderbufferStorage(GL46C.GL_RENDERBUFFER, GL46C.GL_DEPTH24_STENCIL8, width, height);
        GL46C.glFramebufferRenderbuffer(GL46C.GL_FRAMEBUFFER, GL46C.GL_DEPTH_STENCIL_ATTACHMENT, GL46C.GL_RENDERBUFFER, this.depth);
        GL46C.glBindRenderbuffer(GL46C.GL_RENDERBUFFER, 0);
        int status = GL46C.glCheckFramebufferStatus(GL46C.GL_FRAMEBUFFER);
        if (status != GL46C.GL_FRAMEBUFFER_COMPLETE) {
            throw new IllegalStateException("Offscreen framebuffer " + width + "x" + height + " is incomplete (status 0x" + Integer.toHexString(status) + ")");
        }

        GL46C.glViewport(0, 0, width, height);
        GL46C.glClearColor(0.0F, 0.0F, 0.0F, 1.0F);
        GL46C.glClear(GL46C.GL_COLOR_BUFFER_BIT | GL46C.GL_DEPTH_BUFFER_BIT);
    }

    /** Directs drawing and pixel reads to this framebuffer. */
    void bind() {
        RenderSystem.bindFramebuffer(this.framebuffer);
        GL46C.glDrawBuffer(GL46C.GL_COLOR_ATTACHMENT0);
        GL46C.glReadBuffer(GL46C.GL_COLOR_ATTACHMENT0);
    }

    /** The framebuffer object's name, for code that draws elsewhere and must come back here. */
    int name() {
        return this.framebuffer;
    }

    private void delete() {
        if (this.framebuffer == 0) {
            return;
        }

        RenderSystem.bindFramebuffer(0);
        GL46C.glDeleteRenderbuffers(this.colour);
        GL46C.glDeleteRenderbuffers(this.depth);
        GL46C.glDeleteFramebuffers(this.framebuffer);
        this.framebuffer = 0;
    }
}
