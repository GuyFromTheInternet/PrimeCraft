package net.minecraft.client.renderer;

import java.util.ArrayList;
import java.util.List;
import java.util.Random;
import net.minecraft.client.Minecraft;
import net.minecraft.client.renderer.gpu.FrameUniforms;
import net.minecraft.world.entity.Mob;
import net.minecraft.world.level.Level;
import net.minecraft.world.level.LightColor;
import net.minecraft.world.level.biome.Biome;
import net.minecraft.world.level.material.Material;
import util.Mth;

/**
 * PrimeCraft's weather and light. It keeps what changes from tick to tick (torch flicker, wind and cloud drift, how wet
 * the world still is after rain, morning mist, the aurora, flashes inside storm clouds, shooting stars, the biome's
 * tint on the fog, how much sky the camera sees) and works out each frame the colours that follow from it and from the
 * time of day: the sky, the sun's glow, the fog, the clouds and the light that falls on the world. The sky and the
 * fog are drawn by the shaders from what {@link #writeFrame} hands them.
 */
public class Atmosphere {
    /** The fraction of daylight a fully grown storm takes away, as in b1.7.3: rain and thunder each take 5/16. */
    private static final float WEATHER_DARKEN = 5.0F / 16.0F;
    /** How many ticks the ground takes to dry after the rain has stopped. */
    private static final float DRYING_TICKS = 4800.0F;

    private final Minecraft mc;
    private final Random random = new Random(0x5EEDL);
    private Level level;

    private float flicker;
    private float flickerSpeed;
    private float wind;
    private float oWind;
    private double cloudX;
    private double cloudZ;
    private double oCloudX;
    private double oCloudZ;
    private float wetness;
    private float oWetness;
    private float mistLevel;
    private float oMistLevel;
    private float auroraLevel;
    private float oAuroraLevel;
    private float sheetFlash;
    private float oSheetFlash;
    private int sheetFlashTicks;
    private int thunderDelay = -1;
    private float tintR = 1.0F;
    private float tintG = 1.0F;
    private float tintB = 1.0F;
    private float tintWeight;
    private float cameraSky = 15.0F;
    private float cameraBlock;
    private long luckDay = Long.MIN_VALUE;
    private boolean mistyMorning;
    private float auroraChance;
    private final List<Atmosphere.ShootingStar> shootingStars = new ArrayList<>();

    /** Set by the test harness to hold a value still, for pictures; negative leaves it to the weather. */
    public float forcedMist = -1.0F;
    public float forcedAurora = -1.0F;
    public float forcedWetness = -1.0F;

    // Worked out by prepare() for the frame being drawn.
    public float sunX;
    public float sunY;
    public float sunZ;
    /** 1 at noon, 0 with the sun on the horizon, -1 at midnight. */
    public float sunHeight;
    /** How much the sky lights the world, 0 at night to 1 by day, as b1.7.3 works it out. */
    public float daylight;
    /** 1 with the sun on the horizon, fading as it climbs or sinks. */
    public float twilight;
    /** 0 by day, 1 in the depth of the night. */
    public float night;
    /** 0 to 7, full moon first. */
    public int moonPhase;
    /** How much of the moon is lit: 1 full, 0 new. */
    public float moonLight;
    public float rain;
    public float thunder;
    /** A lightning bolt lighting up the world, 0 to 1. */
    public float boltFlash;
    /** Lightning flickering inside the storm clouds, 0 to 1. */
    public float cloudFlash;
    public final float[] zenith = new float[3];
    public final float[] horizon = new float[3];
    /** The glow along the horizon on the sun's side at sunrise and sunset. */
    public final float[] glow = new float[3];
    public float glowStrength;
    /** The haze around the sun. */
    public final float[] halo = new float[3];
    public float haloStrength;
    public final float[] sunColor = new float[3];
    public final float[] cloudTop = new float[3];
    public final float[] cloudBottom = new float[3];
    public float cloudAlpha;
    public final float[] stormTop = new float[3];
    public final float[] stormBottom = new float[3];
    public float stormAlpha;
    /** The colour of sunlight or moonlight on the world, and how many levels the sky light is lowered by. */
    public final float[] skyLight = new float[3];
    public float skyDarken;
    public float stars;
    public float rainbow;
    public float aurora;
    public float mist;
    public float windX;
    public float windZ;
    public float windStrength;
    /** The wind near the ground, gusts and all, that particles, falling leaves, the snow and the rain drift in. */
    public final Wind air = new Wind();
    public double cloudOffsetX;
    public double cloudOffsetZ;
    /** The game time in ticks, with the fraction of the frame: for anything that moves on its own. */
    public float time;
    /**
     * How far the stars have turned beyond the sun through the year, in degrees: they come round a little earlier every
     * night, back to the same place at the same hour after {@link StarField#YEAR_DAYS} days.
     */
    public float starDrift;
    /** The glow of towns over the night sky, as the Light Pollution option has it. */
    public final LightPollution pollution = new LightPollution();

    public Atmosphere(Minecraft mc) {
        this.mc = mc;
    }

    /** Torch flicker: a small random wander around 0. */
    public float getFlicker() {
        return this.flicker;
    }

