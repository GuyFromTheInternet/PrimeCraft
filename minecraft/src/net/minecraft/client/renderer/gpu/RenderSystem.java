package net.minecraft.client.renderer.gpu;

import java.nio.ByteBuffer;
import java.util.Arrays;
import org.lwjgl.opengl.GL46C;
import org.lwjgl.system.MemoryStack;

/**
 * The game's drawing state and its only way to draw, on an OpenGL 4.6 core context.
 *
 * <p>OpenGL's core profile has no fixed-function pipeline: no matrix stacks, no glColor, no lighting, no fog, no
 * alpha test, no quads. The game was written against those, so this class keeps them as state of its own: three matrix
 * stacks (model-view, projection, texture), a current colour, normal and light, and switches for texturing, the alpha
 * test, fog, item lighting and world lighting. Every draw hands that state to the shaders in {@code /shaders/}, which do
 * what the fixed pipeline did and more: the world's light, the sky-coloured fog and the glow of light sources.
 *
 * <p>The switches that OpenGL still has (blending, depth, culling, polygon offset, colour masks) go straight to OpenGL,
 * remembered here so that unchanged state is not set again. Nothing else may change them behind this class's back.
 *
 * <p>Everything here runs on the game's thread, which owns the context.
 */
public final class RenderSystem {
    public static final int MODELVIEW = 5888;
    public static final int PROJECTION = 5889;
    public static final int TEXTURE = 5890;
    /** Drawing modes, as OpenGL numbers them; quads are drawn as two triangles each. */
    public static final int LINES = 1;
    public static final int LINE_LOOP = 2;
    public static final int LINE_STRIP = 3;
    public static final int TRIANGLES = 4;
    public static final int TRIANGLE_STRIP = 5;
    public static final int TRIANGLE_FAN = 6;
    public static final int QUADS = 7;
    /** Sky and block light 15, no glow: what something without a light of its own is drawn with. */
    public static final int FULL_BRIGHT = 15 << 20 | 15 << 4;
    /** The texture unit the bound texture's emission map goes on, read by core.fsh. */
    public static final int EMISSION_UNIT = 2;
    // Shader switches; frame.glsl has the same numbers.
    static final int FLAG_TEXTURE = 1;
    static final int FLAG_ALPHA_TEST = 2;
    static final int FLAG_FOG = 4;
    static final int FLAG_ITEM_LIGHT = 8;
    static final int FLAG_WORLD_LIGHT = 16;
    static final int FLAG_SMOOTH_LIGHT = 32;
    static final int FLAG_TERRAIN = 64;
    private static final MatrixStack modelView = new MatrixStack("model-view", 64);
    private static final MatrixStack projection = new MatrixStack("projection", 16);
    private static final MatrixStack textureMatrix = new MatrixStack("texture", 8);
    private static MatrixStack current = modelView;
    private static int flags = 0;
    private static float alphaThreshold = 0.1F;
    private static float fogStart = 0.0F;
    private static float fogEnd = 1.0F;
    private static float fogDensity = 0.0F;
    private static int fogMode = 0;
    private static final float[] fogColor = new float[]{0.0F, 0.0F, 0.0F, 1.0F};
    private static final float[] itemLight0 = new float[]{0.0F, 1.0F, 0.0F};
    private static final float[] itemLight1 = new float[]{0.0F, 1.0F, 0.0F};
    /** Where all of what is drawn reads the world's light, relative to the camera, if w is 1; see setLightPoint. */
    private static final float[] lightPoint = new float[4];
    private static float lineWidth = 1.0F;
    private static int stateVersion;
    private static float red = 1.0F;
    private static float green = 1.0F;
    private static float blue = 1.0F;
    private static float alpha = 1.0F;
    private static float normalX = 0.0F;
    private static float normalY = 0.0F;
    private static float normalZ = 1.0F;
    private static int light = FULL_BRIGHT;
    // OpenGL state as last set.
    private static boolean blend;
    private static boolean depthTest;
    private static boolean cull;
    private static boolean polygonOffset;
    private static boolean depthMask = true;
    private static int blendSrc = GL46C.GL_ONE;
    private static int blendDst = GL46C.GL_ZERO;
    private static int depthFunc = GL46C.GL_LESS;
    private static boolean maskRed = true;
    private static boolean maskGreen = true;
    private static boolean maskBlue = true;
    private static boolean maskAlpha = true;
    private static boolean glowMask = true;
    private static int boundTexture = -1;
    private static int boundEmission = -1;
    /** The emission map of each texture that has one, by texture name; see {@link #setEmissionMap}. */
    private static int[] emissionMaps = new int[64];
    /** One pixel of full emission, bound with every texture that has no map of its own. */
    private static int fullEmission;
    private static int boundVertexArray = -1;
    private static int framebuffer;
    private static int viewportWidth = 1;
    private static int viewportHeight = 1;
    private static CoreProgram worldProgram;
    private static CoreProgram lineProgram;
    /** Draws only depth, for the sun's shadow map; see {@link #beginShadowPass()}. */
    private static CoreProgram shadowProgram;
    /** The world's terrain, many sections in one multi-draw (see {@link #drawTerrain}): the same programs, built with TERRAIN. */
    private static CoreProgram terrainProgram;
    private static CoreProgram terrainShadowProgram;
    private static boolean shadowPass;
    // The state as it was when the shadow pass began, put back when it ends.
    private static int savedFlags;
    private static float savedAlphaThreshold;
    private static boolean savedBlend;
    private static boolean savedCull;
    private static boolean savedDepthTest;
    private static boolean savedDepthMask;
    private static int savedDepthFunc;
    private static int savedViewportWidth;
    private static int savedViewportHeight;
    private static FrameUniforms frame;
    private static int streamBuffer;
    /**
     * Vertex arrays reading the stream buffer, one for each set of optional attributes a draw may carry (by its HAS_
     * bits), each made with those switched on the first time a draw needs it. A draw picks the one for its set:
     * switching attributes on and off on one vertex array, draw by draw, costs the driver far more than binding another
     * (a few microseconds each, most of the frame with a few hundred dropped items in view).
     */
    private static final int[] streamArrays = new int[VertexLayout.OPTIONAL + 1];
    private static long streamOffset;
    private static long streamCapacity = 32L << 20;
    private static final float[] normalMatrix = new float[9];
    private static final float[] matrixFloats = new float[16];

