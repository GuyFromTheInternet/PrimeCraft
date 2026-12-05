package net.minecraft.client.renderer;

import net.minecraft.client.Minecraft;
import net.minecraft.client.renderer.gpu.FrameUniforms;
import net.minecraft.client.renderer.gpu.RenderSystem;
import net.minecraft.world.entity.Entity;
import net.minecraft.world.entity.Mob;
import net.minecraft.world.item.ItemInstance;
import net.minecraft.world.level.Level;
import net.minecraft.world.level.LightColor;
import net.minecraft.world.level.material.Material;
import net.minecraft.world.level.tile.Tile;

/**
 * The light on the world. Every surface carries its sky and block light (see {@link LightColor}) and, if it has one,
 * the way it faces; the shaders light it from those (see {@code shaders/include/lighting.glsl}): the whole sky from
 * above, the sun or the moon from its direction where the sky is open enough to see it, and the warm light of torches,
 * fire and lava, all coloured for the time of day, the weather and the moon. This class works out, once a frame, what
 * the shaders light by, and gives the same light to the few things the game colours itself: the fog in caves, the murk
 * under water, an entity's shadow.
 */
public class WorldLight {
    private static WorldLight instance;
    /** How much of the sky's light on an upward face at noon comes from the whole sky; the rest is the sun's. */
    private static final float AMBIENT_SHARE = 0.62F;
    private static final float DIRECT_SHARE = 1.0F - AMBIENT_SHARE;

    private final Minecraft mc;
    private final float[] skyAmbient = new float[]{1.0F, 1.0F, 1.0F};
    private final float[] sunLight = new float[3];
    private final float[] ambientFloor = new float[]{0.04F, 0.045F, 0.06F};
    private final float[] tint = new float[]{1.0F, 1.0F, 1.0F};
    private float lightX;
    private float lightY = 1.0F;
    private float lightZ;
    private float darken;
    private float flicker = 1.0F;
    private boolean nether;
    private float gamma;
    private final float[] color = new float[3];
    private final float[] blockLight = new float[3];

    public WorldLight(Minecraft mc) {
        instance = this;
        this.mc = mc;
    }

    /** Lights what is drawn next by the world's light, until {@link #turnOff()}: the world, entities, particles, the held item. */
    public void turnOn() {
        RenderSystem.setWorldLighting(true);
        RenderSystem.setLight(LightColor.FULL_BRIGHT);
    }

    public void turnOff() {
        RenderSystem.setWorldLighting(false);
    }

    /**
     * Stops lighting by the world's light, for something that shines by itself (lightning, a name tag, a flashing TNT
     * block), and tells whether it was on, to hand to {@link #resume(boolean)} afterwards.
     */
    public static boolean suspend() {
        boolean wasOn = RenderSystem.isWorldLighting();
        if (wasOn) {
            RenderSystem.setWorldLighting(false);
        }

        return wasOn;
    }

    public static void resume(boolean wasOn) {
        if (wasOn) {
            RenderSystem.setWorldLighting(true);
        }
    }

    /** Whether things drawn now are lit by the world's light. */
    public static boolean isOn() {
        return RenderSystem.isWorldLighting();
    }

    /**
     * The light that what is drawn next without a light of its own is lit by (an entity, the held item): a
     * {@link LightColor}. Set it again before each such thing.
     */
    public static void setLight(int light) {
        RenderSystem.setLight(light);
    }

    /** The light set by {@link #setLight(int)}. */
    public static int getLight() {
        return RenderSystem.getLight();
    }

    /**
     * The light to draw an item in as a flat sprite, held or lying on the ground: the given light, shining by itself if
     * the item is a block that gives off light (a torch shines in its flame, as its texture's emission map says). An
     * item drawn as a block finds the faces that shine itself, see {@link TileRenderer#renderTile}.
     */
    public static int forItem(int light, ItemInstance item) {
        return item != null && item.id < 256 && Tile.lightEmission[item.id] > 0 ? LightColor.glowing(light, Tile.lightEmission[item.id]) : light;
    }

    /** Sets up the light an entity is drawn in: the light where it is, and its own fire's if it is burning. */
    public static void forEntity(Entity entity, float a) {
        int light = entity.getLightColor(a);
        if (entity.isOnFire()) {
            light = LightColor.max(light, LightColor.pack(0, 15));
        }

        setLight(light);
    }

    /**
     * How bright a light looks, 0 to 1, for things that fade with the light rather than take its colour (an entity's
     * shadow, the screen's edges in the dark).
     */
    public static float luminance(int light) {
        float[] c = colorOf(light);
        return Math.min(c[0] * 0.3F + c[1] * 0.59F + c[2] * 0.11F, 1.0F);
    }

    /** The colour of a light, a {@link LightColor}, on something lit from all round, this frame. The array is reused. */
    public static float[] colorOf(int light) {
        return instance.colorAt((light >> 16 & 0xFF) / 16.0F, (light & 0xFF) / 16.0F);
    }