    public List<Atmosphere.ShootingStar> getShootingStars() {
        return this.shootingStars;
    }

    /** Puts the clouds back where a newly started game has them. */
    public void resetCloudDrift() {
        this.cloudX = this.oCloudX = 0.0;
        this.cloudZ = this.oCloudZ = 0.0;
    }

    /** How wet the world still is from rain, 0 to 1: the rainbow comes out as it dries. */
    public float getWetness() {
        return this.wetness;
    }

    /** Brings the mist, the aurora and the wetness the test harness holds straight to the values it holds them at. */
    public void applyForced() {
        if (this.forcedMist >= 0.0F) {
            this.mistLevel = this.oMistLevel = this.forcedMist;
        }

        if (this.forcedAurora >= 0.0F) {
            this.auroraLevel = this.oAuroraLevel = this.forcedAurora;
        }

        if (this.forcedWetness >= 0.0F) {
            this.wetness = this.oWetness = this.forcedWetness;
        }
    }

    /** Leaves mist, the aurora and the wetness to the weather again, and clears the sky of shooting stars. */
    public void clearForced() {
        this.forcedMist = -1.0F;
        this.forcedAurora = -1.0F;
        this.forcedWetness = -1.0F;
        this.shootingStars.clear();
    }

    /** Sends a shooting star across the sky, the same one for the same seed, already a part of its way along. */
    public Atmosphere.ShootingStar addShootingStar(long seed, float progress) {
        Atmosphere.ShootingStar star = new Atmosphere.ShootingStar(new Random(seed));
        star.age = Math.min((int)(star.life * progress), star.life);
        this.shootingStars.add(star);
        return star;
    }

    public void tick() {
        Level level = this.mc.level;
        Mob camera = this.mc.cameraTargetPlayer;
        if (level == null || camera == null) {
            return;
        }

        if (level != this.level) {
            this.level = level;
            this.shootingStars.clear();
            this.updateLuck(level, true);
            this.settle();
        }

        this.pollution.tick(this.mc.options.lightPollution);
        Random r = this.random;
        this.flickerSpeed += (r.nextFloat() - r.nextFloat()) * r.nextFloat() * r.nextFloat();
        this.flickerSpeed *= 0.9F;
        this.flicker = this.flickerSpeed;

        this.oWind = this.wind;
        this.wind += (this.windTarget(level) - this.wind) * 0.01F;
        this.oCloudX = this.cloudX;
        this.oCloudZ = this.cloudZ;
        float angle = this.windAngle(level, 1.0F);
        float speed = 0.03F * (1.0F + this.wind * 4.0F);
        this.cloudX += Mth.cos(angle) * speed;
        this.cloudZ += Mth.sin(angle) * speed;
        this.air.tick(this.wind, angle);

        this.oWetness = this.wetness;
        this.wetness = this.wetnessTarget(level, this.wetness);
        this.updateLuck(level, false);
        this.oMistLevel = this.mistLevel;
        this.mistLevel += (this.mistTarget(level, camera) - this.mistLevel) * 0.02F;
        this.oAuroraLevel = this.auroraLevel;
        this.auroraLevel += (this.auroraTarget(level, camera) - this.auroraLevel) * 0.01F;
        this.tickTint(level, camera, 0.03F);
        this.tickCameraLight(level, camera, 0.1F);
        this.tickSheetLightning(level, camera);
        this.tickShootingStars(level);
    }

    /**
     * Brings everything that eases towards the weather straight to where it is heading, as if it had been that way for
     * a while. A new world starts settled, and the test harness settles for each picture.
     */
    public void settle() {
        Level level = this.mc.level;
        Mob camera = this.mc.cameraTargetPlayer;
        if (level == null || camera == null) {
            return;
        }

        this.wind = this.oWind = this.windTarget(level);
        this.pollution.settle(this.mc.options.lightPollution);
        this.wetness = this.oWetness = this.forcedWetness >= 0.0F ? this.forcedWetness : level.getRainLevel(1.0F);
        this.updateLuck(level, false);
        this.mistLevel = this.oMistLevel = this.mistTarget(level, camera);
        this.auroraLevel = this.oAuroraLevel = this.auroraTarget(level, camera);
        this.tickTint(level, camera, 1.0F);
        this.tickCameraLight(level, camera, 1.0F);
        this.sheetFlash = this.oSheetFlash = 0.0F;
        this.sheetFlashTicks = 0;
        this.flicker = this.flickerSpeed = 0.0F;
        this.resetCloudDrift();
    }

    private float windTarget(Level level) {
        return 0.12F + level.getRainLevel(1.0F) * 0.38F + level.getThunderLevel(1.0F) * 0.5F;
    }

    /** The way the wind blows, in radians from +x: it wanders slowly within about 50 degrees of east. */
    private float windAngle(Level level, float a) {
        double t = level.getTickTime() + a;
        return (float)(Math.sin(t * 7.0E-4) * 0.55 + Math.sin(t * 0.0023 + 1.3) * 0.3);
    }