    private RenderSystem() {
    }

    /** Builds the shaders and buffers; once, right after the context is made. */
    public static void init() {
        worldProgram = new CoreProgram(Shader.load("core", "core.vsh", null, "core.fsh"));
        lineProgram = new CoreProgram(Shader.load("core_lines", "core.vsh", "core_lines.gsh", "core.fsh", "LINES"));
        shadowProgram = new CoreProgram(Shader.load("shadow", "shadow.vsh", null, "shadow.fsh"));
        terrainProgram = new CoreProgram(Shader.load("terrain", "core.vsh", null, "core.fsh", "TERRAIN"));
        terrainShadowProgram = new CoreProgram(Shader.load("shadow_terrain", "shadow.vsh", null, "shadow.fsh", "TERRAIN"));
        frame = new FrameUniforms();
        fullEmission = GL46C.glCreateTextures(GL46C.GL_TEXTURE_2D);
        GL46C.glTextureStorage2D(fullEmission, 1, GL46C.GL_R8, 1, 1);
        try (MemoryStack stack = MemoryStack.stackPush()) {
            GL46C.glTextureSubImage2D(fullEmission, 0, 0, 0, 1, 1, GL46C.GL_RED, GL46C.GL_UNSIGNED_BYTE, stack.bytes((byte)-1));
        }

        GL46C.glTextureParameteri(fullEmission, GL46C.GL_TEXTURE_MIN_FILTER, GL46C.GL_NEAREST);
        GL46C.glTextureParameteri(fullEmission, GL46C.GL_TEXTURE_MAG_FILTER, GL46C.GL_NEAREST);
        streamBuffer = GL46C.glCreateBuffers();
        GL46C.glNamedBufferData(streamBuffer, streamCapacity, GL46C.GL_STREAM_DRAW);
        java.util.Arrays.fill(streamArrays, 0);
        // Match OpenGL's own defaults, which the remembered state starts from.
        GL46C.glDisable(GL46C.GL_BLEND);
        GL46C.glDisable(GL46C.GL_DEPTH_TEST);
        GL46C.glDisable(GL46C.GL_CULL_FACE);
        GL46C.glDisable(GL46C.GL_POLYGON_OFFSET_FILL);
        GL46C.glDepthMask(true);
        GL46C.glDepthFunc(GL46C.GL_LESS);
        GL46C.glBlendFunc(GL46C.GL_ONE, GL46C.GL_ZERO);
        GL46C.glColorMask(true, true, true, true);
        GL46C.glEnable(GL46C.GL_PROGRAM_POINT_SIZE);
    }

