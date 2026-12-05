package net.minecraft.client.renderer;

import net.minecraft.client.Lighting;
import net.minecraft.client.Minecraft;
import net.minecraft.client.renderer.gpu.FullscreenPass;
import net.minecraft.client.renderer.gpu.Matrix4f;
import net.minecraft.client.renderer.gpu.RenderSystem;
import net.minecraft.client.renderer.gpu.Shader;
import net.minecraft.world.level.Level;
import org.lwjgl.opengl.GL46C;
import util.Mth;

/**
 * The sky.
 *
 * <ul>
 * <li>A dome worked out for every pixel by the shaders ({@code sky/sky.fsh}, from the colours in
 * {@code atmosphere.glsl}): deep blue overhead and pale at the horizon, golden and pink at sunrise and sunset, violet at
 * dusk, black-blue at night.</li>
 * <li>The sun, made in code rather than from a texture ({@code sky/sun.fsh}): a square glowing with light that spreads
 * smoothly out from it, the same all round, warm as it sinks.</li>
 * <li>The moon going through its eight phases, made by the same shader from its picture, with a faint glow of its
 * own. Both leave their light to the bloom.</li>
 * <li>The stars and the Milky Way where they really are ({@link StarField}).</li>
 * <li>Shooting stars, the aurora over cold lands on clear nights, and a rainbow opposite the sun after rain.</li>
 * </ul>
 *
 * <p>Directions are relative to the camera, with the world's axes. The sun and the moon move round the x axis, rising
 * towards -z and setting towards +z, as in b1.7.3, and the stars turn the same way, slowly in the night (StarField).
 */
public class SkyRenderer {
    /** Half the width of the sun's square at 100 blocks: as big as the white of b1.7.3's sun. */
    private static final float SUN_FACE = 7.5F;
    /** How far the sun's light spreads from its square, with the sun high; further as it sinks. */
    private static final float SUN_REACH = 50.0F;
    /** Half the width of the moon's face, which is 8 of the 32 pixels of b1.7.3's 40-wide moon, at 100 blocks. */
    private static final float MOON_FACE = 5.0F;
    private static final float MOON_REACH = 22.0F;
    /** How much of the sun's light, and of the moon's at night, goes to the bloom. */
    private static final float SUN_BLOOM = 1.5F;
    private static final float MOON_BLOOM = 0.8F;
    // The aurora's curtains: where each is centred (radians round from -x), how far it reaches either way, how high
    // its foot is (radians above the horizon) and how bright it is. Each is drawn in AURORA_STEPS columns.
    private static final float[] AURORA_CENTRES = new float[]{-0.55F, 0.05F, 0.62F};
    private static final float[] AURORA_SPANS = new float[]{0.7F, 0.85F, 0.6F};
    private static final float[] AURORA_FEET = new float[]{0.15F, 0.11F, 0.18F};
    private static final float[] AURORA_STRENGTHS = new float[]{0.75F, 1.0F, 0.55F};
    private static final int AURORA_STEPS = 120;
    /** Up a curtain: where its colours change, as fractions of its height, and the colour there with its brightness. */
    private static final float[] AURORA_HEIGHTS = new float[]{0.0F, 0.15F, 0.5F, 1.0F};
    private static final float[][] AURORA_COLORS = new float[][]{
        {0.1F, 0.55F, 0.3F, 0.0F}, {0.25F, 1.0F, 0.5F, 1.0F}, {0.22F, 0.8F, 0.7F, 0.5F}, {0.55F, 0.2F, 0.85F, 0.0F}
    };
    /** A rainbow's colours from violet to red: violet, blue, green, yellow, orange, red. */
    private static final float[][] RAINBOW = new float[][]{
        {0.45F, 0.25F, 0.8F}, {0.25F, 0.4F, 1.0F}, {0.3F, 0.85F, 0.45F}, {1.0F, 0.9F, 0.35F}, {1.0F, 0.55F, 0.2F}, {1.0F, 0.2F, 0.15F}
    };

    private final Minecraft mc;
    private final Textures textures;
    private final StarField stars = new StarField();
    private final Matrix4f matrix = new Matrix4f();
    private final Matrix4f inverseProjection = new Matrix4f();
    private final float[] auroraFrom = new float[4];
    private final float[] auroraTo = new float[4];
    private final float[] across = new float[3];
    private final float[] color = new float[3];
    private Shader skyShader;
    private Shader sunShader;