    private float wetnessTarget(Level level, float wet) {
        if (this.forcedWetness >= 0.0F) {
            return this.forcedWetness;
        }

        float rain = level.getRainLevel(1.0F);
        return rain > wet ? wet + (rain - wet) * 0.02F : Math.max(rain, wet - 1.0F / DRYING_TICKS);
    }

    /** The day count, read the way the sky shows it (the harness can hold the time of day). */
    private static long dayTime(Level level) {
        return level.fixedDayTime >= 0L ? level.fixedDayTime : level.getTime();
    }

    /** Which mornings are misty and which nights have an aurora: fixed for each world and day. */
    private void updateLuck(Level level, boolean force) {
        long day = (dayTime(level) + 6000L) / 24000L;
        if (force || day != this.luckDay) {
            this.luckDay = day;
            Random luck = new Random(level.getSeed() * 341873128712L + day * 132897987541L);
            this.mistyMorning = luck.nextInt(100) < 35;
            this.auroraChance = luck.nextInt(100) < 70 ? 0.55F + luck.nextFloat() * 0.45F : 0.0F;
        }
    }

    private float mistTarget(Level level, Mob camera) {
        if (this.forcedMist >= 0.0F) {
            return this.forcedMist;
        }

        if (level.dimension.foggy) {
            return 0.0F;
        }

        long tod = dayTime(level) % 24000L;
        float morning;
        if (tod >= 21500L) {
            morning = (tod - 21500L) / 2000.0F;
        } else if (tod < 1500L) {
            morning = 1.0F;
        } else if (tod < 3500L) {
            morning = 1.0F - (tod - 1500L) / 2000.0F;
        } else {
            morning = 0.0F;
        }

        morning = Math.min(morning, 1.0F);
        float target = morning * (this.mistyMorning ? 0.85F : 0.15F);
        Biome biome = this.biomeAt(level, camera);
        if (biome == Biome.swampland) {
            target = Math.max(target, 0.35F);
        }

        target += level.getRainLevel(1.0F) * 0.2F;
        // Mist lies in the low ground: it thins out above the hills.
        float low = clamp((96.0F - (float)camera.y) / 32.0F);
        return Math.min(target * low, 1.0F);
    }

    private float auroraTarget(Level level, Mob camera) {
        if (this.forcedAurora >= 0.0F) {
            return this.forcedAurora;
        }

        if (level.dimension.hasCeiling) {
            return 0.0F;
        }

        float temp = (float)level.getBiomeSource().getTemperature(Mth.floor(camera.x), Mth.floor(camera.z));
        float cold = clamp((0.45F - temp) / 0.25F);
        float sunHeight = Mth.cos(level.getTimeOfDay(1.0F) * (float) Math.PI * 2.0F);
        float dark = smooth(-0.1F, -0.4F, sunHeight);
        return cold * dark * this.auroraChance * (1.0F - level.getRainLevel(1.0F));
    }

    private Biome biomeAt(Level level, Mob camera) {
        return level.getBiomeSource().getBiome(Mth.floor(camera.x), Mth.floor(camera.z));
    }

    /** Eases the fog's tint towards the biome the camera is in. */
    private void tickTint(Level level, Mob camera, float rate) {
        float r = 1.0F;
        float g = 1.0F;
        float b = 1.0F;
        float w = 0.0F;
        if (!level.dimension.foggy) {
            Biome biome = this.biomeAt(level, camera);
            if (biome == Biome.desert) {
                r = 1.0F;
                g = 0.86F;
                b = 0.64F;
                w = 0.25F;
            } else if (biome == Biome.savanna || biome == Biome.shrubland) {
                r = 1.0F;
                g = 0.92F;
                b = 0.74F;
                w = 0.14F;
            } else if (biome == Biome.swampland) {
                r = 0.6F;
                g = 0.72F;
                b = 0.52F;
                w = 0.4F;
            } else if (biome == Biome.rainForest) {
                r = 0.78F;
                g = 0.94F;
                b = 0.82F;
                w = 0.16F;
            } else if (biome == Biome.taiga || biome == Biome.tundra || biome == Biome.iceDesert) {
                r = 0.84F;
                g = 0.92F;
                b = 1.0F;
                w = 0.3F;
            } else if (biome == Biome.forest || biome == Biome.seasonalForest) {
                r = 0.86F;
                g = 0.96F;
                b = 0.86F;
                w = 0.1F;
            }
        }

        this.tintR += (r - this.tintR) * rate;
        this.tintG += (g - this.tintG) * rate;
        this.tintB += (b - this.tintB) * rate;
        this.tintWeight += (w - this.tintWeight) * rate;
    }

    /** Eases how much sky and block light reach the camera, which decides how dark the fog is in caves. */
    private void tickCameraLight(Level level, Mob camera, float rate) {
        int light = level.getLightColor(Mth.floor(camera.x), Mth.floor(camera.y + camera.getHeadHeight()), Mth.floor(camera.z), 0);
        this.cameraSky += (LightColor.sky(light) - this.cameraSky) * rate;
        this.cameraBlock += (LightColor.block(light) - this.cameraBlock) * rate;
    }