    /** The frame's uniforms, filled in by the game renderer before it draws the world. */
    public static FrameUniforms frame() {
        return frame;
    }

    // ---------------------------------------------------------------- matrices

    public static void matrixMode(int mode) {
        current = mode == PROJECTION ? projection : (mode == TEXTURE ? textureMatrix : modelView);
    }

    public static void pushMatrix() {
        current.push();
    }

    public static void popMatrix() {
        current.pop();
    }

    public static void loadIdentity() {
        current.current().identity();
        current.changed();
    }

    public static void translate(float x, float y, float z) {
        current.current().translate(x, y, z);
        current.changed();
    }

    public static void translate(double x, double y, double z) {
        translate((float)x, (float)y, (float)z);
    }

    /** Rotates by an angle in degrees about an axis, as glRotatef did. */
    public static void rotate(float degrees, float x, float y, float z) {
        current.current().rotate(degrees, x, y, z);
        current.changed();
    }

    public static void scale(float x, float y, float z) {
        current.current().scale(x, y, z);
        current.changed();
    }

    public static void scale(double x, double y, double z) {
        scale((float)x, (float)y, (float)z);
    }

    public static void ortho(double left, double right, double bottom, double top, double near, double far) {
        current.current().ortho(left, right, bottom, top, near, far);
        current.changed();
    }

    public static void perspective(float fovY, float aspect, float near, float far) {
        current.current().perspective(fovY, aspect, near, far);
        current.changed();
    }

    public static void multMatrix(Matrix4f matrix) {
        current.current().multiply(matrix);
        current.changed();
    }

    /** Whether faces turned away are dropped (GL_CULL_FACE, the back ones, counter-clockwise in front, as always here). */
    public static boolean isCullEnabled() {
        return cull;
    }

    /** The current model-view matrix; read it, don't change it. */
    public static Matrix4f getModelView() {
        return modelView.current();
    }

    /** The current projection matrix; read it, don't change it. */
    public static Matrix4f getProjection() {
        return projection.current();
    }

    // ---------------------------------------------------------------- shader switches

    private static void setFlag(int flag, boolean on) {
        int f = on ? flags | flag : flags & ~flag;
        if (f != flags) {
            flags = f;
            stateVersion++;
        }
    }

    public static void enableTexture() {
        setFlag(FLAG_TEXTURE, true);
    }

    public static void disableTexture() {
        setFlag(FLAG_TEXTURE, false);
    }

    /** Drops fragments whose alpha is not above the threshold, as the old alpha test did. */
    public static void enableAlphaTest() {
        setFlag(FLAG_ALPHA_TEST, true);
    }

    public static void disableAlphaTest() {
        setFlag(FLAG_ALPHA_TEST, false);
    }

    public static void alphaThreshold(float threshold) {
        if (threshold != alphaThreshold) {
            alphaThreshold = threshold;
            stateVersion++;
        }
    }

    public static void enableFog() {
        setFlag(FLAG_FOG, true);
    }

    public static void disableFog() {
        setFlag(FLAG_FOG, false);
    }

    /** Lights by the two item lights ({@link #setItemLights}) and each vertex's normal, as items in menus are lit. */
    public static void enableLighting() {
        setFlag(FLAG_ITEM_LIGHT, true);
    }

    public static void disableLighting() {
        setFlag(FLAG_ITEM_LIGHT, false);
    }

    /**
     * Lights by the world's light: each vertex's sky and block light (or the current light, {@link #setLight}), the
     * sun's direction against its normal, and the colours of the frame's light. Takes precedence over item lighting.
     */
    public static void setWorldLighting(boolean on) {
        setFlag(FLAG_WORLD_LIGHT, on);
    }

    public static boolean isWorldLighting() {
        return (flags & FLAG_WORLD_LIGHT) != 0;
    }