    public SkyRenderer(Minecraft mc, Textures textures) {
        this.mc = mc;
        this.textures = textures;
    }

    public void render(float a) {
        Level level = this.mc.level;
        if (level.dimension.foggy) {
            return;
        }

        if (this.skyShader == null) {
            this.skyShader = Shader.load("sky", "post/fullscreen.vsh", null, "sky/sky.fsh");
            this.sunShader = Shader.load("sun", "sky/sun.vsh", null, "sky/sun.fsh");
        }

        Atmosphere atm = this.mc.gameRenderer.atmosphere;
        boolean anaglyph = this.mc.options.anaglyph3d;
        Tesselator t = Tesselator.instance;
        RenderSystem.depthMask(false);
        RenderSystem.disableDepthTest();
        RenderSystem.disableCull();
        RenderSystem.disableFog();
        RenderSystem.disableTexture();
        RenderSystem.disableAlphaTest();
        RenderSystem.disableBlend();
        Lighting.turnOff();
        this.renderDome(false, anaglyph);
        // Everything else here is far away, so only directions matter: shrink it to fit within the far plane, which the
        // two shortest view distances bring closer than the sky's 100 blocks.
        float far = (256 >> this.mc.options.viewDistance) * 2.0F;
        float fit = Math.min(1.0F, far * 0.85F / 110.0F);
        RenderSystem.pushMatrix();
        RenderSystem.scale(fit, fit, fit);
        RenderSystem.enableBlend();
        RenderSystem.blendFunc(770, 1);
        float clear = 1.0F - atm.rain;
        if (atm.rainbow > 0.01F) {
            this.renderRainbow(t, atm, anaglyph);
        }

        if (atm.aurora > 0.01F && clear > 0.0F) {
            this.renderAurora(t, atm, clear, anaglyph);
        }

        if (!atm.getShootingStars().isEmpty()) {
            this.renderShootingStars(t, atm, a, anaglyph);
        }

        float turn = level.getTimeOfDay(a) * 360.0F;
        if (atm.stars > 0.0F) {
            this.matrix.set(RenderSystem.getProjection()).multiply(RenderSystem.getModelView());
            this.stars.render(this.matrix, turn, atm, (MOON_FACE + 0.3F) / 100.0F, anaglyph, this.mc.height);
        }

        RenderSystem.pushMatrix();
        RenderSystem.rotate(turn, 1.0F, 0.0F, 0.0F);
        this.renderMoon(atm, clear, anaglyph);
        this.renderSun(atm, clear, anaglyph);
        RenderSystem.popMatrix();
        RenderSystem.popMatrix();
        RenderSystem.blendFunc(770, 771);
        this.renderDome(true, anaglyph);
        RenderSystem.color(1.0F, 1.0F, 1.0F, 1.0F);
        RenderSystem.disableBlend();
        RenderSystem.enableAlphaTest();
        RenderSystem.enableTexture();
        RenderSystem.enableFog();
        RenderSystem.enableCull();
        RenderSystem.enableDepthTest();
        RenderSystem.depthMask(true);
    }

    /**
     * The sky's dome over the whole screen; or, as the cover, once more over what of the sun, the moon and the stars has
     * gone below the horizon, blended on by its alpha.
     */
    private void renderDome(boolean cover, boolean anaglyph) {
        Shader s = this.skyShader;
        s.use();
        this.inverseProjection.set(RenderSystem.getProjection());
        this.inverseProjection.invert();
        s.setMat4("uInverseProjection", this.inverseProjection);
        s.setInt("uCover", cover ? 1 : 0);
        s.setInt("uAnaglyph", anaglyph ? 1 : 0);
        FullscreenPass.draw();
    }