    /** In a thunderstorm the clouds light up from inside now and then, with thunder rolling in a little later. */
    private void tickSheetLightning(Level level, Mob camera) {
        this.oSheetFlash = this.sheetFlash;
        if (this.sheetFlashTicks > 0) {
            this.sheetFlashTicks--;
            this.sheetFlash = this.random.nextInt(3) == 0 ? this.sheetFlash * 0.3F : 0.35F + this.random.nextFloat() * 0.65F;
        } else {
            this.sheetFlash *= 0.4F;
            if (level.getThunderLevel(1.0F) > 0.4F && !level.dimension.hasCeiling && this.random.nextInt(220) == 0) {
                this.sheetFlashTicks = 2 + this.random.nextInt(6);
                this.thunderDelay = 30 + this.random.nextInt(60);
            }
        }

        if (this.thunderDelay >= 0 && this.thunderDelay-- == 0) {
            double angle = this.random.nextDouble() * Math.PI * 2.0;
            level.playSound(
                camera.x + Math.cos(angle) * 6.0,
                camera.y + 4.0,
                camera.z + Math.sin(angle) * 6.0,
                "ambient.weather.thunder",
                0.5F + this.random.nextFloat() * 0.4F,
                0.55F + this.random.nextFloat() * 0.2F
            );
        }
    }

    private void tickShootingStars(Level level) {
        for (int i = this.shootingStars.size() - 1; i >= 0; i--) {
            Atmosphere.ShootingStar star = this.shootingStars.get(i);
            if (++star.age > star.life) {
                this.shootingStars.remove(i);
            }
        }

        float sunHeight = Mth.cos(level.getTimeOfDay(1.0F) * (float) Math.PI * 2.0F);
        if (!level.dimension.hasCeiling && sunHeight < -0.3F && level.getRainLevel(1.0F) < 0.2F && this.random.nextInt(260) == 0) {
            this.shootingStars.add(new Atmosphere.ShootingStar(this.random));
        }
    }

    /** Works out the colours and strengths for the frame about to be drawn. */
    public void prepare(float a) {
        Level level = this.mc.level;
        Mob camera = this.mc.cameraTargetPlayer;
        // From the clock the sky goes by, so a sky the test harness holds still twinkles the same way every time.
        // Waves, twinkling and the like keep the ticks' pace when fast time runs the day by; held still with the time.
        long ticks = level.fixedDayTime >= 0L ? level.fixedDayTime : level.getTickTime();
        this.time = (float)(ticks % 240000L) + a;
        long year = StarField.YEAR_DAYS * 24000L;
        float dayA = level.fixedDayTime >= 0L ? 0.0F : a * level.dayTimeSpeed;
        this.starDrift = ((float)(dayTime(level) % year) + dayA) / year * 360.0F;
        float td = level.getTimeOfDay(a);
        float angle = td * (float) Math.PI * 2.0F;
        this.sunX = 0.0F;
        this.sunY = Mth.cos(angle);
        this.sunZ = Mth.sin(angle);
        float h = this.sunY;
        this.sunHeight = h;
        this.daylight = clamp(h * 2.0F + 0.5F);
        this.twilight = smooth(0.42F, 0.0F, Math.abs(h));
        this.night = smooth(0.05F, -0.35F, h);
        this.moonPhase = (int)(dayTime(level) / 24000L % 8L);
        this.moonLight = 0.5F + 0.5F * Mth.cos(this.moonPhase * (float) Math.PI / 4.0F);
        this.rain = level.getRainLevel(a);
        this.thunder = level.getThunderLevel(a);
        this.boltFlash = level.lightningFlash > 0 ? Math.min(level.lightningFlash - a, 1.0F) : 0.0F;
        this.cloudFlash = Math.max(this.oSheetFlash + (this.sheetFlash - this.oSheetFlash) * a, this.boltFlash);
        this.windStrength = this.oWind + (this.wind - this.oWind) * a;
        float windAngle = this.windAngle(level, a);
        this.windX = Mth.cos(windAngle) * this.windStrength;
        this.windZ = Mth.sin(windAngle) * this.windStrength;
        this.cloudOffsetX = this.oCloudX + (this.cloudX - this.oCloudX) * a;
        this.cloudOffsetZ = this.oCloudZ + (this.cloudZ - this.oCloudZ) * a;
        float wet = this.oWetness + (this.wetness - this.oWetness) * a;
        this.mist = this.oMistLevel + (this.mistLevel - this.oMistLevel) * a;
        this.aurora = this.oAuroraLevel + (this.auroraLevel - this.oAuroraLevel) * a;
        this.rainbow = clamp(wet * 1.6F - this.rain * 4.0F) * smooth(-0.05F, 0.1F, h);
        float starShape = clamp(1.0F - (h * 2.0F + 0.75F));
        this.stars = starShape * starShape * (1.0F - this.rain);
        this.pollution.prepare(a, this.night, this.rain);
        this.prepareSky(level, camera);
        this.prepareClouds();
        this.prepareSkyLight();
    }

