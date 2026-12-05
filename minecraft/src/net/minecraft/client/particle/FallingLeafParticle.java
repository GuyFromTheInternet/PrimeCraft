package net.minecraft.client.particle;

import net.minecraft.client.renderer.Tesselator;
import net.minecraft.world.level.FoliageColor;
import net.minecraft.world.level.Level;
import net.minecraft.world.level.material.Material;
import net.minecraft.world.level.tile.LiquidTile;
import net.minecraft.world.level.tile.Tile;
import net.minecraft.world.phys.AABB;
import util.Mth;

/**
 * A leaf come loose from a tree (LeafTile.animateTick). It falls as a leaf does, slowly, rocking from side to side and
 * gliding a little one way and then the other as it goes, turning slowly; and it goes with the wind, and quickly, for a
 * leaf is all surface and hardly any weight: off sideways in a breeze, flying and tumbling over and over in a gale, lifted by
 * the up draughts in its gusts. It is drawn as a flat little leaf turned about in the air, not as a picture facing the
 * camera. Where it comes down it lies flat, on the ground, or afloat on water and carried along by the stream, and
 * after a while it fades away. Blown against a fence or a hedge it is held there while the wind presses it on, and
 * slides down as it lets go (Particle#moveTouching); lying, the wind near the ground hardly moves it.
 */
public class FallingLeafParticle extends Particle {
    /** How fast a leaf falls through still air, in blocks a tick, a metre a second: gliding as it rocks holds it up. */
    private static final float FALL = 0.05F;
    /**
     * What a leaf weighs for its area, in kilograms a square metre: a fresh green leaf's (see Particle#flakeOf). The air
     * drags it sideways by that (Particle#drift): falling at its pace through still air, it makes up about a sixth of the
     * difference between its speed and the wind's in a tick, and with a gust rushing past it far more.
     */
    private static final float WEIGHT = 0.16F;
    /** The share of the difference between its fall and its pace through the air that a leaf makes up in a tick. */
    private static final float CATCH_UP = 0.12F;
    /** The game's gravity on what falls, in blocks a tick each tick: what presses a leaf on the ground it lies on. */
    private static final float GRAVITY = 0.04F;
    /**
     * How hard water rubs on the underside of a leaf afloat on it, against how hard the air drags on a leaf face on: the
     * skin friction of water along a smooth flat face, a two-hundredth. Water being over eight hundred times as dense as
     * air, it holds the leaf to the stream about five times as hard as the wind on its edge pushes it.
     */
    private static final float WATER_RUB = 0.005F;
    /**
     * How fast a stream carries what floats in it, against how hard it pushes it in a tick (Level#checkAndHandleWater): the
     * game's things come to ten times that push, the water holding them back by a tenth a tick.
     */
    private static final float STREAM = 10.0F;
    /** How hard a leaf glides as it rocks, along the way it points, in blocks a tick each tick. */
    private static final float GLIDE = 0.012F;
    /** How far over a leaf tips as it rocks, in radians. */
    private static final float ROCK_TIP = 0.6F;

    /** Half the leaf's width, in blocks. */
    private final float half;
    /** The way the leaf's length points, round the vertical, in radians; and how fast it turns. */
    private float heading;
    private float oHeading;
    private float turn;
    /** How far through its rocking from side to side the leaf is, in radians; and how fast it rocks. */
    private float rock;
    private final float rockRate;
    /** How far the leaf is tipped over about its width, rocking and tumbling, in radians. */
    private float tip;
    private float oTip;
    /** How far it has tumbled over and over in the wind, in radians; and how fast it tumbles, one way or the other. */
    private float tumble;
    private float tumbleRate;
    private final float tumbleWay;
    /** Whether it has come down: lying on the ground, or afloat on water. */
    private boolean landed;
    private boolean afloat;
    /** How many more ticks it lies where it came down before it fades away. */
    private int rest;