    /**
     * The sun: a square glowing with its colour (white high up, golden and then orange as it sinks), its light spreading
     * smoothly out from it into the haze round it, further as it sinks, and blooming. Laid on as light falls on things
     * (a screen blend), so the glow brightens the sky without washing the square's edges out. Rain clouds hide it nearly
     * all.
     */
    private void renderSun(Atmosphere atm, float clear, boolean anaglyph) {
        float through = 0.15F + 0.85F * clear;
        float low = 1.0F - Atmosphere.smooth(0.0F, 0.5F, atm.sunHeight);
        float reach = SUN_REACH * (1.0F + low * 0.4F);
        float[] sun = atm.sunColor;
        float[] halo = atm.halo;
        float strength = atm.haloStrength * through * (1.0F + low * 0.3F);
        Shader s = this.useBodyShader(100.0F, SUN_FACE + reach);
        this.uniformColor(s, "uFace", sun[0] * through, sun[1] * through, sun[2] * through, SUN_FACE, anaglyph);
        this.uniformColor(s, "uGlow", halo[0], halo[1], halo[2], reach, anaglyph);
        this.uniformColor(
            s, "uGlowNear", Atmosphere.mix(sun[0], halo[0], 0.4F), Atmosphere.mix(sun[1], halo[1], 0.4F), Atmosphere.mix(sun[2], halo[2], 0.4F), strength, anaglyph
        );
        s.setVec4("uMoon", 0.0F, 0.0F, 0.0F, 0.0F);
        s.setFloat("uBloom", SUN_BLOOM);
        RenderSystem.blendFunc(GL46C.GL_ONE_MINUS_DST_COLOR, GL46C.GL_ONE);
        FullscreenPass.drawGenerated(GL46C.GL_TRIANGLE_STRIP, 4);
        RenderSystem.blendFunc(770, 1);
    }

    /**
     * The moon in its phase: each of the eight by eight pixels of its picture lit or in shadow, as on a ball lit from
     * the side by the turning of the month, with a faint glow round it and, at night, a bloom. Added onto the sky, as
     * b1.7.3 drew it: the glow only shows at night, against a dark sky. The shadowed part still hides the stars behind it
     * (StarField).
     */
    private void renderMoon(Atmosphere atm, float clear, boolean anaglyph) {
        float through = 0.1F + 0.9F * clear;
        float angle = atm.moonPhase * (float)Math.PI / 4.0F;
        Shader s = this.useBodyShader(-100.0F, MOON_FACE + MOON_REACH);
        RenderSystem.bindTexture(this.textures.loadTexture("/terrain/moon.png"));
        this.uniformColor(s, "uFace", through, through, through, MOON_FACE, anaglyph);
        this.uniformColor(s, "uGlow", 0.5F, 0.62F, 1.0F, MOON_REACH, anaglyph);
        this.uniformColor(s, "uGlowNear", 0.75F, 0.82F, 1.0F, 0.35F * atm.moonLight * atm.night * through, anaglyph);
        s.setVec4("uMoon", 1.0F, Mth.sin(angle), Mth.cos(angle), 0.0F);
        s.setFloat("uBloom", MOON_BLOOM * atm.night);
        FullscreenPass.drawGenerated(GL46C.GL_TRIANGLE_STRIP, 4);
    }

    /**
     * The shader the sun and the moon are made by ({@code sky/sun.fsh}), ready to draw a square straight above the middle
     * of the sky (or below it, at a negative height) in the frame that turns with them, as wide as its glow reaches.
     */
    private Shader useBodyShader(float height, float halfWidth) {
        Shader s = this.sunShader;
        s.use();
        this.matrix.set(RenderSystem.getProjection()).multiply(RenderSystem.getModelView());
        s.setMat4("uMatrix", this.matrix);
        s.setVec2("uPlace", height, halfWidth);
        return s;
    }

    private void renderShootingStars(Tesselator t, Atmosphere atm, float a, boolean anaglyph) {
        float clear = (1.0F - atm.rain) * atm.night;
        // About as wide on any screen: two pixels at 480 lines.
        RenderSystem.lineWidth(Math.max(1.5F, this.mc.height / 240.0F));
        t.begin(1);

        for (Atmosphere.ShootingStar star : atm.getShootingStars()) {
            float age = star.age + a;
            float fade = Mth.sin(Math.min(age / star.life, 1.0F) * (float)Math.PI) * star.brightness * clear;
            float hx = star.x + star.dx * age;
            float hy = star.y + star.dy * age;
            float hz = star.z + star.dz * age;
            float tail = Math.min(age, 10.0F);
            color(t, fade, fade, fade * 0.95F, 1.0F, anaglyph);
            t.vertex(hx * 100.0F, hy * 100.0F, hz * 100.0F);
            color(t, 0.0F, 0.0F, 0.0F, 1.0F, anaglyph);
            t.vertex((hx - star.dx * tail) * 100.0F, (hy - star.dy * tail) * 100.0F, (hz - star.dz * tail) * 100.0F);
        }

        t.end();
        RenderSystem.lineWidth(1.0F);
    }