    private void prepareSky(Level level, Mob camera) {
        float h = this.sunHeight;
        int x = Mth.floor(camera.x);
        int z = Mth.floor(camera.z);
        float temp = (float)level.getBiomeSource().getTemperature(x, z);
        int sc = level.getBiomeSource().getBiome(x, z).getSkyColor(temp);
        float sr = (sc >> 16 & 0xFF) / 255.0F;
        float sg = (sc >> 8 & 0xFF) / 255.0F;
        float sb = (sc & 0xFF) / 255.0F;
        float m = this.moonLight;
        float d = this.daylight;
        // The zenith is a deeper blue than the biome's sky colour, the horizon a paler one.
        set(this.zenith,
            mix(0.008F + m * 0.01F, (float)Math.pow(sr, 1.35) * 0.92F, d),
            mix(0.012F + m * 0.016F, (float)Math.pow(sg, 1.2) * 0.95F, d),
            mix(0.035F + m * 0.04F, sb, d));
        set(this.horizon,
            mix(0.025F + m * 0.025F, mix(sr, 0.8F, 0.62F), d),
            mix(0.035F + m * 0.035F, mix(sg, 0.87F, 0.62F), d),
            mix(0.075F + m * 0.06F, mix(sb, 1.0F, 0.62F), d));
        // At twilight the sky turns violet overhead and warm along the whole horizon.
        float tw = this.twilight;
        float lift = Math.max(d, 0.3F);
        lerp(this.zenith, 0.22F * lift, 0.24F * lift, 0.46F * lift, tw * 0.35F);
        lerp(this.horizon, 0.95F * lift, 0.64F * lift, 0.5F * lift, tw * 0.3F);
        float up = smooth(-0.05F, 0.2F, h);
        set(this.glow, 1.0F, mix(0.4F, 0.72F, up), mix(0.12F, 0.38F, up));
        this.glowStrength = tw * smooth(-0.35F, -0.1F, h) * (1.0F - this.rain * 0.9F);
        set(this.halo, 1.0F, mix(0.55F, 0.95F, smooth(0.0F, 0.4F, h)), mix(0.25F, 0.82F, smooth(0.0F, 0.4F, h)));
        this.haloStrength = smooth(-0.2F, 0.05F, h) * (1.0F - this.rain * 0.95F);
        set(this.sunColor, 1.0F, mix(0.62F, 1.0F, smooth(-0.02F, 0.3F, h)), mix(0.35F, 1.0F, smooth(-0.02F, 0.35F, h)));
        this.weather(this.zenith, 0.75F, 0.75F);
        this.weather(this.horizon, 0.75F, 0.75F);
        this.weather(this.glow, 0.75F, 0.75F);
        lerp(this.zenith, 0.72F, 0.76F, 0.95F, this.cloudFlash * 0.45F);
        lerp(this.horizon, 0.72F, 0.76F, 0.95F, this.cloudFlash * 0.45F);
    }

    private void prepareClouds() {
        float dc = this.daylight;
        float m = this.moonLight;
        set(this.cloudTop, mix(0.09F + m * 0.07F, 1.0F, dc), mix(0.1F + m * 0.08F, 1.0F, dc), mix(0.16F + m * 0.11F, 1.0F, dc));
        set(this.cloudBottom, mix(0.05F + m * 0.03F, 0.8F, dc), mix(0.06F + m * 0.04F, 0.82F, dc), mix(0.1F + m * 0.06F, 0.88F, dc));
        float warm = this.twilight * (1.0F - this.night * 0.6F);
        float lift = Math.max(dc, 0.4F);
        lerp(this.cloudTop, 1.0F * lift, 0.7F * lift, 0.48F * lift, warm * 0.75F);
        lerp(this.cloudBottom, 0.92F * lift, 0.5F * lift, 0.46F * lift, warm * 0.7F);
        this.weather(this.cloudTop, 0.8F, 0.85F);
        this.weather(this.cloudBottom, 0.8F, 0.85F);
        lerp(this.cloudTop, 0.85F, 0.88F, 1.0F, this.cloudFlash * 0.6F);
        lerp(this.cloudBottom, 0.85F, 0.88F, 1.0F, this.cloudFlash * 0.7F);
        this.cloudAlpha = 0.8F + this.rain * 0.12F;
        // Over a town, the clouds are lit from below by its light, their undersides most.
        float town = this.pollution.zenithGlow();
        float[] glow = this.pollution.glow;
        for (int k = 0; k < 3; k++) {
            this.cloudBottom[k] = Math.min(this.cloudBottom[k] + glow[k] * town * 1.6F, 1.0F);
            this.cloudTop[k] = Math.min(this.cloudTop[k] + glow[k] * town * 0.8F, 1.0F);
        }

        // And lose the blue of the night.
        float warmth = this.pollution.strength * this.night * 0.6F;
        float topLum = luminance(this.cloudTop);
        float bottomLum = luminance(this.cloudBottom);
        lerp(this.cloudTop, topLum * 1.15F, topLum * 0.98F, topLum * 0.82F, warmth);
        lerp(this.cloudBottom, bottomLum * 1.15F, bottomLum * 0.98F, bottomLum * 0.82F, warmth);

        float dim = dc * 0.85F + 0.15F;
        float dark = 1.0F - this.thunder * 0.4F;
        set(this.stormTop, 0.42F * dim * dark, 0.43F * dim * dark, 0.47F * dim * dark);
        set(this.stormBottom, 0.24F * dim * dark, 0.25F * dim * dark, 0.28F * dim * dark);
        for (int k = 0; k < 3; k++) {
            this.stormBottom[k] = Math.min(this.stormBottom[k] + glow[k] * town * 1.6F, 1.0F);
            this.stormTop[k] = Math.min(this.stormTop[k] + glow[k] * town * 0.8F, 1.0F);
        }

        lerp(this.stormTop, 0.8F, 0.82F, 0.95F, this.cloudFlash * 0.7F);
        lerp(this.stormBottom, 0.75F, 0.78F, 0.92F, this.cloudFlash * 0.8F);
        this.stormAlpha = this.rain * 0.9F;
    }

