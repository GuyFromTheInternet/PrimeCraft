package net.minecraft.client.harness;

import org.lwjgl.opengl.ContextCapabilities;
import org.lwjgl.opengl.EXTFramebufferObject;
import org.lwjgl.opengl.GL11;
import org.lwjgl.opengl.GL14;
import org.lwjgl.opengl.GL30;
import org.lwjgl.opengl.GLContext;

/**
 * An offscreen framebuffer (colour and depth renderbuffers) that the game draws into instead of its window.
 * Its size is independent of the window, and reading it back is not affected by the window being hidden or covered.
 */
final class RenderTarget {
    private final boolean core;
    private int framebuffer;
    private int colour;
    private int depth;
    int width;
    int height;

    RenderTarget() {
        ContextCapabilities caps = GLContext.getCapabilities();
        if (caps.OpenGL30) {
            this.core = true;
        } else if (caps.GL_EXT_framebuffer_object) {
            this.core = false;
        } else {
            throw new IllegalStateException("This OpenGL driver has no framebuffer objects; run the harness with --window visible");
        }
    }

    static boolean isSupported() {
        ContextCapabilities caps = GLContext.getCapabilities();
        return caps.OpenGL30 || caps.GL_EXT_framebuffer_object;
    }

    void resize(int width, int height) {
        this.delete();
        this.width = width;
        this.height = height;
        if (this.core) {
            this.framebuffer = GL30.glGenFramebuffers();
            GL30.glBindFramebuffer(GL30.GL_FRAMEBUFFER, this.framebuffer);
            this.colour = GL30.glGenRenderbuffers();
            GL30.glBindRenderbuffer(GL30.GL_RENDERBUFFER, this.colour);
            GL30.glRenderbufferStorage(GL30.GL_RENDERBUFFER, GL11.GL_RGBA8, width, height);
            GL30.glFramebufferRenderbuffer(GL30.GL_FRAMEBUFFER, GL30.GL_COLOR_ATTACHMENT0, GL30.GL_RENDERBUFFER, this.colour);
            this.depth = GL30.glGenRenderbuffers();
            GL30.glBindRenderbuffer(GL30.GL_RENDERBUFFER, this.depth);
            GL30.glRenderbufferStorage(GL30.GL_RENDERBUFFER, GL14.GL_DEPTH_COMPONENT24, width, height);
            GL30.glFramebufferRenderbuffer(GL30.GL_FRAMEBUFFER, GL30.GL_DEPTH_ATTACHMENT, GL30.GL_RENDERBUFFER, this.depth);
            GL30.glBindRenderbuffer(GL30.GL_RENDERBUFFER, 0);
            int status = GL30.glCheckFramebufferStatus(GL30.GL_FRAMEBUFFER);
            if (status != GL30.GL_FRAMEBUFFER_COMPLETE) {
                throw new IllegalStateException("Offscreen framebuffer " + width + "x" + height + " is incomplete (status 0x" + Integer.toHexString(status) + ")");
            }
        } else {
            this.framebuffer = EXTFramebufferObject.glGenFramebuffersEXT();
            EXTFramebufferObject.glBindFramebufferEXT(EXTFramebufferObject.GL_FRAMEBUFFER_EXT, this.framebuffer);
            this.colour = EXTFramebufferObject.glGenRenderbuffersEXT();
            EXTFramebufferObject.glBindRenderbufferEXT(EXTFramebufferObject.GL_RENDERBUFFER_EXT, this.colour);
            EXTFramebufferObject.glRenderbufferStorageEXT(EXTFramebufferObject.GL_RENDERBUFFER_EXT, GL11.GL_RGBA8, width, height);
            EXTFramebufferObject.glFramebufferRenderbufferEXT(
                EXTFramebufferObject.GL_FRAMEBUFFER_EXT, EXTFramebufferObject.GL_COLOR_ATTACHMENT0_EXT, EXTFramebufferObject.GL_RENDERBUFFER_EXT, this.colour
            );
            this.depth = EXTFramebufferObject.glGenRenderbuffersEXT();
            EXTFramebufferObject.glBindRenderbufferEXT(EXTFramebufferObject.GL_RENDERBUFFER_EXT, this.depth);
            EXTFramebufferObject.glRenderbufferStorageEXT(EXTFramebufferObject.GL_RENDERBUFFER_EXT, GL14.GL_DEPTH_COMPONENT24, width, height);
            EXTFramebufferObject.glFramebufferRenderbufferEXT(
                EXTFramebufferObject.GL_FRAMEBUFFER_EXT, EXTFramebufferObject.GL_DEPTH_ATTACHMENT_EXT, EXTFramebufferObject.GL_RENDERBUFFER_EXT, this.depth
            );
            EXTFramebufferObject.glBindRenderbufferEXT(EXTFramebufferObject.GL_RENDERBUFFER_EXT, 0);
            int status = EXTFramebufferObject.glCheckFramebufferStatusEXT(EXTFramebufferObject.GL_FRAMEBUFFER_EXT);
            if (status != EXTFramebufferObject.GL_FRAMEBUFFER_COMPLETE_EXT) {
                throw new IllegalStateException("Offscreen framebuffer " + width + "x" + height + " is incomplete (status 0x" + Integer.toHexString(status) + ")");
            }
        }

        GL11.glViewport(0, 0, width, height);
        GL11.glClearColor(0.0F, 0.0F, 0.0F, 1.0F);
        GL11.glClear(GL11.GL_COLOR_BUFFER_BIT | GL11.GL_DEPTH_BUFFER_BIT);
    }

    /** Directs drawing and pixel reads to this framebuffer. */
    void bind() {
        if (this.core) {
            GL30.glBindFramebuffer(GL30.GL_FRAMEBUFFER, this.framebuffer);
            GL11.glDrawBuffer(GL30.GL_COLOR_ATTACHMENT0);
            GL11.glReadBuffer(GL30.GL_COLOR_ATTACHMENT0);
        } else {
            EXTFramebufferObject.glBindFramebufferEXT(EXTFramebufferObject.GL_FRAMEBUFFER_EXT, this.framebuffer);
            GL11.glDrawBuffer(EXTFramebufferObject.GL_COLOR_ATTACHMENT0_EXT);
            GL11.glReadBuffer(EXTFramebufferObject.GL_COLOR_ATTACHMENT0_EXT);
        }
    }

    private void delete() {
        if (this.framebuffer == 0) {
            return;
        }

        if (this.core) {
            GL30.glBindFramebuffer(GL30.GL_FRAMEBUFFER, 0);
            GL30.glDeleteRenderbuffers(this.colour);
            GL30.glDeleteRenderbuffers(this.depth);
            GL30.glDeleteFramebuffers(this.framebuffer);
        } else {
            EXTFramebufferObject.glBindFramebufferEXT(EXTFramebufferObject.GL_FRAMEBUFFER_EXT, 0);
            EXTFramebufferObject.glDeleteRenderbuffersEXT(this.colour);
            EXTFramebufferObject.glDeleteRenderbuffersEXT(this.depth);
            EXTFramebufferObject.glDeleteFramebuffersEXT(this.framebuffer);
        }

        this.framebuffer = 0;
    }
}