    /**
     * Curtains of the aurora low in the northern sky, towards -x, the pole the stars turn about: rays of green light
     * rising from a bright foot and fading to violet above, swaying and shimmering slowly.
     */
    private void renderAurora(Tesselator t, Atmosphere atm, float clear, boolean anaglyph) {
        float strength = atm.aurora * clear * atm.night;
        float time = atm.time;

        for (int k = 0; k < AURORA_CENTRES.length; k++) {
            float seed = k * 2.1F;
            t.begin();

            for (int i = 0; i < AURORA_STEPS; i++) {
                this.auroraPoint((float)i / AURORA_STEPS, k, seed, time, strength, this.auroraFrom);
                this.auroraPoint((float)(i + 1) / AURORA_STEPS, k, seed, time, strength, this.auroraTo);

                for (int band = 0; band < AURORA_HEIGHTS.length - 1; band++) {
                    this.auroraVertex(t, this.auroraFrom, AURORA_HEIGHTS[band], AURORA_COLORS[band], anaglyph);
                    this.auroraVertex(t, this.auroraFrom, AURORA_HEIGHTS[band + 1], AURORA_COLORS[band + 1], anaglyph);
                    this.auroraVertex(t, this.auroraTo, AURORA_HEIGHTS[band + 1], AURORA_COLORS[band + 1], anaglyph);
                    this.auroraVertex(t, this.auroraTo, AURORA_HEIGHTS[band], AURORA_COLORS[band], anaglyph);
                }
            }

            t.end();
        }
    }

    /** A point along the foot of curtain k, s from 0 to 1 along it: its direction, foot, height and brightness. */
    private void auroraPoint(float s, int k, float seed, float time, float strength, float[] out) {
        // Rays: two waves across the curtain that drift against each other, so the bright streaks come and go.
        float rays = (0.5F + 0.5F * Mth.sin(s * 97.0F + time * 0.09F + seed * 3.0F)) * (0.5F + 0.5F * Mth.sin(s * 41.0F - time * 0.05F + seed * 5.0F));
        float ripple = 0.5F + 0.5F * Mth.sin(s * 23.0F + time * 0.06F + seed);
        float ends = Mth.sqrt(Mth.sin(s * (float)Math.PI));
        out[0] = AURORA_CENTRES[k] + (s * 2.0F - 1.0F) * AURORA_SPANS[k] + 0.1F * Mth.sin(s * 7.0F + time * 0.011F + seed);
        out[1] = AURORA_FEET[k] + 0.035F * Mth.sin(s * 5.0F + seed + time * 0.004F);
        out[2] = (0.24F + 0.08F * Mth.sin(s * 9.0F + time * 0.017F + seed * 1.7F)) * (0.8F + 0.45F * rays);
        out[3] = strength * AURORA_STRENGTHS[k] * ends * (0.2F + 0.45F * ripple * ripple + 0.6F * rays);
    }

    private void auroraVertex(Tesselator t, float[] p, float h, float[] c, boolean anaglyph) {
        float br = p[3] * c[3];
        color(t, c[0] * br, c[1] * br, c[2] * br, 1.0F, anaglyph);
        float e = p[1] + p[2] * h;
        float ce = Mth.cos(e);
        t.vertex(-Mth.cos(p[0]) * ce * 99.0F, Mth.sin(e) * 99.0F, Mth.sin(p[0]) * ce * 99.0F);
    }