    private void prepareSkyLight() {
        float h = this.sunHeight;
        set(this.skyLight, 1.0F, 1.0F, 1.0F);
        float golden = smooth(0.6F, 0.1F, h) * smooth(-0.1F, 0.05F, h);
        lerp(this.skyLight, 1.0F, 0.88F, 0.72F, golden * 0.8F);
        lerp(this.skyLight, 1.0F, 0.68F, 0.5F, this.twilight * (1.0F - this.night) * 0.75F);
        lerp(this.skyLight, 0.58F, 0.7F, 1.25F, this.night);
        float lum = luminance(this.skyLight);
        lerp(this.skyLight, lum * 0.92F, lum * 0.96F, lum * 1.05F, this.rain * 0.6F);
        // A town's light, thrown back down by the air and the clouds, warms the night.
        float town = this.pollution.strength * this.night;
        lum = luminance(this.skyLight);
        lerp(this.skyLight, lum * 1.2F, lum * 0.95F, lum * 0.7F, town * 0.6F);
        float flash = Math.max(this.boltFlash, this.cloudFlash * 0.3F);
        lerp(this.skyLight, 0.88F, 0.92F, 1.15F, flash);
        float clear = (1.0F - this.rain * WEATHER_DARKEN) * (1.0F - this.thunder * WEATHER_DARKEN);
        float nightDarken = 11.0F + (0.5F - this.moonLight) * 2.4F;
        // And lightens it: by up to two and a half levels under a city centre's sky, more when clouds throw it back.
        nightDarken -= 2.5F * (float)Math.pow(this.pollution.strength, 1.3) * (1.0F + this.rain * 0.4F);
        this.skyDarken = (1.0F - this.daylight * clear) * nightDarken * (1.0F - flash * 0.85F);
    }

    /** Greys and darkens a colour for rain and thunder, as b1.7.3 does to its sky (by how much for each). */
    private void weather(float[] c, float rainWeight, float thunderWeight) {
        if (this.rain > 0.0F) {
            float mid = luminance(c) * 0.6F;
            float w = this.rain * rainWeight;
            c[0] = mix(c[0], mid, w);
            c[1] = mix(c[1], mid, w);
            c[2] = mix(c[2], mid, w);
        }

        if (this.thunder > 0.0F) {
            float mid = luminance(c) * 0.2F;
            float w = this.thunder * thunderWeight;
            c[0] = mix(c[0], mid, w);
            c[1] = mix(c[1], mid, w);
            c[2] = mix(c[2], mid, w);
        }
    }

    /**
     * The colour of the sky in a direction (a unit vector): from the horizon up to the zenith, the sunset glow along
     * the horizon on the sun's side and a pink band opposite it, haze around the sun and the moon, and the glow of
     * towns ({@link LightPollution}).
     */
    public void skyColor(float dx, float dy, float dz, float[] out) {
        float r;
        float g;
        float b;
        if (dy >= 0.0F) {
            float t = (float)Math.sqrt(dy);
            r = mix(this.horizon[0], this.zenith[0], t);
            g = mix(this.horizon[1], this.zenith[1], t);
            b = mix(this.horizon[2], this.zenith[2], t);
        } else {
            float t = smooth(0.0F, -0.3F, dy);
            r = mix(this.horizon[0], this.horizon[0] * 0.35F + this.zenith[0] * 0.1F, t);
            g = mix(this.horizon[1], this.horizon[1] * 0.35F + this.zenith[1] * 0.1F, t);
            b = mix(this.horizon[2], this.horizon[2] * 0.35F + this.zenith[2] * 0.1F, t);
        }

        if (this.glowStrength > 0.0F) {
            float hl = Mth.sqrt(dx * dx + dz * dz);
            float sl = Mth.sqrt(this.sunX * this.sunX + this.sunZ * this.sunZ);
            float toward = hl > 1.0E-4F && sl > 1.0E-4F ? (dx * this.sunX + dz * this.sunZ) / (hl * sl) : 0.0F;
            float side = (toward + 1.0F) * 0.5F;
            float band = dy >= 0.0F ? (float)Math.exp(-dy * 4.5F) : (float)Math.exp(dy * 10.0F);
            float w = Math.min(this.glowStrength * side * side * side * band, 0.9F);
            r = mix(r, this.glow[0], w);
            g = mix(g, this.glow[1], w);
            b = mix(b, this.glow[2], w);
            float away = (1.0F - toward) * 0.5F;
            float venus = this.glowStrength * away * away * (float)Math.exp(-Math.abs(dy - 0.1F) * 10.0F) * 0.3F;
            r = mix(r, 0.75F * Math.max(this.daylight, 0.3F), venus);
            g = mix(g, 0.52F * Math.max(this.daylight, 0.3F), venus);
            b = mix(b, 0.64F * Math.max(this.daylight, 0.3F), venus);
        }

        float toSun = dx * this.sunX + dy * this.sunY + dz * this.sunZ;
        if (toSun > 0.0F && this.haloStrength > 0.0F) {
            // Only a broad brightening here: the bright haze close around the sun is drawn as a glow with it.
            float t2 = toSun * toSun;
            float hz = (t2 * t2 * 0.1F + t2 * 0.05F) * this.haloStrength;
            r += this.halo[0] * hz;
            g += this.halo[1] * hz;
            b += this.halo[2] * hz;
        } else if (toSun < 0.0F && this.night > 0.0F) {
            float t2 = toSun * toSun;
            float hz = t2 * t2 * t2 * t2 * this.night * this.moonLight * (1.0F - this.rain);
            r += 0.05F * hz;
            g += 0.07F * hz;
            b += 0.11F * hz;
        }

        float town = this.pollution.glowAlong(dx, dy, dz);
        r += this.pollution.glow[0] * town;
        g += this.pollution.glow[1] * town;
        b += this.pollution.glow[2] * town;
        out[0] = Math.min(r, 1.0F);
        out[1] = Math.min(g, 1.0F);
        out[2] = Math.min(b, 1.0F);
    }

