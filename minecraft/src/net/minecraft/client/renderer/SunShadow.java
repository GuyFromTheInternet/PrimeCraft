package net.minecraft.client.renderer;

import net.minecraft.client.renderer.culling.Culler;
import net.minecraft.client.renderer.gpu.FrameUniforms;
import net.minecraft.client.renderer.gpu.Matrix4f;
import net.minecraft.client.renderer.gpu.RenderSystem;
import net.minecraft.client.renderer.gpu.Shader;
import net.minecraft.world.phys.AABB;
import java.util.Locale;
import org.lwjgl.opengl.GL46C;

/**
 * The shadows of the sun, and of the moon by night. Each frame the world round the camera and everything in it is
 * drawn from the light's side into a map of how far the light gets ({@code shadow.vsh}); that is blurred over a block
 * ({@code shadow/moments.csh}, {@code shadow/blur.csh}) into a map of the mean of how far it gets and of its square,
 * from which {@code core.fsh} works out for each pixel how much of the light reaches the point it shows, at any depth
 * (a variance shadow map). It reads the map once, a little out from the surface, and gets the share of the light over
 * the block round the point: the shadows are soft, as b1.7.3's smooth light is, and they glide over the faces they fall
 * on as the sun goes over and as anything that casts one moves. A tree's lies long across the grass at sunrise and
 * draws in through the morning, lighter where the light comes through the leaves; a zombie's follows it about. Plants,
 * torches and fire cast none (see {@link RenderSystem#setTerrain}): they are small, and a field of grass shading
 * itself would stir as the sun goes over.
 *
 * <p>The map looks straight down the light's way, and holds still as the sun goes over but for what the sun's going
 * over moves. Each texel of it is a point of the world, in or out of shadow, and as the sun goes over the edges of
 * blocks cross texels, each of which then goes over from one to the other at once; the blur shares that out over a
 * block, so that the light round there changes by a sliver of what it changes by in all. Two things keep the slivers
 * thin and apart, so that the shadows do not flicker as the sun goes over:
 * <ul>
 * <li>The map is turned about the light's way by {@link #TURN}, so that no edge of a block lies along its rows or its
 * columns: the edges running east and west, which are those the sun's going over moves across the map, would else
 * cross a whole row of texels at once. Turned so, they cross them one at a time.
 * <li>It is drawn four times as fine as it is read, and each texel read is the mean of sixteen, so that each of those
 * is a sliver of the light.
 * </ul>
 * Its texels stay put in the world as the camera moves, and are the same size all day. As the sun goes over, the map
 * turns about a point that keeps up with the camera ({@link #anchorX}), so that what is near slides across its texels
 * slowly wherever in the world the camera is: turned about the world's middle, it would slide by as many times as
 * fast as the camera is far from there. It reaches as far as the
 * terrain is drawn, up to {@link #MAX_REACH} blocks either way, and everything up to 128 high in that, and takes in
 * more toward the light, where a mountain may stand that shades what is near.
 */
public final class SunShadow implements Culler {
    /** The map's size in texels, each way, and the blurred map's: each texel of that is the mean of a square of these. */
    private static final int SIZE = 4096;
    private static final int BLURRED = 1024;
    /**
     * How far the map is turned about the light's way, in degrees: the angle whose tangent is the square of the golden
     * ratio's inverse, so that along an edge of a block the texels it crosses lie as evenly apart from it as can be,
     * and go over one by one as it moves.
     */
    private static final float TURN = (float)Math.toDegrees(Math.atan((3.0 - Math.sqrt(5.0)) / 2.0));
    private static final float COS_TURN = (float)Math.cos(Math.toRadians(TURN));
    private static final float SIN_TURN = (float)Math.sin(Math.toRadians(TURN));
    private static final float MAX_REACH = 128.0F;
    private static final float MIN_REACH = 48.0F;
    /** How much further toward the light than the reach what casts shadows is drawn, in blocks. */
    private static final float BEYOND = 96.0F;
    /**
     * The lowest the light is taken to stand, as the sine of its height: from lower down the shadows would stretch
     * further than the map reaches, and they hardly show by then.
     */
    private static final float LOWEST = 0.06F;
    /** The texture unit core.vsh reads the blurred map from, and the one the blur reads from. */
    private static final int UNIT = 5;
    private static final int BLUR_UNIT = 6;