    /**
     * The colour of light at a sky and block light level, 0 to 15 each with fractions, on something lit from all round,
     * as the shaders work it out (worldLight with no normal): for the fog, the water and anything else coloured by the
     * light where the camera is. The array is reused.
     */
    public float[] colorAt(float sky, float block) {
        float skyBr = curve(clamp((sky - this.darken) / 15.0F));
        float direct = 0.5F + 0.5F * Math.max(this.lightY, 0.0F);
        float t = clamp((sky - 11.5F) / 3.5F);
        float sunSeen = t * t * (3.0F - 2.0F * t);
        float b = clamp(block / 15.0F);
        float near = b * b;
        float blockBr = curve(b) * this.flicker;
        float[] blockLight = this.blockLight;
        if (this.nether) {
            Atmosphere.set(blockLight, blockBr * 1.05F, blockBr * (0.62F + 0.28F * near), blockBr * (0.36F + 0.36F * near));
        } else {
            Atmosphere.set(blockLight, blockBr, blockBr * (0.7F + 0.22F * near), blockBr * (0.42F + 0.38F * near));
        }

        for (int i = 0; i < 3; i++) {
            float s = Math.min(skyBr * (this.skyAmbient[i] + this.sunLight[i] * direct * sunSeen), 1.0F);
            float c = 1.0F - (1.0F - s) * (1.0F - Math.min(blockLight[i], 1.0F));
            c += this.ambientFloor[i] * (1.0F - c);
            c *= this.tint[i];
            if (this.gamma > 0.0F) {
                c = brightnessLift(c, this.gamma);
            }

            this.color[i] = c;
        }

        return this.color;
    }

    /**
     * Works out the light for the frame about to be drawn and hands it to the shaders; the atmosphere must be prepared
     * for the frame already.
     */
    public void update(Atmosphere atmosphere) {
        Level level = this.mc.level;
        Mob camera = this.mc.cameraTargetPlayer;
        if (level == null || camera == null) {
            return;
        }

        this.nether = level.dimension.hasCeiling;
        this.flicker = 1.0F + atmosphere.getFlicker() * 0.1F;
        this.darken = atmosphere.skyDarken;
        this.gamma = this.mc.options.gamma;
        Atmosphere.set(this.ambientFloor, this.nether ? 0.13F : 0.04F, this.nether ? 0.06F : 0.045F, this.nether ? 0.045F : 0.06F);
        Atmosphere.set(this.tint, 1.0F, 1.0F, 1.0F);
        if (camera.isUnderLiquid(Material.water)) {
            Atmosphere.set(this.tint, 0.72F, 0.9F, 1.0F);
        } else if (camera.isUnderLiquid(Material.lava)) {
            Atmosphere.set(this.tint, 1.0F, 0.7F, 0.5F);
        }

        // The sun lights the world from its direction until it touches the horizon, then the moon takes over, weaker
        // and weaker with its phase; clouds hide both, and what they hide comes back softly from the whole sky.
        float h = atmosphere.sunHeight;
        float direct;
        float sign;
        if (h >= 0.0F) {
            direct = Atmosphere.smooth(-0.02F, 0.08F, h);
            sign = 1.0F;
        } else {
            direct = Atmosphere.smooth(-0.02F, 0.08F, -h) * atmosphere.moonLight * 0.5F;
            sign = -1.0F;
        }

        this.lightX = atmosphere.sunX * sign;
        this.lightY = atmosphere.sunY * sign;
        this.lightZ = atmosphere.sunZ * sign;
        float clear = 1.0F - atmosphere.rain * 0.9F;
        float[] sky = atmosphere.skyLight;
        // The shade is a little bluer than the sunlight, the sky being blue.
        float skyLum = Math.max(Atmosphere.luminance(atmosphere.zenith), 0.02F);
        float ambient = AMBIENT_SHARE + DIRECT_SHARE * (1.0F - clear) * 0.7F;
        for (int i = 0; i < 3; i++) {
            float skyTint = Atmosphere.mix(1.0F, Math.min(atmosphere.zenith[i] / skyLum, 1.6F), 0.22F);
            this.skyAmbient[i] = sky[i] * skyTint * ambient;
        }

        Atmosphere.set(this.sunLight, sky[0] * 1.04F, sky[1], sky[2] * 0.93F);
        float sun = DIRECT_SHARE * direct * clear;
        for (int i = 0; i < 3; i++) {
            this.sunLight[i] *= sun;
        }

        FrameUniforms frame = RenderSystem.frame();
        frame.set(FrameUniforms.SKY_AMBIENT, this.skyAmbient, this.darken);
        frame.set(FrameUniforms.SUN_LIGHT, this.sunLight, this.flicker);
        frame.set(FrameUniforms.LIGHT_DIR, this.lightX, this.lightY, this.lightZ, this.nether ? 1.0F : 0.0F);
        frame.set(FrameUniforms.AMBIENT_FLOOR, this.ambientFloor, this.gamma);
        frame.set(FrameUniforms.TINT, this.tint, 0.0F);
    }

    /** How bright a light level looks, 0 to 1 for levels 0 to 15: the shape of b1.7.3's light, without its floor. */
    private static float curve(float f) {
        return f / ((1.0F - f) * 3.0F + 1.0F);
    }

    private static float clamp(float v) {
        return v < 0.0F ? 0.0F : (v > 1.0F ? 1.0F : v);
    }

    /** The Brightness option: 0 leaves a colour as it is, 1 lifts the dark as far as it goes. */
    private static float brightnessLift(float c, float g) {
        float inv = 1.0F - Math.min(c, 1.0F);
        return c * (1.0F - g) + (1.0F - inv * inv * inv * inv) * g;
    }
}
