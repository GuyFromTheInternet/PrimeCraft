package net.minecraft.client.renderer.gpu;

import org.lwjgl.opengl.GL46C;

/**
 * Bloom: the soft light that spreads round torches, lava, glowstone and everything else that glows. The glow buffer is
 * shrunk step by step to half its size each time, down to a few pixels, blurring as it goes ({@code bloom_down.fsh});
 * then each step is blurred once more and added onto the next bigger one on the way back up ({@code bloom_up.fsh}).
 * The top step ends up holding every size of blur at once, from a tight halo to a wide haze, which is how light
 * scattering in the eye and the air falls off. It is half the size of the screen, and the screen adds it on smoothly.
 */
final class Bloom {
    private static final int MAX_LEVELS = 7;
    /** Steps stop shrinking once the smaller side would go below this many pixels. */
    private static final int SMALLEST = 4;
    private final int[] textures = new int[MAX_LEVELS];
    private final int[] framebuffers = new int[MAX_LEVELS];
    private final int[] widths = new int[MAX_LEVELS];
    private final int[] heights = new int[MAX_LEVELS];
    private final Shader firstDown;
    private final Shader down;
    private final Shader up;
    private int levels;
    private int width;
    private int height;

    Bloom() {
        this.firstDown = Shader.load("bloom_down_first", "post/fullscreen.vsh", null, "post/bloom_down.fsh", "KARIS");
        this.down = Shader.load("bloom_down", "post/fullscreen.vsh", null, "post/bloom_down.fsh");
        this.up = Shader.load("bloom_up", "post/fullscreen.vsh", null, "post/bloom_up.fsh");
    }

    int levels() {
        return this.levels;
    }

    /**
     * Makes the bloom of a glow texture of the given size, and returns the texture that holds it (half the size). Leaves
     * blending off and the colour mask fully open, and binds framebuffers of its own.
     */
    int render(int glow, int width, int height) {
        if (width != this.width || height != this.height) {
            this.allocate(width, height);
        }

        RenderSystem.disableDepthTest();
        RenderSystem.disableCull();
        RenderSystem.disableBlend();
        RenderSystem.colorMask(true, true, true, true);
        int source = glow;
        int sourceWidth = width;
        int sourceHeight = height;

        for (int i = 0; i < this.levels; i++) {
            Shader shader = i == 0 ? this.firstDown : this.down;
            RenderSystem.bindFramebuffer(this.framebuffers[i]);
            RenderSystem.viewport(0, 0, this.widths[i], this.heights[i]);
            shader.use();
            shader.setVec2("uTexel", 1.0F / sourceWidth, 1.0F / sourceHeight);
            RenderSystem.bindTexture(source);
            FullscreenPass.draw();
            source = this.textures[i];
            sourceWidth = this.widths[i];
            sourceHeight = this.heights[i];
        }

        RenderSystem.enableBlend();
        RenderSystem.blendFunc(GL46C.GL_ONE, GL46C.GL_ONE);
        this.up.use();

        for (int i = this.levels - 1; i > 0; i--) {
            RenderSystem.bindFramebuffer(this.framebuffers[i - 1]);
            RenderSystem.viewport(0, 0, this.widths[i - 1], this.heights[i - 1]);
            this.up.setVec2("uTexel", 1.0F / this.widths[i], 1.0F / this.heights[i]);
            RenderSystem.bindTexture(this.textures[i]);
            FullscreenPass.draw();
        }

        RenderSystem.blendFunc(GL46C.GL_SRC_ALPHA, GL46C.GL_ONE_MINUS_SRC_ALPHA);
        RenderSystem.disableBlend();
        return this.textures[0];
    }

    private void allocate(int width, int height) {
        this.delete();
        this.width = width;
        this.height = height;
        int w = width;
        int h = height;
        this.levels = 0;

        while (this.levels < MAX_LEVELS && Math.min(w / 2, h / 2) >= SMALLEST) {
            w /= 2;
            h /= 2;
            int i = this.levels++;
            this.widths[i] = w;
            this.heights[i] = h;
            this.textures[i] = SceneTarget.texture(GL46C.GL_R11F_G11F_B10F, w, h, GL46C.GL_LINEAR);
            this.framebuffers[i] = GL46C.glCreateFramebuffers();
            GL46C.glNamedFramebufferTexture(this.framebuffers[i], GL46C.GL_COLOR_ATTACHMENT0, this.textures[i], 0);
        }
    }

    private void delete() {
        for (int i = 0; i < this.levels; i++) {
            GL46C.glDeleteFramebuffers(this.framebuffers[i]);
            RenderSystem.deleteTexture(this.textures[i]);
        }

        this.levels = 0;
    }
}