    /**
     * With world lighting, takes each vertex's sky and block light from the light volume round the camera, read where
     * the vertex is, rather than the one light it was drawn with: for entities, particles and anything else that
     * moves, so that their light changes smoothly as they go. The world's own blocks carry their smooth light already.
     */
    public static void setSmoothLight(boolean on) {
        setFlag(FLAG_SMOOTH_LIGHT, on);
    }

    /** Whether the world's light is read from the light volume for each vertex: see {@link #setSmoothLight}. */
    public static boolean isSmoothLight() {
        return (flags & FLAG_SMOOTH_LIGHT) != 0;
    }

    /**
     * With world lighting, reads the world's light (the light volume, the moving lights, the sun's shadow map) for all
     * that is drawn at one point, x, y, z relative to the camera, rather than at each vertex: for the hand in first
     * person, which reaches into a wall the player stands against, and would else be lit from the wall's other side.
     */
    public static void setLightPoint(float x, float y, float z) {
        lightPoint[0] = x;
        lightPoint[1] = y;
        lightPoint[2] = z;
        lightPoint[3] = 1.0F;
        stateVersion++;
    }

    /** Reads the world's light at each vertex again; see {@link #setLightPoint}. */
    public static void clearLightPoint() {
        if (lightPoint[3] != 0.0F) {
            lightPoint[3] = 0.0F;
            stateVersion++;
        }
    }

    /**
     * Whether what is drawn is the world's own blocks, the meshes of its chunks. Their corners are shaded by the falling
     * blocks round them too (core.vsh), as by the blocks those were and will be. In the shadow pass what of them is lit
     * from all round (plants, torches, fire) casts no shadow: a field of grass, each block the same, would else go over
     * the shadow map's texels all at once as the sun goes over and stir the light on itself.
     */
    public static void setTerrain(boolean on) {
        setFlag(FLAG_TERRAIN, on);
    }

    /**
     * Draws only depth from now until {@link #endShadowPass()}, into the framebuffer bound, a square of size texels:
     * everything drawn casts its shadow into the sun's shadow map, both its sides, and none where its texture is cut
     * out (the holes in leaves); the world's plants, torches and fire cast none (see {@link #setTerrain}). Lines are
     * not drawn. The state the pass changes is put back as it was when it ends.
     */
    public static void beginShadowPass(int size) {
        savedFlags = flags;
        savedAlphaThreshold = alphaThreshold;
        savedBlend = blend;
        savedCull = cull;
        savedDepthTest = depthTest;
        savedDepthMask = depthMask;
        savedDepthFunc = depthFunc;
        savedViewportWidth = viewportWidth;
        savedViewportHeight = viewportHeight;
        shadowPass = true;
        viewport(0, 0, size, size);
        enableDepthTest();
        depthMask(true);
        depthFunc(GL46C.GL_LEQUAL);
        disableCull();
        disableBlend();
        enableTexture();
        enableAlphaTest();
        alphaThreshold(0.1F);
    }

    public static void endShadowPass() {
        shadowPass = false;
        if (flags != savedFlags) {
            flags = savedFlags;
            stateVersion++;
        }

        alphaThreshold(savedAlphaThreshold);
        if (savedBlend) {
            enableBlend();
        } else {
            disableBlend();
        }

        if (savedCull) {
            enableCull();
        } else {
            disableCull();
        }

        if (savedDepthTest) {
            enableDepthTest();
        } else {
            disableDepthTest();
        }

        depthMask(savedDepthMask);
        depthFunc(savedDepthFunc);
        viewport(0, 0, savedViewportWidth, savedViewportHeight);
    }

    public static boolean isShadowPass() {
        return shadowPass;
    }

    /**
     * The directions the two item lights shine from, turned by the current model-view matrix the way glLight placed
     * its lights; so the lights stay where the code that set them up put them.
     */
    public static void setItemLights(float x0, float y0, float z0, float x1, float y1, float z1) {
        eyeDirection(x0, y0, z0, itemLight0);
        eyeDirection(x1, y1, z1, itemLight1);
        stateVersion++;
    }

