package net.minecraft.client.renderer;

import util.Mth;

/**
 * The wind in the open two metres up: the weather's mean wind (see Atmosphere: half a metre a second in fair weather, a
 * light breeze of two in the rain, a fresh one of four and a half in a storm, blowing within about 50 degrees of east)
 * with gusts and lulls in it, the gusts up to twice it. The gusts are a pattern of stronger and weaker air, tens of
 * blocks across, carried along with the wind as it blows, so that a gust sweeps through a wood and on rather than
 * everywhere at once; with the up and down draughts in them. The snow and the rain take their drift from here;
 * particles and falling leaves from the wind as the ground and the blocks round them leave it (LocalWind).
 */
public final class Wind {
    /** How fast the air moves at the weather's full strength of 1 (a storm), in blocks a tick: about 4.4 metres a second. */
    public static final float SPEED = 0.22F;
    private static final double TAU = Math.PI * 2.0;
    /**
     * The gusts: waves over the ground, each its wave numbers along x and z (radians a block), its phase and its weight.
     * The longest are some 50 blocks from crest to crest, and lie across the wind more than along it.
     */
    private static final double[][] GUSTS = {
        {TAU / 53.0, TAU / 170.0, 0.0, 0.45},
        {-TAU / 140.0, TAU / 41.0, 1.3, 0.3},
        {TAU / 23.0, -TAU / 31.0, 4.1, 0.2},
        {TAU / 13.0, TAU / 19.0, 2.6, 0.12}
    };
    /** The up and down draughts, smaller, in the same way. */
    private static final double[][] DRAUGHTS = {
        {TAU / 17.0, TAU / 29.0, 0.7, 0.6},
        {-TAU / 11.0, TAU / 23.0, 3.3, 0.4}
    };

    private float strength;
    private float dirX = 1.0F;
    private float dirZ;
    /** How far the air has moved since the world was loaded, in blocks: the gusts are carried along with it. */
    private double airX;
    private double airZ;
    private double oAirX;
    private double oAirZ;

    /** Moves the air on by a tick of the weather's wind: strength 0.12 (calm) to 1 (a storm), angle in radians from +x. */
    void tick(float strength, float angle) {
        this.strength = strength;
        this.dirX = Mth.cos(angle);
        this.dirZ = Mth.sin(angle);
        this.oAirX = this.airX;
        this.oAirZ = this.airZ;
        this.airX += this.dirX * strength * SPEED;
        this.airZ += this.dirZ * strength * SPEED;
    }

    /** The weather's wind: 0.12 (calm) to 1 (a storm). */
    public float strength() {
        return this.strength;
    }

    /** The way the wind blows, a unit vector: x. */
    public float dirX() {
        return this.dirX;
    }

    /** The way the wind blows, a unit vector: z. */
    public float dirZ() {
        return this.dirZ;
    }

    /** The share by which the gusts take the wind above its mean and the lulls below it: more in a storm. */
    private float gustiness() {
        return 0.3F + 0.35F * Math.max(0.0F, Math.min((this.strength - 0.12F) / 0.88F, 1.0F));
    }

    /**
     * How strongly the wind blows at x, z against its mean: from a fifth of it in a lull to twice it in a strong gust.
     * a: how far into the tick, for what is drawn each frame.
     */
    public float gustAt(double x, double z, float a) {
        double px = x - (this.oAirX + (this.airX - this.oAirX) * a);
        double pz = z - (this.oAirZ + (this.airZ - this.oAirZ) * a);
        double g = 0.0;
        for (double[] w : GUSTS) {
            g += w[3] * Math.sin(px * w[0] + pz * w[1] + w[2]);
        }

        return (float)Math.max(0.2, 1.0 + this.gustiness() * g * 1.6);
    }

    /**
     * The wind at x, y, z in blocks a tick, into out (x, y, z): the mean wind, gusting, and the draughts in the gusts,
     * up and down at up to a sixth of its speed.
     */
    public void velocityAt(double x, double y, double z, float[] out) {
        float speed = this.strength * SPEED * this.gustAt(x, z, 1.0F);
        double px = x - this.airX;
        double pz = z - this.airZ;
        double d = 0.0;
        for (double[] w : DRAUGHTS) {
            d += w[3] * Math.sin(px * w[0] + pz * w[1] + y * 0.3 + w[2]);
        }

        out[0] = this.dirX * speed;
        out[1] = (float)(d * speed / 6.0);
        out[2] = this.dirZ * speed;
    }
}