    /**
     * The fog's colour looking along a direction: the sky just above the horizon that way, tinted by the biome, paled
     * by mist and by falling snow, and darkened as the camera goes where the sky cannot reach.
     */
    public void fogColor(float dx, float dy, float dz, WorldLight light, float[] out) {
        float hl = Mth.sqrt(dx * dx + dz * dz);
        float ey = clamp(dy * 0.3F) * 0.15F + 0.03F;
        if (hl < 1.0E-4F) {
            dx = 1.0F;
            dz = 0.0F;
            hl = 1.0F;
        }

        float s = Mth.sqrt(1.0F - ey * ey) / hl;
        this.skyColor(dx * s, ey, dz * s, out);
        float w = this.tintWeight;
        out[0] *= 1.0F - w + w * this.tintR;
        out[1] *= 1.0F - w + w * this.tintG;
        out[2] *= 1.0F - w + w * this.tintB;
        if (this.mist > 0.0F) {
            float bright = this.daylight * 0.85F + 0.15F;
            float mw = this.mist * 0.6F;
            out[0] = mix(out[0], mix(this.horizon[0], 0.86F * bright, 0.7F), mw);
            out[1] = mix(out[1], mix(this.horizon[1], 0.88F * bright, 0.7F), mw);
            out[2] = mix(out[2], mix(this.horizon[2], 0.92F * bright, 0.7F), mw);
        }

        Mob camera = this.mc.cameraTargetPlayer;
        Level level = this.mc.level;
        if (this.rain > 0.0F && this.biomeAt(level, camera).isSnowCovered()) {
            float bright = this.daylight * 0.8F + 0.2F;
            lerp(out, 0.84F * bright, 0.87F * bright, 0.94F * bright, this.rain * 0.45F);
        }

        // Where the sky cannot reach, the fog takes the colour of the light there, much darker.
        float open = this.cameraSky / 15.0F;
        if (open < 1.0F) {
            float[] cave = light.colorAt(0.0F, this.cameraBlock);
            float closed = 1.0F - open * open;
            out[0] = mix(out[0], cave[0] * 0.45F, closed);
            out[1] = mix(out[1], cave[1] * 0.45F, closed);
            out[2] = mix(out[2], cave[2] * 0.45F, closed);
        }
    }

    /** How much the fog closes in, 0 to about 0.8: with rain, thunder and mist. */
    public float getFogClosing() {
        return Math.min(this.rain * 0.35F + this.thunder * 0.15F + this.mist * 0.6F, 0.8F);
    }

    /** The colour of water or lava seen from inside it: water by the light where the camera is, lava by its own glow. */
    public void liquidColor(Material material, WorldLight worldLight, float[] out) {
        if (material == Material.lava) {
            set(out, 0.62F, 0.16F, 0.02F);
        } else {
            float[] light = worldLight.colorAt(this.cameraSky, this.cameraBlock);
            float lum = Math.min(luminance(light) * 1.2F + 0.08F, 1.0F);
            set(out, 0.04F * lum, 0.2F * lum, 0.34F * lum);
            // Torchlight under water warms the murk a little.
            out[0] += (light[0] - light[2]) * 0.05F;
        }
    }