    private final int depthTexture;
    private final int framebuffer;
    /**
     * What the shadows are read from: the mean of how far the light gets and of its square, blurred; and the same
     * blurred only along the map's rows, on the way.
     */
    private final int blurred;
    private final int halfBlurred;
    private final Shader momentsShader;
    private final Shader blurShader;
    /** How textures are read while the map is drawn: smoothly, so that what is cut out of them has smooth edges. */
    private final int sampler;
    private final Matrix4f toMap = new Matrix4f();
    // The light's box relative to the camera, in the map's axes: u and v across the light's way (the world's x, and
    // across that and the light's way, turned by TURN), z toward the light. Everything in it is drawn into the map.
    private float u0;
    private float u1;
    private float v0;
    private float v1;
    private float z0;
    private float z1;
    // Toward the light, in the world's y and z (the sun goes over in the y-z plane).
    private float ly;
    private float lz;
    private double camX;
    private double camY;
    private double camZ;
    /**
     * The point the map's texels are reckoned from, and so the point it turns about as the sun goes over: it keeps up
     * with the camera, but only by whole texels across the light's way, so that the texels stay where they are as it
     * moves, and by any length along it, which they lie along. The half size of the map's box it was set for, and
     * whether it was set at all, with the light the way it now is (sun or moon).
     */
    private double anchorX;
    private double anchorY;
    private double anchorZ;
    private float anchorSize;
    private float anchorSign;
    // What the shadows cost, for the debug screen: the chunks drawn into the map last frame, and the time the graphics
    // card and this thread took over the map a frame, in milliseconds, smoothed over frames; the graphics card's by two
    // timer queries used in turn, each read when its answer is in.
    private final int[] timers = new int[2];
    private final boolean[] timing = new boolean[2];
    private int frame;
    private int chunksDrawn;
    private float gpuTime;
    private float cpuTime;

    public SunShadow() {
        // Sixteen bits are enough: the box is at most some 400 blocks deep, so a step is less than a hundredth of one.
        this.depthTexture = GL46C.glCreateTextures(GL46C.GL_TEXTURE_2D);
        GL46C.glTextureStorage2D(this.depthTexture, 1, GL46C.GL_DEPTH_COMPONENT16, SIZE, SIZE);
        GL46C.glTextureParameteri(this.depthTexture, GL46C.GL_TEXTURE_MIN_FILTER, GL46C.GL_NEAREST);
        GL46C.glTextureParameteri(this.depthTexture, GL46C.GL_TEXTURE_MAG_FILTER, GL46C.GL_NEAREST);
        this.framebuffer = GL46C.glCreateFramebuffers();
        GL46C.glNamedFramebufferTexture(this.framebuffer, GL46C.GL_DEPTH_ATTACHMENT, this.depthTexture, 0);
        GL46C.glNamedFramebufferDrawBuffer(this.framebuffer, GL46C.GL_NONE);
        GL46C.glNamedFramebufferReadBuffer(this.framebuffer, GL46C.GL_NONE);
        int status = GL46C.glCheckNamedFramebufferStatus(this.framebuffer, GL46C.GL_FRAMEBUFFER);
        if (status != GL46C.GL_FRAMEBUFFER_COMPLETE) {
            throw new IllegalStateException("The sun's shadow map cannot be drawn into: framebuffer status " + status);
        }

        this.blurred = createMoments(GL46C.GL_LINEAR);
        this.halfBlurred = createMoments(GL46C.GL_NEAREST);
        this.momentsShader = Shader.loadCompute("shadow_moments", "shadow/moments.csh");
        this.blurShader = Shader.loadCompute("shadow_blur", "shadow/blur.csh");
        this.sampler = GL46C.glCreateSamplers();
        GL46C.glSamplerParameteri(this.sampler, GL46C.GL_TEXTURE_MIN_FILTER, GL46C.GL_LINEAR);
        GL46C.glSamplerParameteri(this.sampler, GL46C.GL_TEXTURE_MAG_FILTER, GL46C.GL_LINEAR);
        GL46C.glGenQueries(this.timers);
    }

    /** A line for the debug screen: what the sun's shadows cost. */
    public String gatherStats() {
        return String.format(Locale.ROOT, "S: %d chunks, %.2f ms gpu, %.2f ms cpu", this.chunksDrawn, this.gpuTime, this.cpuTime);
    }

    /**
     * The way toward the light the map was last drawn from, in the world's y: from the sun by day and the moon by night,
     * never lower than {@link #LOWEST}. The sun goes over in the y-z plane, so the way has no x.
     */
    public float lightY() {
        return this.ly;
    }