    /**
     * A rainbow round the point opposite the sun, as faint as a real one against a clear sky: the main bow, red outside
     * and violet inside, its colours running into each other and its inner edge fading into a sky a little brighter
     * inside it, and beyond it a much fainter second bow, its colours the other way round. Some stretches of it are
     * stronger than others, as the rain it shines in is thicker in some places, and they drift slowly along it.
     */
    private void renderRainbow(Tesselator t, Atmosphere atm, boolean anaglyph) {
        float ax = -atm.sunX;
        float ay = -atm.sunY;
        float az = -atm.sunZ;
        // Two directions across the antisolar point: x, and the one at right angles to both.
        this.across[0] = 0.0F;
        this.across[1] = az;
        this.across[2] = -ay;
        float strength = atm.rainbow * 0.12F;
        // How far along the bow its stronger stretches have drifted.
        float drift = atm.time / 9000.0F;
        // Its colours over the sky's rather than only added to them, a little of the sky's light taken where it is, so
        // that they show faintly against a bright sky as they do in a real one, rather than as a pale arc.
        RenderSystem.blendFunc(GL46C.GL_ONE, GL46C.GL_ONE_MINUS_SRC_ALPHA);
        t.begin();
        // The main bow: violet at 40.6 degrees from the antisolar point, red at 42.4.
        this.bow(t, ax, ay, az, 40.6F, 1.8F, strength, drift, anaglyph);
        // The second bow: red at 50.4 degrees, violet at 53.5, a third as bright.
        this.bow(t, ax, ay, az, 53.5F, -3.1F, strength * 0.3F, drift + 1.7F, anaglyph);
        // The sky inside the main bow, lit a little by the light the drops throw back at every angle up to the bow's.
        float[] white = {1.0F, 1.0F, 1.0F};
        int rings = 12;
        for (int i = 0; i < rings; i++) {
            float r0 = 40.2F * i / rings;
            float r1 = 40.2F * (i + 1) / rings;
            float b0 = insideGlow(r0) * strength * 0.14F;
            float b1 = insideGlow(r1) * strength * 0.14F;
            this.ring(t, ax, ay, az, r0, r1, white, white, b0, b1, drift, anaglyph);
        }

        t.end();
        RenderSystem.blendFunc(770, 1);
    }

    /** How bright the sky inside the main bow is lit, 0 to 1, at a distance in degrees from the antisolar point. */
    private static float insideGlow(float degrees) {
        float f = degrees / 40.2F;
        return f * f * f * f;
    }

    /**
     * One bow: from violet at {@code violet} degrees from the antisolar point to red {@code width} degrees on (less for a
     * bow whose red is inside), its colours blended smoothly, the red edge sharper than the violet one, as in a real bow.
     */
    private void bow(Tesselator t, float ax, float ay, float az, float violet, float width, float strength, float drift, boolean anaglyph) {
        int bands = 20;
        // Past the colours at either edge, the bow fades out: further on the violet side.
        float from = -0.4F;
        float to = 1.2F;
        float[] c0 = new float[3];
        float[] c1 = new float[3];
        for (int b = 0; b < bands; b++) {
            float u0 = from + (to - from) * b / bands;
            float u1 = from + (to - from) * (b + 1) / bands;
            bowColor(u0, c0);
            bowColor(u1, c1);
            this.ring(t, ax, ay, az, violet + width * u0, violet + width * u1, c0, c1, bowShape(u0) * strength, bowShape(u1) * strength, drift, anaglyph);
        }
    }

    /** How bright a bow is across it, from 0 at its violet edge to 1 at its red: soft on the violet side, sharp on the red. */
    private static float bowShape(float u) {
        return Atmosphere.smooth(-0.4F, 0.35F, u) * Atmosphere.smooth(1.2F, 0.85F, u);
    }

    /**
     * A bow's colour across it, from 0 at its violet edge to 1 at its red, blended smoothly between its colours and a
     * touch paler than pure ones, as the colours of a real bow overlap.
     */
    private static void bowColor(float u, float[] out) {
        float f = Math.max(0.0F, Math.min(u, 1.0F)) * (RAINBOW.length - 1);
        int i = Math.min((int)f, RAINBOW.length - 2);
        float s = f - i;
        s = s * s * (3.0F - 2.0F * s);
        float[] a = RAINBOW[i];
        float[] b = RAINBOW[i + 1];
        float r = a[0] + (b[0] - a[0]) * s;
        float g = a[1] + (b[1] - a[1]) * s;
        float bl = a[2] + (b[2] - a[2]) * s;
        float grey = (r + g + bl) / 3.0F;
        out[0] = r + (grey - r) * 0.12F;
        out[1] = g + (grey - g) * 0.12F;
        out[2] = bl + (grey - bl) * 0.12F;
    }