    private static void eyeDirection(float x, float y, float z, float[] out) {
        float[] m = modelView.current().m;
        float ex = m[0] * x + m[4] * y + m[8] * z;
        float ey = m[1] * x + m[5] * y + m[9] * z;
        float ez = m[2] * x + m[6] * y + m[10] * z;
        float len = (float)Math.sqrt(ex * ex + ey * ey + ez * ez);
        if (len > 0.0F) {
            ex /= len;
            ey /= len;
            ez /= len;
        }

        out[0] = ex;
        out[1] = ey;
        out[2] = ez;
    }

    /** Fog that rises linearly from start to end (blocks from the camera) toward the colour of the sky behind it. */
    public static void setFogLinear(float start, float end) {
        fogMode = 0;
        fogStart = start;
        fogEnd = Math.max(end, start + 0.01F);
        stateVersion++;
    }

    /** Fog that thickens exponentially with distance toward a flat colour, as inside water and lava. */
    public static void setFogExp(float density, float r, float g, float b) {
        fogMode = 1;
        fogDensity = density;
        fogColor[0] = r;
        fogColor[1] = g;
        fogColor[2] = b;
        stateVersion++;
    }

    /** Fog that rises linearly from start to end toward a flat colour, ignoring the sky (for the clouds and the Nether). */
    public static void setFogFlat(float start, float end, float r, float g, float b) {
        fogMode = 2;
        fogStart = start;
        fogEnd = Math.max(end, start + 0.01F);
        fogColor[0] = r;
        fogColor[1] = g;
        fogColor[2] = b;
        stateVersion++;
    }

    /**
     * The fog as it is set now, into out, for a program of its own to fog what it draws as core.fsh does: its start, end,
     * density and mode (core.fsh's uFog), then the flat colour (uFogColor).
     */
    public static void getFog(float[] out) {
        out[0] = fogStart;
        out[1] = fogEnd;
        out[2] = fogDensity;
        out[3] = fogMode;
        out[4] = fogColor[0];
        out[5] = fogColor[1];
        out[6] = fogColor[2];
    }

    public static void lineWidth(float width) {
        if (width != lineWidth) {
            lineWidth = width;
            stateVersion++;
        }
    }

    // ---------------------------------------------------------------- current colour, normal and light

    public static void color(float r, float g, float b, float a) {
        red = r;
        green = g;
        blue = b;
        alpha = a;
    }

    public static void color(float r, float g, float b) {
        color(r, g, b, 1.0F);
    }

    /** The normal of vertices that carry none, as glNormal3f set it. */
    public static void normal(float x, float y, float z) {
        normalX = x;
        normalY = y;
        normalZ = z;
    }

    /**
     * The light of vertices that carry none (an entity, the held item): a {@link net.minecraft.world.level.LightColor},
     * plus 256 times a glow level of 0 to 15 for things that shine. Only world lighting uses it.
     */
    public static void setLight(int packed) {
        light = packed;
    }

    public static int getLight() {
        return light;
    }

    // ---------------------------------------------------------------- OpenGL state

    public static boolean isBlend() {
        return blend;
    }

    public static void enableBlend() {
        if (!blend) {
            blend = true;
            GL46C.glEnable(GL46C.GL_BLEND);
        }
    }

    public static void disableBlend() {
        if (blend) {
            blend = false;
            GL46C.glDisable(GL46C.GL_BLEND);
        }
    }

    public static void blendFunc(int src, int dst) {
        if (src != blendSrc || dst != blendDst) {
            blendSrc = src;
            blendDst = dst;
            GL46C.glBlendFunc(src, dst);
        }
    }

    public static void enableDepthTest() {
        if (!depthTest) {
            depthTest = true;
            GL46C.glEnable(GL46C.GL_DEPTH_TEST);
        }
    }

    public static void disableDepthTest() {
        if (depthTest) {
            depthTest = false;
            GL46C.glDisable(GL46C.GL_DEPTH_TEST);
        }
    }

    public static void depthFunc(int func) {
        if (func != depthFunc) {
            depthFunc = func;
            GL46C.glDepthFunc(func);
        }
    }

    public static void depthMask(boolean mask) {
        if (mask != depthMask) {
            depthMask = mask;
            GL46C.glDepthMask(mask);
        }
    }

    public static void enableCull() {
        if (!cull) {
            cull = true;
            GL46C.glEnable(GL46C.GL_CULL_FACE);
        }
    }