    /** The way toward the light the map was last drawn from, in the world's z (see {@link #lightY}). */
    public float lightZ() {
        return this.lz;
    }

    private static int createMoments(int filter) {
        int texture = GL46C.glCreateTextures(GL46C.GL_TEXTURE_2D);
        GL46C.glTextureStorage2D(texture, 1, GL46C.GL_RG32F, BLURRED, BLURRED);
        GL46C.glTextureParameteri(texture, GL46C.GL_TEXTURE_MIN_FILTER, filter);
        GL46C.glTextureParameteri(texture, GL46C.GL_TEXTURE_MAG_FILTER, filter);
        GL46C.glTextureParameteri(texture, GL46C.GL_TEXTURE_WRAP_S, GL46C.GL_CLAMP_TO_EDGE);
        GL46C.glTextureParameteri(texture, GL46C.GL_TEXTURE_WRAP_T, GL46C.GL_CLAMP_TO_EDGE);
        return texture;
    }

    /**
     * Draws the shadow map for the frame about to be drawn, with the camera at x, y, z and the atmosphere prepared,
     * blurs it, and tells the shaders how to read it; with no sky over the world (the Nether), tells them there are no
     * shadows. Leaves the framebuffer that was bound bound again, and the matrices and the state as they were.
     */
    public void render(LevelRenderer renderer, Atmosphere atmosphere, boolean sky, double x, double y, double z, float a) {
        FrameUniforms frame = RenderSystem.frame();
        RenderSystem.bindTexture(UNIT, this.blurred);
        if (!sky) {
            frame.set(FrameUniforms.SHADOW_INFO, 1.0F, 0.0F, 0.0F, 1.0F);
            this.chunksDrawn = 0;
            return;
        }

        long start = System.nanoTime();
        int slot = this.frame++ & 1;
        if (this.timing[slot] && GL46C.glGetQueryObjecti(this.timers[slot], GL46C.GL_QUERY_RESULT_AVAILABLE) != 0) {
            float ms = GL46C.glGetQueryObjecti64(this.timers[slot], GL46C.GL_QUERY_RESULT) / 1.0E6F;
            this.gpuTime += (ms - this.gpuTime) * 0.05F;
            this.timing[slot] = false;
        }

        boolean time = !this.timing[slot];
        if (time) {
            GL46C.glBeginQuery(GL46C.GL_TIME_ELAPSED, this.timers[slot]);
        }

        // The light that lights the world casts the shadows: the sun by day, the moon by night, as WorldLight has it.
        float sign = atmosphere.sunHeight >= 0.0F ? 1.0F : -1.0F;
        float ly = atmosphere.sunY * sign;
        float lz = atmosphere.sunZ * sign;
        float length = (float)Math.sqrt(ly * ly + lz * lz);
        ly /= length;
        lz /= length;
        if (ly < LOWEST) {
            lz = Math.copySign((float)Math.sqrt(1.0F - LOWEST * LOWEST), lz);
            ly = LOWEST;
        }

        this.ly = ly;
        this.lz = lz;
        this.camX = x;
        this.camY = y;
        this.camZ = z;
        float d = Math.max(MIN_REACH, Math.min(MAX_REACH, renderer.getTerrainReach()));
        float az = Math.abs(lz);
        // Before the map is turned: across, the world's x as far as the reach; along the light's way across (lz y -
        // ly z), whatever of the world up to 128 high within the reach, about the point under the camera 64 high, for
        // the sun anywhere over, so that the texels are the same size all day. Turned, the box round that.
        float w = d;
        float h = (float)Math.sqrt(64.0F * 64.0F + d * d) + 2.0F;
        float halfU = w * COS_TURN + h * SIN_TURN;
        float halfV = w * SIN_TURN + h * COS_TURN;
        // Kept to whole texels of the blurred map, so that the same blocks fall into each of them as the camera moves:
        // the corner at whole texels in the turned axes, from the anchor. The map's axes in the world: u = (c, -s lz,
        // s ly), v = (s, c lz, -c ly), toward the light (0, ly, lz).
        double texelU = 2.0 * halfU / BLURRED;
        double texelV = 2.0 * halfV / BLURRED;
        double ux = COS_TURN;
        double uy = -SIN_TURN * lz;
        double uz = SIN_TURN * ly;
        double vx = SIN_TURN;
        double vy = COS_TURN * lz;
        double vz = -COS_TURN * ly;
        double dx = x - this.anchorX;
        double dy = y - this.anchorY;
        double dz = z - this.anchorZ;
        if (this.anchorSize != halfU || this.anchorSign != sign || dx * dx + dy * dy + dz * dz > 32.0 * 32.0) {
            // Set afresh: at first, after a jump, or when the map's size or the light changes.
            this.anchorX = x;
            this.anchorY = y;
            this.anchorZ = z;
            this.anchorSize = halfU;
            this.anchorSign = sign;
        } else {
            // Moved up to the camera by whole texels across the light's way and all the way along it.
            double steps = Math.rint((dx * ux + dy * uy + dz * uz) / texelU) * texelU;
            double stepsV = Math.rint((dx * vx + dy * vy + dz * vz) / texelV) * texelV;
            double along = dy * ly + dz * lz;
            this.anchorX += steps * ux + stepsV * vx;
            this.anchorY += steps * uy + stepsV * vy + along * ly;
            this.anchorZ += steps * uz + stepsV * vz + along * lz;
        }

        dx = x - this.anchorX;
        dy = y - this.anchorY;
        dz = z - this.anchorZ;
        double ownU = dx * ux + dy * uy + dz * uz;
        double ownV = dx * vx + dy * vy + dz * vz;
        // The middle of the box across the light's way: the point under the camera 64 high.
        double middleU = ownU + (64.0 - y) * uy;
        double middleV = ownV + (64.0 - y) * vy;
        this.u0 = (float)(Math.floor((middleU - halfU) / texelU) * texelU - ownU);
        this.u1 = this.u0 + 2.0F * halfU;
        this.v0 = (float)(Math.floor((middleV - halfV) / texelV) * texelV - ownV);
        this.v1 = this.v0 + 2.0F * halfV;
        // Toward the light: from the deepest point reached to past the highest, and on toward the light.
        float zc = (float)(ly * (64.0 - y));
        float hz = ly * 64.0F + az * d;
        this.z0 = zc - hz - 2.0F;
        this.z1 = zc + hz + BEYOND;
        float angle = (float)Math.toDegrees(Math.atan2(ly, lz));

        int outer = RenderSystem.getFramebuffer();
        RenderSystem.bindFramebuffer(this.framebuffer);
        RenderSystem.beginShadowPass(SIZE);
        RenderSystem.clear(GL46C.GL_DEPTH_BUFFER_BIT);
        RenderSystem.matrixMode(RenderSystem.PROJECTION);
        RenderSystem.pushMatrix();
        RenderSystem.loadIdentity();
        RenderSystem.ortho(this.u0, this.u1, this.v0, this.v1, -this.z1, -this.z0);
        RenderSystem.matrixMode(RenderSystem.MODELVIEW);
        RenderSystem.pushMatrix();
        RenderSystem.loadIdentity();
        RenderSystem.rotate(TURN, 0.0F, 0.0F, 1.0F);
        RenderSystem.rotate(angle, 1.0F, 0.0F, 0.0F);
        GL46C.glBindSampler(0, this.sampler);
        this.chunksDrawn = renderer.renderShadowCasters(this, x, y, z, d, a);
        GL46C.glBindSampler(0, 0);
        RenderSystem.matrixMode(RenderSystem.PROJECTION);
        RenderSystem.popMatrix();
        RenderSystem.matrixMode(RenderSystem.MODELVIEW);
        RenderSystem.popMatrix();
        RenderSystem.endShadowPass();
        RenderSystem.bindFramebuffer(outer);
        this.blur(this.z1 - this.z0, BLURRED / (2.0F * halfU), BLURRED / (2.0F * halfV));
        if (time) {
            GL46C.glEndQuery(GL46C.GL_TIME_ELAPSED);
            this.timing[slot] = true;
        }

        this.cpuTime += ((System.nanoTime() - start) / 1.0E6F - this.cpuTime) * 0.05F;

        // From a point relative to the camera to the map: the same view and box, then from -1..1 to 0..1.
        this.toMap.identity().translate(0.5F, 0.5F, 0.5F).scale(0.5F, 0.5F, 0.5F);
        this.toMap.ortho(this.u0, this.u1, this.v0, this.v1, -this.z1, -this.z0);
        this.toMap.rotate(TURN, 0.0F, 0.0F, 1.0F);
        this.toMap.rotate(angle, 1.0F, 0.0F, 0.0F);
        frame.setMatrix(FrameUniforms.SHADOW, this.toMap);
        frame.set(FrameUniforms.SHADOW_INFO, this.z1 - this.z0, 1.0F, ly, lz);
    }