    /**
     * Hands the shaders the sky and the fog for the frame about to be drawn (see {@code shaders/include/frame.glsl}):
     * the colours {@link #skyColor} and {@link #fogColor} are made of, so the shaders work out the same colours for
     * every pixel, and the haze, the ground mist and the sunlight in them.
     */
    public void writeFrame(FrameUniforms frame, WorldLight light) {
        frame.set(FrameUniforms.ZENITH, this.zenith, this.daylight);
        frame.set(FrameUniforms.HORIZON, this.horizon, this.night * this.moonLight * (1.0F - this.rain));
        frame.set(FrameUniforms.GLOW, this.glow, this.glowStrength);
        frame.set(FrameUniforms.HALO, this.halo, this.haloStrength);
        frame.set(FrameUniforms.SUN_DIR, this.sunX, this.sunY, this.sunZ, this.sunHeight);
        float w = this.tintWeight;
        frame.set(FrameUniforms.FOG_TINT, 1.0F - w + w * this.tintR, 1.0F - w + w * this.tintG, 1.0F - w + w * this.tintB, 0.0F);
        float bright = this.daylight * 0.85F + 0.15F;
        frame.set(
            FrameUniforms.MIST,
            mix(this.horizon[0], 0.86F * bright, 0.7F),
            mix(this.horizon[1], 0.88F * bright, 0.7F),
            mix(this.horizon[2], 0.92F * bright, 0.7F),
            this.mist * 0.6F
        );
        Mob camera = this.mc.cameraTargetPlayer;
        boolean snowing = this.rain > 0.0F && this.biomeAt(this.mc.level, camera).isSnowCovered();
        float snowBright = this.daylight * 0.8F + 0.2F;
        frame.set(FrameUniforms.SNOW, 0.84F * snowBright, 0.87F * snowBright, 0.94F * snowBright, snowing ? this.rain * 0.45F : 0.0F);
        float open = this.cameraSky / 15.0F;
        float[] cave = light.colorAt(0.0F, this.cameraBlock);
        frame.set(FrameUniforms.CAVE, cave[0] * 0.45F, cave[1] * 0.45F, cave[2] * 0.45F, open < 1.0F ? 1.0F - open * open : 0.0F);
        // Clear air hazes the far distance a little, rain more; morning mist lies in the low ground; and haze between
        // the camera and the sun lights up with it.
        float haze = (0.0007F + this.rain * 0.0035F + this.mist * 0.002F) * (0.35F + 0.65F * this.daylight);
        float groundMist = this.mist * 0.045F;
        float scatter = this.haloStrength * (1.0F - this.rain) * 0.55F;
        frame.set(FrameUniforms.HAZE, haze, groundMist, 68.0F, scatter);
        frame.set(FrameUniforms.SCATTER, this.halo, 0.0F);
        this.pollution.writeFrame(frame);
    }

    /** The Nether's fog, glowing slowly between deep red and orange. */
    public void netherFogColor(float[] out) {
        float pulse = 0.5F + 0.5F * Mth.sin(this.time * 0.021F) * Mth.sin(this.time * 0.0067F + 1.0F);
        set(out, mix(0.2F, 0.3F, pulse), mix(0.035F, 0.09F, pulse), mix(0.03F, 0.035F, pulse));
    }

    static float luminance(float[] c) {
        return c[0] * 0.3F + c[1] * 0.59F + c[2] * 0.11F;
    }

    static float clamp(float v) {
        return v < 0.0F ? 0.0F : (v > 1.0F ? 1.0F : v);
    }

    static float mix(float a, float b, float t) {
        return a + (b - a) * t;
    }

    /** Smoothly 0 at {@code edge0} to 1 at {@code edge1}; the edges may run either way. */
    static float smooth(float edge0, float edge1, float v) {
        float t = clamp((v - edge0) / (edge1 - edge0));
        return t * t * (3.0F - 2.0F * t);
    }

    static void set(float[] c, float r, float g, float b) {
        c[0] = r;
        c[1] = g;
        c[2] = b;
    }

    static void lerp(float[] c, float r, float g, float b, float t) {
        c[0] = mix(c[0], r, t);
        c[1] = mix(c[1], g, t);
        c[2] = mix(c[2], b, t);
    }

    /** A meteor crossing part of the night sky, in directions fixed to the world (it does not turn with the stars). */
    public static class ShootingStar {
        public final float x;
        public final float y;
        public final float z;
        public final float dx;
        public final float dy;
        public final float dz;
        public final float brightness;
        public final int life;
        public int age;

        ShootingStar(Random random) {
            float azimuth = random.nextFloat() * (float) Math.PI * 2.0F;
            float elevation = 0.45F + random.nextFloat() * 0.75F;
            float ce = Mth.cos(elevation);
            this.x = Mth.cos(azimuth) * ce;
            this.y = Mth.sin(elevation);
            this.z = Mth.sin(azimuth) * ce;
            // Its path: across the sky, mostly downwards.
            float tx = -this.z;
            float tz = this.x;
            float side = random.nextBoolean() ? 1.0F : -1.0F;
            float down = 0.4F + random.nextFloat() * 0.5F;
            float vx = tx * side - this.x * this.y * down;
            float vy = -down * ce;
            float vz = tz * side - this.z * this.y * down;
            float len = Mth.sqrt(vx * vx + vy * vy + vz * vz);
            float speed = 0.012F + random.nextFloat() * 0.012F;
            this.dx = vx / len * speed;
            this.dy = vy / len * speed;
            this.dz = vz / len * speed;
            this.brightness = 0.6F + random.nextFloat() * 0.4F;
            this.life = 14 + random.nextInt(12);
        }
    }
}