    public static void disableCull() {
        if (cull) {
            cull = false;
            GL46C.glDisable(GL46C.GL_CULL_FACE);
        }
    }

    public static void enablePolygonOffset() {
        if (!polygonOffset) {
            polygonOffset = true;
            GL46C.glEnable(GL46C.GL_POLYGON_OFFSET_FILL);
        }
    }

    public static void disablePolygonOffset() {
        if (polygonOffset) {
            polygonOffset = false;
            GL46C.glDisable(GL46C.GL_POLYGON_OFFSET_FILL);
        }
    }

    public static void polygonOffset(float factor, float units) {
        GL46C.glPolygonOffset(factor, units);
    }

    public static void colorMask(boolean r, boolean g, boolean b, boolean a) {
        if (r != maskRed || g != maskGreen || b != maskBlue || a != maskAlpha) {
            maskRed = r;
            maskGreen = g;
            maskBlue = b;
            maskAlpha = a;
            GL46C.glColorMask(r, g, b, a);
            if (!glowMask) {
                GL46C.glColorMaski(1, false, false, false, false);
            }
        }
    }

    /**
     * Whether what is drawn next leaves its glow in the glow buffer of the scene (see {@link SceneTarget}). Turn it off
     * for what is laid over the world without being part of it, such as the cracks of a block being broken, whose
     * blending would wipe out the glow underneath.
     */
    public static void glowMask(boolean write) {
        if (write != glowMask) {
            glowMask = write;
            if (write) {
                GL46C.glColorMaski(1, maskRed, maskGreen, maskBlue, maskAlpha);
            } else {
                GL46C.glColorMaski(1, false, false, false, false);
            }
        }
    }

    /**
     * Binds a framebuffer to draw into and read from, 0 being the window's. All code binds framebuffers through here,
     * so that {@link #getFramebuffer()} knows which is bound without asking OpenGL, which waits for the driver.
     */
    public static void bindFramebuffer(int target) {
        framebuffer = target;
        GL46C.glBindFramebuffer(GL46C.GL_FRAMEBUFFER, target);
    }

    public static int getFramebuffer() {
        return framebuffer;
    }

    public static void viewport(int x, int y, int width, int height) {
        GL46C.glViewport(x, y, width, height);
        if (width != viewportWidth || height != viewportHeight) {
            viewportWidth = width;
            viewportHeight = height;
            stateVersion++;
        }
    }

    public static int getViewportWidth() {
        return viewportWidth;
    }

    public static int getViewportHeight() {
        return viewportHeight;
    }

    public static void clearColor(float r, float g, float b, float a) {
        GL46C.glClearColor(r, g, b, a);
    }

    /** Clears the buffers in the mask, as far as the colour and depth masks let it. */
    public static void clear(int mask) {
        GL46C.glClear(mask);
    }

    /**
     * Binds a texture for drawing (and for changing it) on texture unit 0, and its emission map, or full emission if it
     * has none, on {@link #EMISSION_UNIT}.
     */
    public static void bindTexture(int texture) {
        if (texture != boundTexture) {
            boundTexture = texture;
            GL46C.glBindTextureUnit(0, texture);
            int emission = texture > 0 && texture < emissionMaps.length ? emissionMaps[texture] : 0;
            bindEmission(emission != 0 ? emission : fullEmission);
        }
    }

    private static void bindEmission(int emission) {
        if (emission != boundEmission) {
            boundEmission = emission;
            GL46C.glBindTextureUnit(EMISSION_UNIT, emission);
        }
    }

    /**
     * Pairs a texture with its emission map, a texture of one channel and the same layout saying how strongly each of
     * its pixels shines by itself (see {@link net.minecraft.client.renderer.texture.TextureAtlas}): from now on binding
     * the texture binds the map with it. 0 takes the pairing away.
     */
    public static void setEmissionMap(int texture, int emission) {
        if (texture <= 0) {
            return;
        }

        if (texture >= emissionMaps.length) {
            emissionMaps = Arrays.copyOf(emissionMaps, Math.max(texture + 1, emissionMaps.length * 2));
        }

        emissionMaps[texture] = emission;
        if (texture == boundTexture) {
            bindEmission(emission != 0 ? emission : fullEmission);
        }
    }