    /**
     * Blurs the map over a block, blockU and blockV texels of the blurred map each way, range being how many blocks its
     * depth spans: the mean of how far the light gets and of its square over each square of texels the blurred map
     * has one for, then blurred along the rows, then along the columns.
     */
    private void blur(float range, float blockU, float blockV) {
        int groups = (BLURRED + 15) / 16;
        this.momentsShader.use();
        this.momentsShader.setFloat("uRange", range);
        RenderSystem.bindTexture(BLUR_UNIT, this.depthTexture);
        GL46C.glBindImageTexture(0, this.blurred, 0, false, 0, GL46C.GL_WRITE_ONLY, GL46C.GL_RG32F);
        GL46C.glDispatchCompute(groups, groups, 1);
        GL46C.glMemoryBarrier(GL46C.GL_TEXTURE_FETCH_BARRIER_BIT);
        this.blurShader.use();
        this.blurShader.setFloat("uBlock", blockU);
        this.blurShader.setInt("uAlongRows", 1);
        RenderSystem.bindTexture(BLUR_UNIT, this.blurred);
        GL46C.glBindImageTexture(0, this.halfBlurred, 0, false, 0, GL46C.GL_WRITE_ONLY, GL46C.GL_RG32F);
        GL46C.glDispatchCompute(groups, groups, 1);
        GL46C.glMemoryBarrier(GL46C.GL_TEXTURE_FETCH_BARRIER_BIT);
        this.blurShader.setFloat("uBlock", blockV);
        this.blurShader.setInt("uAlongRows", 0);
        RenderSystem.bindTexture(BLUR_UNIT, this.halfBlurred);
        GL46C.glBindImageTexture(0, this.blurred, 0, false, 0, GL46C.GL_WRITE_ONLY, GL46C.GL_RG32F);
        GL46C.glDispatchCompute(groups, groups, 1);
        GL46C.glMemoryBarrier(GL46C.GL_TEXTURE_FETCH_BARRIER_BIT);
    }

