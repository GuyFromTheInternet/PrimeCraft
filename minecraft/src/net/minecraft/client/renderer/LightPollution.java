package net.minecraft.client.renderer;

import net.minecraft.client.renderer.gpu.FrameUniforms;
import util.Mth;

/**
 * The glow of towns and cities over the night sky, as much of it as the Light Pollution option asks for, on the Bortle
 * scale: class 1 is the darkest sky on Earth (the sky as the game always had it), class 9 the middle of a big city. For
 * each class the measured brightness of the sky overhead (as a sky quality meter reads it, in magnitudes a square second
 * of arc) and the faintest star the eye finds there are taken from Bortle's descriptions (Sky &amp; Telescope, 2001, as
 * summed up by Wikipedia's "Bortle scale"); the rest follows from those:
 *
 * <ul>
 * <li>The sky's own glow: how much brighter than the darkest sky it is ({@link #excess}), drawn warm (sodium and LED
 * light thrown back by the air), and brighter towards the horizon, most of all where the light of a town lies beyond
 * it: domes of light in a few directions under a darkish sky, the whole horizon aglow under a bright one.</li>
 * <li>The stars: those fainter than the eye can find against it fade out ({@link #limit}), sooner low down where the
 * glow is brightest.</li>
 * <li>The Milky Way, the deep sky's galaxies, clusters and nebulae and the zodiacal light: each part of them fades as
 * its light sinks below a share of the glow behind it, so their faint outer parts go first and only the brightest
 * cores are left in a town.</li>
 * <li>The clouds, lit from below by the town, and the world at night, a little brighter and warmer.</li>
 * </ul>
 *
 * The shaders work out the same from what {@link #writeFrame} hands them ({@code shaders/include/pollution.glsl}).
 * A change of the option is eased in over half a second or so, never snapped.
 */
public final class LightPollution {
    /** The brightness of the sky overhead, class by class, in magnitudes a square second of arc. */
    private static final float[] SKY = new float[]{21.95F, 21.75F, 21.45F, 21.05F, 20.0F, 19.0F, 18.3F, 17.7F, 17.0F};
    /**
     * The faintest star that still shows, overhead: the eye's limit for each class, a third of a magnitude fainter, it
     * being where the star has half faded. Class 1 lets every star of the catalogue be.
     */
    private static final float[] LIMIT = new float[]{9.5F, 7.6F, 7.1F, 6.7F, 6.1F, 5.6F, 5.1F, 4.6F, 4.1F};
    /** How much brighter the glow is at the horizon than overhead, in the mean round it. */
    private static final float[] HORIZON = new float[]{0.0F, 6.0F, 12.0F, 12.0F, 9.0F, 6.0F, 4.0F, 3.0F, 2.2F};
    /** How much of that comes in domes over towns in a few directions, rather than all round. */
    private static final float[] DOMES = new float[]{0.0F, 0.9F, 0.85F, 0.7F, 0.5F, 0.35F, 0.22F, 0.14F, 0.1F};
    /** The darkest sky's brightness as the screen shows it, which the glow is reckoned against. */
    static final float NIGHT_SKY = 0.016F;
    /** The domes: the way each lies (radians round from +x towards +z), how wide it is (radians), and how bright. */
    static final float[] DOME_WAYS = new float[]{3.58F, 1.4F, 5.58F};
    static final float[] DOME_WIDTHS = new float[]{0.45F, 0.32F, 0.28F};
    static final float[] DOME_STRENGTHS = new float[]{1.6F, 0.9F, 0.5F};
    /** The glow between the domes, and what makes the domes' mean round the horizon 1. */
    static final float DOME_FLOOR = 0.35F;
    static final float DOME_SCALE = 1.0F / (DOME_FLOOR + (1.6F * 0.45F + 0.9F * 0.32F + 0.5F * 0.28F) * 0.2820948F);

    private float bortle = 1.0F;
    private float oBortle = 1.0F;
    /** For the frame: how much brighter than the darkest sky the sky overhead is, 0 for none (linear). */
    public float excess;
    /** For the frame: the magnitude of the faintest star that shows overhead, as LIMIT. */
    public float limit = LIMIT[0];
    /** For the frame: as HORIZON and DOMES. */
    public float horizon;
    public float domes;
    /** For the frame: the glow's colour times how much of it shows (none by day), on the screen's scale. */
    public final float[] glow = new float[3];
    /** For the frame: 0 (none) to 1 (class 9), as a rough measure for what follows it loosely. */
    public float strength;