    public static void deleteTexture(int texture) {
        if (texture == boundTexture) {
            boundTexture = -1;
        }

        if (texture == boundEmission) {
            boundEmission = -1;
        }

        if (texture > 0 && texture < emissionMaps.length) {
            emissionMaps[texture] = 0;
        }

        GL46C.glDeleteTextures(texture);
    }

    /** Binds a texture to another texture unit than 0, for programs that read more than one (not remembered). */
    public static void bindTexture(int unit, int texture) {
        if (unit == 0) {
            bindTexture(texture);
        } else {
            GL46C.glBindTextureUnit(unit, texture);
        }
    }

    /** Binds a vertex array to draw with; code outside this class binds through here, so the remembered one stays true. */
    public static void bindVertexArray(int vertexArray) {
        if (vertexArray != boundVertexArray) {
            boundVertexArray = vertexArray;
            GL46C.glBindVertexArray(vertexArray);
        }
    }

    /** Forgets the remembered texture and vertex array bindings, after code that bound others directly. */
    public static void forgetBindings() {
        boundTexture = -1;
        boundEmission = -1;
        boundVertexArray = -1;
        Shader.forgetCurrent();
    }

    // ---------------------------------------------------------------- drawing

    /**
     * Draws vertices in {@link VertexLayout} with the current state, streaming them to the graphics card: the
     * {@link net.minecraft.client.renderer.Tesselator}'s way of drawing. The buffer is read from its start to its limit.
     */
    public static void draw(int mode, ByteBuffer vertices, int vertexCount, int attributes) {
        if (vertexCount <= 0) {
            return;
        }

        long bytes = (long)vertexCount * VertexLayout.STRIDE;
        if (streamOffset + bytes > streamCapacity) {
            // Give the buffer's old storage back to the driver, which keeps it while earlier draws still read it.
            while (bytes > streamCapacity) {
                streamCapacity *= 2L;
            }

            GL46C.glNamedBufferData(streamBuffer, streamCapacity, GL46C.GL_STREAM_DRAW);
            streamOffset = 0L;
        }

        GL46C.glNamedBufferSubData(streamBuffer, streamOffset, vertices);
        FrameProfiler.upload(bytes);
        int first = (int)(streamOffset / VertexLayout.STRIDE);
        streamOffset += bytes;
        int set = attributes & VertexLayout.OPTIONAL;
        int vertexArray = streamArrays[set];
        if (vertexArray == 0) {
            vertexArray = VertexLayout.createVertexArray(streamBuffer);
            VertexLayout.setAttributes(vertexArray, 0, set);
            streamArrays[set] = vertexArray;
        }

        if (mode == QUADS) {
            QuadIndexBuffer.ensure(vertexCount / 4);
        }

        drawVertexArray(vertexArray, set, mode, first, vertexCount);
    }

    /**
     * Draws sections of the world's terrain at once, with the current state, as any draw is (in the shadow pass, into
     * the shadow map). The draws are in a buffer of indirect commands, five ints each (index count, 1, 0, base vertex,
     * base instance), drawCount of them from the byte offset given, the base instance picking each draw's section
     * offset; the vertex array is the terrain's (see {@link VertexLayout#createTerrainVertexArray}). Vertices is how many
     * the commands draw, for the profiler.
     */
    public static void drawTerrain(int vertexArray, int commandBuffer, long offset, int drawCount, long vertices) {
        if (drawCount <= 0) {
            return;
        }

        CoreProgram program = shadowPass ? terrainShadowProgram : terrainProgram;
        program.prepare();
        bindVertexArray(vertexArray);
        GL46C.glBindBuffer(GL46C.GL_DRAW_INDIRECT_BUFFER, commandBuffer);
        GL46C.glMultiDrawElementsIndirect(GL46C.GL_TRIANGLES, GL46C.GL_UNSIGNED_INT, offset, drawCount, 0);
        FrameProfiler.draws(1, vertices);
    }