    /**
     * A ring round the antisolar point, from r0 to r1 degrees from it, in colour c0 at r0 and c1 at r1, as bright as b0 and
     * b1 there, stronger in some stretches round it than others.
     */
    private void ring(Tesselator t, float ax, float ay, float az, float r0, float r1, float[] c0, float[] c1, float b0, float b1, float drift, boolean anaglyph) {
        if (b0 <= 0.0F && b1 <= 0.0F) {
            return;
        }

        int steps = 96;
        float rad0 = r0 * (float)Math.PI / 180.0F;
        float rad1 = r1 * (float)Math.PI / 180.0F;
        for (int i = 0; i < steps; i++) {
            float p0 = i * (float)Math.PI * 2.0F / steps;
            float p1 = (i + 1) * (float)Math.PI * 2.0F / steps;
            float s0 = stretch(p0, drift);
            float s1 = stretch(p1, drift);
            this.bowVertex(t, ax, ay, az, rad0, p0, c0, b0 * s0, anaglyph);
            this.bowVertex(t, ax, ay, az, rad1, p0, c1, b1 * s0, anaglyph);
            this.bowVertex(t, ax, ay, az, rad1, p1, c1, b1 * s1, anaglyph);
            this.bowVertex(t, ax, ay, az, rad0, p1, c0, b0 * s1, anaglyph);
        }
    }

    /** How strong a bow is at an angle round the antisolar point: stronger in some stretches than others, 0.35 to 1. */
    private static float stretch(float around, float drift) {
        float a = 0.5F + 0.5F * Mth.sin(around * 2.0F + drift);
        float b = 0.5F + 0.5F * Mth.sin(around * 3.0F - drift * 1.3F + 2.1F);
        return 0.35F + 0.65F * (a * 0.65F + b * 0.35F);
    }

    private void bowVertex(Tesselator t, float ax, float ay, float az, float radius, float around, float[] c, float strength, boolean anaglyph) {
        float cr = Mth.cos(radius);
        float sr = Mth.sin(radius);
        float ca = Mth.cos(around);
        float sa = Mth.sin(around);
        float[] e2 = this.across;
        float x = ax * cr + (ca + e2[0] * sa) * sr;
        float y = ay * cr + e2[1] * sa * sr;
        float z = az * cr + e2[2] * sa * sr;
        // Only above the ground, fading out towards the horizon. It takes three quarters as much of the sky's light as it
        // gives (the inside glow, being white, adds to it only).
        float br = strength * Atmosphere.smooth(-0.02F, 0.15F, y);
        float takes = c[0] + c[1] + c[2] >= 2.99F ? 0.0F : br * 0.75F;
        color(t, c[0] * br, c[1] * br, c[2] * br, takes, anaglyph);
        t.vertex(x * 98.0F, y * 98.0F, z * 98.0F);
    }

    /** Sets a colour uniform (with a fourth number) for the program in use, mixed for the 3D Anaglyph option if it is on. */
    private void uniformColor(Shader s, String name, float r, float g, float b, float w, boolean anaglyph) {
        float[] c = this.color;
        c[0] = r;
        c[1] = g;
        c[2] = b;
        if (anaglyph) {
            anaglyph(c);
        }

        s.setVec4(name, c[0], c[1], c[2], w);
    }

    private static void color(Tesselator t, float r, float g, float b, float alpha, boolean anaglyph) {
        if (anaglyph) {
            float rr = (r * 30.0F + g * 59.0F + b * 11.0F) / 100.0F;
            float gg = (r * 30.0F + g * 70.0F) / 100.0F;
            float bb = (r * 30.0F + b * 70.0F) / 100.0F;
            r = rr;
            g = gg;
            b = bb;
        }

        t.color(Math.min(r, 1.0F), Math.min(g, 1.0F), Math.min(b, 1.0F), Math.min(alpha, 1.0F));
    }

    private static void anaglyph(float[] c) {
        float r = (c[0] * 30.0F + c[1] * 59.0F + c[2] * 11.0F) / 100.0F;
        float g = (c[0] * 30.0F + c[1] * 70.0F) / 100.0F;
        float b = (c[0] * 30.0F + c[2] * 70.0F) / 100.0F;
        c[0] = r;
        c[1] = g;
        c[2] = b;
    }
}