    /** Eases towards the option's class, a tick at a time. */
    public void tick(int target) {
        this.oBortle = this.bortle;
        this.bortle += (target - this.bortle) * 0.25F;
        if (Math.abs(target - this.bortle) < 0.002F) {
            this.bortle = target;
        }
    }

    /** Goes straight to the option's class. */
    public void settle(int target) {
        this.bortle = this.oBortle = target;
    }

    /** Works out the glow for the frame: a is the part of the tick gone, night how dark it is (0 by day), rain the rain. */
    public void prepare(float a, float night, float rain) {
        float b = Math.max(1.0F, Math.min(9.0F, this.oBortle + (this.bortle - this.oBortle) * a)) - 1.0F;
        int i = Math.min((int)b, 7);
        float f = b - i;
        float sky = SKY[i] + (SKY[i + 1] - SKY[i]) * f;
        this.excess = (float)Math.pow(10.0, -0.4 * (sky - SKY[0])) - 1.0F;
        this.limit = LIMIT[i] + (LIMIT[i + 1] - LIMIT[i]) * f;
        this.horizon = HORIZON[i] + (HORIZON[i + 1] - HORIZON[i]) * f;
        this.domes = DOMES[i] + (DOMES[i + 1] - DOMES[i]) * f;
        this.strength = b / 8.0F;
        // Distant towns' light is the orange of sodium lamps; a city's own is a little whiter, with its LEDs. Clouds
        // throw it back down, so an overcast sky over a town glows far brighter than a clear one.
        float shows = night * night * (1.0F + 0.6F * rain) * NIGHT_SKY;
        float white = this.strength;
        this.glow[0] = Atmosphere.mix(1.4F, 1.3F, white) * shows;
        this.glow[1] = Atmosphere.mix(0.88F, 0.95F, white) * shows;
        this.glow[2] = Atmosphere.mix(0.45F, 0.65F, white) * shows;
    }

    /**
     * How much brighter than overhead the glow is along a direction (a unit vector): more towards the horizon, most where
     * a dome of a town's light rises over it, and the same below the horizon as at it. As pollutionProfile in
     * pollution.glsl.
     */
    public float profile(float dx, float dy, float dz) {
        if (this.horizon <= 0.0F) {
            return 1.0F;
        }

        float way = (float)Math.atan2(dz, dx);
        float dome = DOME_FLOOR;
        for (int k = 0; k < DOME_WAYS.length; k++) {
            float d = (float)(Math.IEEEremainder(way - DOME_WAYS[k], Math.PI * 2.0));
            float t = d / DOME_WIDTHS[k];
            dome += DOME_STRENGTHS[k] * (float)Math.exp(-t * t);
        }

        float k = Atmosphere.mix(1.0F, dome * DOME_SCALE, this.domes);
        float elevation = (float)Math.toDegrees(Math.asin(Math.max(0.0F, Math.min(1.0F, dy))));
        return 1.0F + this.horizon * k * (float)Math.exp(-elevation / (5.0F + 6.0F * k));
    }

    /**
     * How much of {@link #glow} there is along a direction, as pollutionGlow in pollution.glsl. On the screen's scale the
     * glow grows as the square root of the light: a sky a hundred times brighter looks about ten times as bright.
     */
    public float glowAlong(float dx, float dy, float dz) {
        return this.excess <= 0.0F ? 0.0F : Mth.sqrt(1.0F + this.excess * this.profile(dx, dy, dz)) - 1.0F;
    }

    /** Hands the shaders what they need to work out the same (see {@code shaders/include/frame.glsl}). */
    public void writeFrame(FrameUniforms frame) {
        frame.set(FrameUniforms.POLLUTION, this.excess, this.limit, this.horizon, this.domes);
        frame.set(FrameUniforms.POLLUTION_GLOW, this.glow, this.strength);
    }

    /** The glow overhead on the screen's scale, for the clouds and the light on the world. */
    public float zenithGlow() {
        return Mth.sqrt(1.0F + this.excess) - 1.0F;
    }
}