    /** A leaf come loose from the leaves just above x, y, z: tinted as they are. */
    public FallingLeafParticle(Level level, double x, double y, double z) {
        super(level, x, y, z, 0.0, 0.0, 0.0);
        this.setSize(0.05F, 0.02F);
        this.heightOffset = this.bbHeight / 2.0F;
        this.setPos(x, y, z);
        this.xo = x;
        this.yo = y;
        this.zo = z;
        int bx = Mth.floor(x);
        int by = Mth.floor(y) + 1;
        int bz = Mth.floor(z);
        int kind = 0;
        int color = FoliageColor.getDefaultColor();
        if (level.getTile(bx, by, bz) == Tile.leaves.id) {
            kind = level.getData(bx, by, bz) & 3;
            color = Tile.leaves.getColor(level, bx, by, bz);
        }

        float bright = 0.85F + this.random.nextFloat() * 0.2F;
        this.rCol = (color >> 16 & 0xFF) / 255.0F * bright;
        this.gCol = (color >> 8 & 0xFF) / 255.0F * bright;
        this.bCol = (color & 0xFF) / 255.0F * bright;
        if (kind == 1) {
            // A sprig of the spruce's needles.
            this.sprite = ParticleSprites.LEAF[3];
            this.half = 0.065F + this.random.nextFloat() * 0.015F;
        } else if (kind == 2) {
            // The birch's rounder leaves.
            this.sprite = ParticleSprites.LEAF[this.random.nextInt(3) == 0 ? 0 : 2];
            this.half = 0.085F + this.random.nextFloat() * 0.025F;
        } else {
            this.sprite = ParticleSprites.LEAF[this.random.nextInt(2)];
            this.half = 0.09F + this.random.nextFloat() * 0.03F;
        }

        this.xd = (this.random.nextFloat() - 0.5F) * 0.02F;
        this.yd = -0.01F;
        this.zd = (this.random.nextFloat() - 0.5F) * 0.02F;
        this.oHeading = this.heading = this.random.nextFloat() * (float) Math.PI * 2.0F;
        this.turn = (0.02F + this.random.nextFloat() * 0.06F) * (this.random.nextBoolean() ? 1.0F : -1.0F);
        this.rock = this.random.nextFloat() * (float) Math.PI * 2.0F;
        this.rockRate = 0.18F + this.random.nextFloat() * 0.12F;
        this.tumbleWay = this.random.nextBoolean() ? 1.0F : -1.0F;
        this.lifetime = 400 + this.random.nextInt(400);
        this.soft = true;
        this.flakeOf(WEIGHT, this.half * 2.0F);
        this.endTicks = 30;
    }

    /**
     * Feels the air where the leaf is, before its tick (see {@link Particle#drift}): the wind as the ground and the blocks
     * round it leave it (LocalWind). Its tick takes the air's drag on it itself, as it flies, lies or floats.
     */
    void drift(LocalWind air) {
        this.submerged = isUnderWater(this.level, this.x, this.y, this.z);
        this.feelAir(air);
    }

    public void tick() {
        this.xo = this.x;
        this.yo = this.y;
        this.zo = this.z;
        this.oHeading = this.heading;
        this.oTip = this.tip;
        if (this.age++ >= this.lifetime) {
            // Blown about for long enough, far off by now: it fades where it is.
            this.remove();
        }

        if (this.level.getMaterial(Mth.floor(this.x), Mth.floor(this.y), Mth.floor(this.z)) == Material.lava) {
            this.endTicks = Math.min(this.endTicks, 4);
            this.remove();
        }

        if (this.afloat) {
            this.floatOn();
        } else if (this.landed) {
            this.lie();
        } else {
            this.fly();
        }

        if (this.landed && !this.isEnding() && --this.rest <= 0) {
            this.remove();
        }
    }

    /**
     * Falls, rocking and gliding, on the air: tumbling over and over in a strong wind. Pressed against the side of a
     * block, it lies flat to it, held there as long as the wind presses it on (Particle#moveTouching).
     */
    private void fly() {
        float wind = Mth.sqrt(this.airX * this.airX + this.airZ * this.airZ);
        int side = this.side();
        if (side != 0) {
            this.lean(side == 1 ? 0.0F : (float) Math.PI * 0.5F);
        } else {
            // Tumbles in a wind, faster the harder it blows; in still air it only rocks.
            float tumbling = Math.max(0.0F, wind - 0.05F) * 6.0F * this.tumbleWay;
            this.tumbleRate += (tumbling - this.tumbleRate) * 0.1F;
            this.tumble += this.tumbleRate;
            float rocking = 1.0F / (1.0F + Math.abs(this.tumbleRate) * 4.0F);
            this.rock += this.rockRate;
            float glide = Mth.cos(this.rock) * GLIDE * rocking;
            this.heading += this.turn * (1.0F + wind * 6.0F);
            this.tip = Mth.sin(this.rock) * ROCK_TIP * rocking + this.tumble;
            this.xd += Mth.cos(this.heading) * glide;
            this.zd += Mth.sin(this.heading) * glide;
        }

        // Dragged sideways by the air going past it, for its weight (Particle#drift); its fall it keeps to its own pace.
        float share = this.dragShare(1.0F);
        this.xd += (this.airX - this.xd) * share;
        this.yd += (this.airY - FALL - this.yd) * CATCH_UP;
        this.zd += (this.airZ - this.zd) * share;
        // Against a block, it presses on it and is held there by friction as hard as it presses (Particle#moveTouching).
        this.moveTouching();
        if (this.onWater()) {
            this.afloat = true;
            this.landed = true;
            this.rest = 100 + this.random.nextInt(200);
        } else if (this.lying()) {
            this.landed = true;
            this.rest = 60 + this.random.nextInt(120);
        }
    }