    static void drawVertexArray(int vertexArray, int attributes, int mode, int first, int count) {
        boolean lines = mode == LINES || mode == LINE_STRIP || mode == LINE_LOOP;
        if (shadowPass && lines) {
            return;
        }

        CoreProgram program = shadowPass ? shadowProgram : (lines ? lineProgram : worldProgram);
        program.prepare();
        bindVertexArray(vertexArray);

        // Attributes a draw does not carry take one value for all its vertices: the current one.
        if ((attributes & VertexLayout.HAS_UV) == 0) {
            GL46C.glVertexAttrib2f(VertexLayout.UV, 0.0F, 0.0F);
        }

        if ((attributes & VertexLayout.HAS_COLOR) == 0) {
            GL46C.glVertexAttrib4f(VertexLayout.COLOR, red, green, blue, alpha);
        }

        if ((attributes & VertexLayout.HAS_NORMAL) == 0) {
            GL46C.glVertexAttrib3f(VertexLayout.NORMAL, normalX, normalY, normalZ);
        }

        if ((attributes & VertexLayout.HAS_LIGHT) == 0) {
            GL46C.glVertexAttrib2f(VertexLayout.LIGHT, light & 0xFFFF, light >>> 16);
        }

        FrameProfiler.draw(count);
        if (mode == QUADS) {
            GL46C.glDrawElementsBaseVertex(GL46C.GL_TRIANGLES, count / 4 * 6, GL46C.GL_UNSIGNED_INT, 0L, first);
        } else {
            GL46C.glDrawArrays(mode, first, count);
        }
    }

    /** A core program and where its uniforms are, uploaded only when their state has changed since its last draw. */
    private static final class CoreProgram {
        final Shader shader;
        final int modelViewAt;
        final int projectionAt;
        final int normalAt;
        final int textureAt;
        final int flagsAt;
        final int alphaAt;
        final int fogAt;
        final int fogColorAt;
        final int light0At;
        final int light1At;
        final int lineAt;
        final int lightPointAt;

        CoreProgram(Shader shader) {
            this.shader = shader;
            this.modelViewAt = shader.location("uModelView");
            this.projectionAt = shader.location("uProjection");
            this.normalAt = shader.location("uNormalMatrix");
            this.textureAt = shader.location("uTextureMatrix");
            this.flagsAt = shader.location("uFlags");
            this.alphaAt = shader.location("uAlphaThreshold");
            this.fogAt = shader.location("uFog");
            this.fogColorAt = shader.location("uFogColor");
            this.light0At = shader.location("uItemLight0");
            this.light1At = shader.location("uItemLight1");
            this.lineAt = shader.location("uLine");
            this.lightPointAt = shader.location("uLightPoint");
        }

        void prepare() {
            Shader s = this.shader;
            s.use();
            if (s.modelViewVersion != modelView.version) {
                s.modelViewVersion = modelView.version;
                Matrix4f mv = modelView.current();
                GL46C.glUniformMatrix4fv(this.modelViewAt, false, mv.m);
                if (this.normalAt >= 0) {
                    mv.normalMatrix(normalMatrix);
                    GL46C.glUniformMatrix3fv(this.normalAt, false, normalMatrix);
                }
            }

            if (s.projectionVersion != projection.version) {
                s.projectionVersion = projection.version;
                GL46C.glUniformMatrix4fv(this.projectionAt, false, projection.current().m);
            }

            if (s.textureVersion != textureMatrix.version) {
                s.textureVersion = textureMatrix.version;
                GL46C.glUniformMatrix4fv(this.textureAt, false, textureMatrix.current().m);
            }

            if (s.stateVersion != stateVersion) {
                s.stateVersion = stateVersion;
                GL46C.glUniform1i(this.flagsAt, flags);
                GL46C.glUniform1f(this.alphaAt, alphaThreshold);
                GL46C.glUniform4f(this.fogAt, fogStart, fogEnd, fogDensity, fogMode);
                GL46C.glUniform3f(this.fogColorAt, fogColor[0], fogColor[1], fogColor[2]);
                GL46C.glUniform3f(this.light0At, itemLight0[0], itemLight0[1], itemLight0[2]);
                GL46C.glUniform3f(this.light1At, itemLight1[0], itemLight1[1], itemLight1[2]);
                GL46C.glUniform3f(this.lineAt, lineWidth, viewportWidth, viewportHeight);
                if (this.lightPointAt >= 0) {
                    GL46C.glUniform4f(this.lightPointAt, lightPoint[0], lightPoint[1], lightPoint[2], lightPoint[3]);
                }
            }
        }
    }
}
