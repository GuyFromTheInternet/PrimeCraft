package net.minecraft.client.renderer.gpu;

import org.lwjgl.opengl.GL46C;

/**
 * The picture of the world on its way to the screen. The world is drawn into a framebuffer of its own with two colour
 * buffers: the colour itself, in half floats so smooth gradients keep fine steps, and the glow that light sources
 * leave as they are drawn (see {@code core.fsh}); and a depth and stencil buffer. {@link #finish} then blurs the glow
 * into bloom ({@link Bloom}) and lays colour and bloom together onto the framebuffer that was in use before (the
 * window's, or the test harness's), dithered so the gradients do not band; the interface is drawn over that.
 */
public final class SceneTarget {
    /** How strongly the bloom lights up what is around a glowing thing. */
    private static final float BLOOM_STRENGTH = 1.3F;
    private static final float[] NO_GLOW = new float[]{0.0F, 0.0F, 0.0F, 0.0F};
    private int framebuffer;
    private int color;
    private int glow;
    private int depth;
    private int width;
    private int height;
    private int outer;
    private Bloom bloom;
    private Shader composite;

    /**
     * Starts drawing the world into this target, as big as the viewport about to be used; remembers the framebuffer
     * bound now, which {@link #finish} draws the frame into.
     */
    public void begin(int width, int height) {
        width = Math.max(width, 1);
        height = Math.max(height, 1);
        this.outer = RenderSystem.getFramebuffer();
        if (this.framebuffer == 0 || width != this.width || height != this.height) {
            this.allocate(width, height);
        }

        RenderSystem.bindFramebuffer(this.framebuffer);
    }

    /**
     * Clears the glow buffer to no glow. Clearing the colour fills every colour buffer with the clear colour, so this
     * goes right after each such clear.
     */
    public void clearGlow() {
        GL46C.glClearNamedFramebufferfv(this.framebuffer, GL46C.GL_COLOR, 1, NO_GLOW);
    }

    /** Lays the finished picture of the world, with its bloom if wanted, onto the framebuffer that was bound before. */
    public void finish(boolean withBloom) {
        int bloomTexture = 0;
        float strength = 0.0F;
        if (withBloom) {
            if (this.bloom == null) {
                this.bloom = new Bloom();
            }

            bloomTexture = this.bloom.render(this.glow, this.width, this.height);
            // The bloom adds every level of blur together; share the strength out among them.
            strength = BLOOM_STRENGTH / this.bloom.levels();
        }

        RenderSystem.bindFramebuffer(this.outer);
        RenderSystem.viewport(0, 0, this.width, this.height);
        RenderSystem.disableDepthTest();
        RenderSystem.disableBlend();
        RenderSystem.disableCull();
        RenderSystem.colorMask(true, true, true, true);
        if (this.composite == null) {
            this.composite = Shader.load("composite", "post/fullscreen.vsh", null, "post/composite.fsh");
        }

        this.composite.use();
        this.composite.setFloat("uBloomStrength", strength);
        RenderSystem.bindTexture(0, this.color);
        RenderSystem.bindTexture(1, bloomTexture);
        FullscreenPass.draw();
        RenderSystem.bindTexture(1, 0);
        RenderSystem.enableDepthTest();
        RenderSystem.enableCull();
    }

    private void allocate(int width, int height) {
        this.delete();
        this.width = width;
        this.height = height;
        this.color = texture(GL46C.GL_RGBA16F, width, height, GL46C.GL_NEAREST);
        this.glow = texture(GL46C.GL_R11F_G11F_B10F, width, height, GL46C.GL_LINEAR);
        this.depth = texture(GL46C.GL_DEPTH24_STENCIL8, width, height, GL46C.GL_NEAREST);
        this.framebuffer = GL46C.glCreateFramebuffers();
        GL46C.glNamedFramebufferTexture(this.framebuffer, GL46C.GL_COLOR_ATTACHMENT0, this.color, 0);
        GL46C.glNamedFramebufferTexture(this.framebuffer, GL46C.GL_COLOR_ATTACHMENT1, this.glow, 0);
        GL46C.glNamedFramebufferTexture(this.framebuffer, GL46C.GL_DEPTH_STENCIL_ATTACHMENT, this.depth, 0);
        GL46C.glNamedFramebufferDrawBuffers(this.framebuffer, new int[]{GL46C.GL_COLOR_ATTACHMENT0, GL46C.GL_COLOR_ATTACHMENT1});
        GL46C.glNamedFramebufferReadBuffer(this.framebuffer, GL46C.GL_COLOR_ATTACHMENT0);
        int status = GL46C.glCheckNamedFramebufferStatus(this.framebuffer, GL46C.GL_FRAMEBUFFER);
        if (status != GL46C.GL_FRAMEBUFFER_COMPLETE) {
            throw new IllegalStateException("Scene framebuffer " + width + "x" + height + " is incomplete (status 0x" + Integer.toHexString(status) + ")");
        }
    }

    /** A texture of one level, clamped at its edges, filtered as given. */
    static int texture(int format, int width, int height, int filter) {
        int texture = GL46C.glCreateTextures(GL46C.GL_TEXTURE_2D);
        GL46C.glTextureStorage2D(texture, 1, format, width, height);
        GL46C.glTextureParameteri(texture, GL46C.GL_TEXTURE_MIN_FILTER, filter);
        GL46C.glTextureParameteri(texture, GL46C.GL_TEXTURE_MAG_FILTER, filter);
        GL46C.glTextureParameteri(texture, GL46C.GL_TEXTURE_WRAP_S, GL46C.GL_CLAMP_TO_EDGE);
        GL46C.glTextureParameteri(texture, GL46C.GL_TEXTURE_WRAP_T, GL46C.GL_CLAMP_TO_EDGE);
        return texture;
    }

    private void delete() {
        if (this.framebuffer == 0) {
            return;
        }

        GL46C.glDeleteFramebuffers(this.framebuffer);
        RenderSystem.deleteTexture(this.color);
        RenderSystem.deleteTexture(this.glow);
        RenderSystem.deleteTexture(this.depth);
        this.framebuffer = 0;
    }
}