    /**
     * Lies flat where it came down. It shows the wind only its curled edge, and the air going over it lifts it about as hard
     * as it pushes it along (Particle#drift); its weight presses it on the ground, which holds it by friction
     * (Particle#moveTouching). So it stays where it lies unless the wind near the ground pushes it harder than that, which
     * for a fresh leaf takes a gale; off an edge, it falls again.
     */
    private void lie() {
        this.settle(0.7F);
        float share = this.dragShare(FLAT_EDGE);
        double ux = this.airX - this.xd;
        double uz = this.airZ - this.zd;
        this.xd += ux * share;
        this.yd += (this.airY - this.yd) * share + Math.sqrt(ux * ux + uz * uz) * share;
        this.zd += uz * share;
        this.yd -= GRAVITY;
        this.moveTouching();
        if (!this.lying()) {
            this.landed = false;
        }
    }

    /**
     * Floats at the water's surface, turning slowly. The water rubs on its underside, which holds it to the stream; the
     * wind drags on its curled edge, which pushes it across the water a little, a few hundredths of the wind's speed.
     */
    private void floatOn() {
        this.settle(0.92F);
        int bx = Mth.floor(this.x);
        int by = Mth.floor(this.y);
        int bz = Mth.floor(this.z);
        double surface;
        if (this.level.getMaterial(bx, by, bz) == Material.water) {
            surface = this.level.getMaterial(bx, by + 1, bz) == Material.water ? by + 1.0 : by + 1 - LiquidTile.getHeight(this.level.getData(bx, by, bz));
        } else if (this.level.getMaterial(bx, by - 1, bz) == Material.water) {
            surface = by - LiquidTile.getHeight(this.level.getData(bx, by - 1, bz));
        } else {
            // The water has gone from under it: it falls again.
            this.afloat = false;
            this.landed = false;
            return;
        }

        this.yd = (surface + 0.015 - this.y) * 0.4;
        // The stream's own speed, from how hard it pushes things down it.
        double xd = this.xd;
        double zd = this.zd;
        this.level.checkAndHandleWater(AABB.newTemp(this.x - 0.05, this.y - 0.2, this.z - 0.05, this.x + 0.05, this.y, this.z + 0.05), Material.water, this);
        double streamX = (this.xd - xd) * STREAM;
        double streamZ = (this.zd - zd) * STREAM;
        this.xd = xd;
        this.zd = zd;
        double wx = streamX - this.xd;
        double wz = streamZ - this.zd;
        float k = this.drag() * WATER_DENSITY / AIR_DENSITY * WATER_RUB * (float)Math.sqrt(wx * wx + wz * wz);
        float held = k / (1.0F + k);
        this.xd += wx * held;
        this.zd += wz * held;
        float share = this.dragShare(FLAT_EDGE);
        this.xd += (this.airX - this.xd) * share;
        this.zd += (this.airZ - this.zd) * share;
        this.move(this.xd, this.yd, this.zd);
    }

    /** Comes to lie flat, one side up or the other, its turning slowing by the share keep a tick. */
    private void settle(float keep) {
        float flat = Math.round(this.tip / (float) Math.PI) * (float) Math.PI;
        this.tip += (flat - this.tip) * 0.4F;
        this.still();
        this.turn *= keep;
        this.heading += this.turn * 0.3F;
    }