    public void prepare(double xOff, double yOff, double zOff) {
    }

    /** Whether a box in the world is in the light's box, so that it may cast a shadow on what is drawn. */
    public boolean isVisible(AABB bb) {
        float px0 = (float)(bb.x0 - this.camX);
        float px1 = (float)(bb.x1 - this.camX);
        float py0 = (float)(bb.y0 - this.camY);
        float py1 = (float)(bb.y1 - this.camY);
        float pz0 = (float)(bb.z0 - this.camZ);
        float pz1 = (float)(bb.z1 - this.camZ);
        // Toward the light, ly y + lz z, at the box's corners in y and z.
        float b0 = this.ly * py0 + this.lz * pz0;
        float b1 = this.ly * py0 + this.lz * pz1;
        float b2 = this.ly * py1 + this.lz * pz0;
        float b3 = this.ly * py1 + this.lz * pz1;
        if (Math.max(Math.max(b0, b1), Math.max(b2, b3)) < this.z0 || Math.min(Math.min(b0, b1), Math.min(b2, b3)) > this.z1) {
            return false;
        }

        // Across the light's way, lz y - ly z, at the same corners; then the box round them turned into u and v.
        float a0 = this.lz * py0 - this.ly * pz0;
        float a1 = this.lz * py0 - this.ly * pz1;
        float a2 = this.lz * py1 - this.ly * pz0;
        float a3 = this.lz * py1 - this.ly * pz1;
        float across0 = Math.min(Math.min(a0, a1), Math.min(a2, a3));
        float across1 = Math.max(Math.max(a0, a1), Math.max(a2, a3));
        // u = cos x - sin across, v = sin x + cos across, the turn being between 0 and 90 degrees.
        float lowU = COS_TURN * px0 - SIN_TURN * across1;
        float highU = COS_TURN * px1 - SIN_TURN * across0;
        float lowV = SIN_TURN * px0 + COS_TURN * across0;
        float highV = SIN_TURN * px1 + COS_TURN * across1;
        return highU >= this.u0 && lowU <= this.u1 && highV >= this.v0 && lowV <= this.v1;
    }
}