    /**
     * Comes to lie flat against the side of a block that faces the way given (as a heading, round the vertical): turning
     * its length upright and its width along the face, whichever way round is nearer.
     */
    private void lean(float face) {
        float half = (float) Math.PI * 0.5F;
        float turn = face - this.heading;
        turn -= Math.round(turn / (float) Math.PI) * (float) Math.PI;
        this.heading += turn * 0.4F;
        float upright = Math.round((this.tip - half) / (float) Math.PI) * (float) Math.PI + half;
        this.tip += (upright - this.tip) * 0.4F;
        this.still();
    }

    /** Stops its tumbling, where it is: so that, flying off again, it rocks and tumbles on from as it lies. */
    private void still() {
        this.tumbleRate = 0.0F;
        this.tumble = this.tip - Mth.sin(this.rock) * ROCK_TIP;
    }

    /** Whether the leaf has come down onto water: it is in a water block, not above its surface. */
    private boolean onWater() {
        int bx = Mth.floor(this.x);
        int by = Mth.floor(this.y);
        int bz = Mth.floor(this.z);
        return this.level.getMaterial(bx, by, bz) == Material.water
            && (this.level.getMaterial(bx, by + 1, bz) == Material.water || this.y < by + 1 - LiquidTile.getHeight(this.level.getData(bx, by, bz)) + 0.02);
    }

    /** For the test harness: 0 flying, 1 lying on the ground, 2 afloat. */
    int state() {
        return this.afloat ? 2 : this.landed ? 1 : 0;
    }

    /** Fades in over its first ticks, from the leaves it came from, and thins away when it goes. */
    protected float alpha(float a) {
        return super.alpha(a) * Math.min((this.age + a) / 3.0F, 1.0F);
    }

    /**
     * Draws the leaf turned as it is in the air: its length along its heading, tipped up or down by its rocking and
     * tumbling, its width level across it. Wound to face the camera, whichever of its sides that sees.
     */
    public void render(Tesselator t, float a, float xa, float ya, float za, float xa2, float za2) {
        if (this.sprite == null) {
            return;
        }

        float x = (float)(this.xo + (this.x - this.xo) * a - xOff);
        float y = (float)(this.yo + (this.y - this.yo) * a - yOff);
        float z = (float)(this.zo + (this.z - this.zo) * a - zOff);
        float heading = this.oHeading + (this.heading - this.oHeading) * a;
        float tip = this.oTip + (this.tip - this.oTip) * a;
        float cos = Mth.cos(heading);
        float sin = Mth.sin(heading);
        float up = Mth.sin(tip);
        float along = Mth.cos(tip);
        float h = this.half;
        // Across its width, level; along its length, tipped.
        float wx = -sin * h;
        float wz = cos * h;
        float lx = cos * along * h;
        float ly = up * h;
        float lz = sin * along * h;
        float u0 = this.sprite.getU0();
        float u1 = this.sprite.getU(15.984F);
        float v0 = this.sprite.getV0();
        float v1 = this.sprite.getV(15.984F);
        // The side that faces the camera (at 0, 0, 0 here): the one the winding below shows, length crossed with width.
        float nx = ly * wz;
        float ny = lz * wx - lx * wz;
        float nz = -ly * wx;
        boolean flip = nx * x + ny * y + nz * z > 0.0F;
        // Lit as its upper side is, the side the sun is on (a leaf lets light through, so it glows from below too):
        // lying on the ground, as the ground is; catching the sun and losing it as it tumbles.
        float lit = (ny < 0.0F ? -1.0F : 1.0F) / (h * h);
        this.useLight(t, a);
        t.normal(nx * lit, ny * lit, nz * lit);
        t.color(this.rCol, this.gCol, this.bCol, this.alpha(a));
        if (!flip) {
            t.vertexUV(x - wx - lx, y - ly, z - wz - lz, u0, v1);
            t.vertexUV(x - wx + lx, y + ly, z - wz + lz, u0, v0);
            t.vertexUV(x + wx + lx, y + ly, z + wz + lz, u1, v0);
            t.vertexUV(x + wx - lx, y - ly, z + wz - lz, u1, v1);
        } else {
            t.vertexUV(x + wx - lx, y - ly, z + wz - lz, u1, v1);
            t.vertexUV(x + wx + lx, y + ly, z + wz + lz, u1, v0);
            t.vertexUV(x - wx + lx, y + ly, z - wz + lz, u0, v0);
            t.vertexUV(x - wx - lx, y - ly, z - wz - lz, u0, v1);
        }

        // The particles after it face the camera, lit from all round.
        t.normal(0.0F, 0.0F, 0.0F);
    }
}
