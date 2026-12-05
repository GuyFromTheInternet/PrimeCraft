package net.minecraft.client.particle;

import com.mojang.nbt.CompoundTag;
import net.minecraft.client.renderer.Tesselator;
import net.minecraft.client.renderer.texture.Icon;
import net.minecraft.world.entity.Entity;
import net.minecraft.world.level.Level;
import net.minecraft.world.level.material.Material;
import net.minecraft.world.level.tile.LiquidTile;
import net.minecraft.world.level.tile.Tile;
import util.Mth;

public class Particle extends Entity {
    /** The sprite drawn: from the particle atlas, or for {@link #getParticleTexture()} 1 and 2 a block or item icon. */
    protected Icon sprite;
    protected float uo;
    protected float vo;
    protected int age = 0;
    protected int lifetime = 0;
    protected float size;
    protected float gravity;
    protected float rCol;
    protected float gCol;
    protected float bCol;
    /** The air near the ground and water, in kilograms a cubic metre: what drags on all that moves through them. */
    static final float AIR_DENSITY = 1.2F;
    static final float WATER_DENSITY = 1000.0F;
    /** What the particle weighs, in kilograms, if it is a thing of its own weight in the air (see {@link #weighs}); else 0. */
    private float mass;
    /**
     * How hard the air drags on the particle for its weight, per block: half the air's density times its drag area over
     * its mass (see {@link #weighs} and {@link #drift}); 0 if it is not a thing of its own weight in the air.
     */
    private float drag;
    /** Whether the particle is a wisp of the air itself (see {@link #ofTheAir}). */
    private boolean ofAir;
    /**
     * The air's velocity where the particle is, in blocks a tick, as {@link #drift} last found it: the wind as the ground and
     * the blocks round it leave it (see {@link LocalWind}); still under water.
     */
    protected float airX;
    protected float airY;
    protected float airZ;
    /** Whether the particle is a thin flat bit (see {@link #flakeOf}), which lies flat on what it comes down on. */
    private boolean flat;
    /** Lying flat on a block, a flake shows the wind only its curled edge: about this share of its face (see {@link #drift}). */
    static final float FLAT_EDGE = 0.15F;
    /**
     * How hard the particle grips what it lies on or touches (see {@link #moveTouching}): friction, the share of how hard it
     * presses on a block that holds it from sliding along it. Most things on most blocks grip at about 0.6.
     */
    protected float grip = 0.6F;
    /**
     * How springy the particle is (see {@link #springiness}): the share of its speed it keeps bouncing off a block of its
     * own stuff; 0 if it does not bounce at all. Off another block it bounces as both of them let it (see {@link #rebound}).
     */
    protected float bounce;
    /**
     * How fast into a block, in blocks a tick (1.2 metres a second), the particle must hit it to bounce at all: slower,
     * it comes to rest there, as physics engines take it, rather than bouncing ever lower.
     */
    private static final double BOUNCE_SPEED = 0.06;
    /** The faces of blocks the particle lay on or leaned against in its last move (see {@link #moveTouching}), by axis: -1 or 1 the way the block is, 0 none. */
    private byte touchX;
    private byte touchY;
    private byte touchZ;
    /**
     * Whether the particle is soft, a puff or a wisp that thins away as it goes (its alpha falls to nothing), and is drawn
     * over the water rather than before it (see {@link ParticleEngine#renderSoft}); a solid one shrinks away instead.
     */
    protected boolean soft;
    /** How many ticks the particle takes to go once it is done, thinning or shrinking away; 0: at once. */
    protected int endTicks = 3;
    /** The ticks since the particle was done ({@link #remove}), or -1 while it lasts. */
    private int ending = -1;
    /** Whether the particle is under water, below its surface: a soft one is then drawn before the water, which hides it. */
    boolean submerged;
    /** The air's velocity where a particle is, for {@link #drift}: particles tick on the game's thread only. */
    private static final float[] AIR = new float[3];
    public static double xOff;
    public static double yOff;
    public static double zOff;

    public Particle(Level level, double x, double y, double z, double xa, double ya, double za) {
        super(level);
        this.setSize(0.2F, 0.2F);
        this.heightOffset = this.bbHeight / 2.0F;
        this.setPos(x, y, z);
        this.rCol = this.gCol = this.bCol = 1.0F;
        this.xd = xa + (float)(Math.random() * 2.0 - 1.0) * 0.4F;
        this.yd = ya + (float)(Math.random() * 2.0 - 1.0) * 0.4F;
        this.zd = za + (float)(Math.random() * 2.0 - 1.0) * 0.4F;
        float speed = (float)(Math.random() + Math.random() + 1.0) * 0.15F;
        float dd = Mth.sqrt(this.xd * this.xd + this.yd * this.yd + this.zd * this.zd);
        this.xd = this.xd / dd * speed * 0.4F;
        this.yd = this.yd / dd * speed * 0.4F + 0.1F;
        this.zd = this.zd / dd * speed * 0.4F;
        this.sprite = ParticleSprites.GENERIC[0];
        this.uo = this.random.nextFloat() * 3.0F;
        this.vo = this.random.nextFloat() * 3.0F;
        this.size = (this.random.nextFloat() * 0.5F + 0.5F) * 2.0F;
        this.lifetime = (int)(4.0F / (this.random.nextFloat() * 0.9F + 0.1F));
        this.age = 0;
    }

    public Particle setPower(float power) {
        this.xd *= power;
        this.yd = (this.yd - 0.1F) * power + 0.1F;
        this.zd *= power;
        return this;
    }

    public Particle scale(float scale) {
        this.setSize(0.2F * scale, 0.2F * scale);
        this.size *= scale;
        return this;
    }

    protected boolean makeStepSound() {
        return false;
    }

    protected void defineSynchedData() {
    }

    /**
     * Ends the particle: not at once, but over its {@link #endTicks}, as it thins or shrinks away ({@link #left}), so that
     * it does not blink out of the world. It goes on moving while it goes; ending it again changes nothing.
     */
    public void remove() {
        if (this.ending < 0) {
            this.ending = 0;
        }
    }

    /** Whether the particle is done and going (see {@link #remove}). */
    protected boolean isEnding() {
        return this.ending >= 0;
    }

    /** Counts a tick of the particle's going, after its tick (ParticleEngine): whether it is gone now, to be dropped. */
    boolean ended() {
        if (this.ending >= 0 && this.ending++ >= this.endTicks) {
            this.removed = true;
        }

        return this.removed;
    }

    /** How much is left of the particle as it goes: 1 while it lasts, falling smoothly to 0 over its end ticks. */
    protected float left(float a) {
        if (this.ending <= 0) {
            return 1.0F;
        }

        float gone = Math.min((this.ending - 1 + a) / this.endTicks, 1.0F);
        return 1.0F - gone * gone * (3.0F - 2.0F * gone);
    }

    /** How opaque the particle is drawn: a soft one thins away as it goes. */
    protected float alpha(float a) {
        return this.soft ? this.left(a) : 1.0F;
    }

    /** The share of its size the particle is drawn at: a solid one shrinks away as it goes. */
    protected float shrink(float a) {
        return this.soft ? 1.0F : this.left(a);
    }

    /**
     * Thinning away over the end of the particle's life, from the share {@code from} of it: 1 before that, falling
     * smoothly to 0 as its age reaches its lifetime. For soft particles that are done when their life is.
     */
    protected float thinning(float a, float from) {
        float s = ((this.age + a) / this.lifetime - from) / (1.0F - from);
        s = Math.max(0.0F, Math.min(s, 1.0F));
        return 1.0F - s * s * (3.0F - 2.0F * s);
    }

    /**
     * Makes the particle a thing of its own weight in the air (see {@link #drift}): so many kilograms, with so many square
     * metres of drag area (the area it shows the air as it tumbles, times its drag coefficient). The air drags on it by
     * that area, and the drag moves it by its weight: so a light thing with a lot of surface (a leaf, a flake of snow, a
     * tuft of wool) falls slowly and goes with the wind, and a heavy chip of stone falls as a stone does and the wind
     * hardly moves it at all.
     */
    protected void weighs(float kilograms, float dragArea) {
        this.mass = kilograms;
        this.drag = AIR_DENSITY * dragArea / (2.0F * kilograms);
        this.ofAir = false;
        this.flat = false;
    }

    /**
     * Makes the particle a chunk of a material (see {@link #weighs}): so dense, in kilograms a cubic metre, and so big each
     * way, in blocks (which are metres). Tumbling, it shows the air about its side, with a drag coefficient of about 1.
     */
    protected void chunkOf(float density, float size) {
        this.weighs(density * size * size * size, size * size);
    }

    /**
     * Makes the particle a thin flat bit, a scrap of leaf or a flake (see {@link #weighs}): so many kilograms a square metre
     * of it, and so big each way. Falling, it lies across its way and shows the air its face.
     */
    protected void flakeOf(float kilogramsPerSquareMetre, float size) {
        this.weighs(kilogramsPerSquareMetre * size * size, size * size);
        this.flat = true;
    }

    /** Makes the particle a ball, a drop of water or a blob of lava (see {@link #weighs}): so dense and so wide; drag coefficient 0.47. */
    protected void ballOf(float density, float diameter) {
        float r = diameter * 0.5F;
        this.weighs(density * 4.0F / 3.0F * (float) Math.PI * r * r * r, 0.47F * (float) Math.PI * r * r);
    }

    /**
     * Makes the particle a wisp of the air itself: smoke, a puff, dust too fine to settle. It weighs what the air it fills
     * does, and goes as the air goes (see {@link #drift}); its own motion through the air its tick slows ({@link #slowInAir}).
     */
    protected void ofTheAir() {
        this.mass = 0.0F;
        this.drag = 0.0F;
        this.ofAir = true;
    }

    /**
     * Feels the air, before its tick moves the particle (ParticleEngine). The air where it is is the wind as the ground and
     * the blocks round it leave it ({@link LocalWind}): slower near the ground, sheltered behind a wall, still in a closed
     * room. Under water, the water is still.
     * <p>
     * A thing of its own weight ({@link #weighs}) is dragged by the air going past it, whichever way: by half the air's
     * density times its drag area times the square of the air's speed past it, which moves it by that over its mass. A
     * block is a metre and a tick a twentieth of a second, so in blocks and ticks a speed past it of u changes its own by
     * drag u² in a tick (the twenties cancel). So it falls through still air no faster than the root of its gravity over its
     * drag, and the wind takes it as hard as that lets it: a leaf at once, a chip of stone hardly at all. Water drags as the
     * air does, but over eight hundred times as hard, for it is that much denser.
     * <p>
     * A flake lying flat on a block shows the air only its curled edge ({@link #FLAT_EDGE}), and the air going over it lifts
     * it about as hard as it pushes it along: so a gust lifts the lightest, cobweb and powder, and slides a scrap of leaf
     * only if it pushes harder than the scrap's weight holds it there (see {@link #moveTouching}).
     * <p>
     * A wisp of the air itself ({@link #ofTheAir}) is made in the air as it moves, and goes with it from the first. Anything
     * else (a flame on its fuel, a footprint, a sign drawn over a mob, a portal's sparks on their own path) the air leaves be.
     */
    void drift(LocalWind air) {
        this.submerged = isUnderWater(this.level, this.x, this.y, this.z);
        if (!this.ofAir && this.drag <= 0.0F) {
            return;
        }

        this.feelAir(air);
        if (this.ofAir) {
            if (this.age == 0) {
                this.xd += this.airX;
                this.yd += this.airY;
                this.zd += this.airZ;
            }
        } else {
            boolean lyingFlat = this.flat && this.touchY < 0 && !this.submerged;
            float share = this.dragShare(this.submerged ? WATER_DENSITY / AIR_DENSITY : lyingFlat ? FLAT_EDGE : 1.0F);
            double ux = this.airX - this.xd;
            double uz = this.airZ - this.zd;
            this.xd += ux * share;
            this.yd += (this.airY - this.yd) * share;
            this.zd += uz * share;
            if (lyingFlat) {
                this.yd += Math.sqrt(ux * ux + uz * uz) * share;
            }
        }
    }

    /**
     * Finds the air's velocity where the particle is, into {@link #airX}, {@link #airY} and {@link #airZ}, after
     * {@link #submerged} (see {@link #drift}).
     */
    protected final void feelAir(LocalWind air) {
        this.airX = this.airY = this.airZ = 0.0F;
        if (air == null || this.submerged) {
            return;
        }

        air.velocityAt(this.level, this.x, this.y, this.z, AIR);
        this.airX = AIR[0];
        this.airY = AIR[1];
        this.airZ = AIR[2];
    }

    /**
     * Of the difference between the air's velocity and the particle's, the share that its drag makes up in a tick (see
     * {@link #drift}), the drag so many times as hard (as in water, or lying flat): drag u, for u the speed between them, taken at the
     * end of the tick, as drag u / (1 + drag u), so that even the lightest thing comes up to the air's speed, never past it.
     */
    protected float dragShare(float times) {
        float ux = this.airX - (float)this.xd;
        float uy = this.airY - (float)this.yd;
        float uz = this.airZ - (float)this.zd;
        float k = this.drag * times * Mth.sqrt(ux * ux + uy * uy + uz * uz);
        return k / (1.0F + k);
    }

    /**
     * Slows a wisp of the air's own motion through the air (see {@link #ofTheAir}) by the share keep in a tick: its motion
     * against the air, as it moves, so that what the air carries the wisp goes on carrying it as it mixes in.
     */
    protected void slowInAir(float keep) {
        this.xd = this.airX + (this.xd - this.airX) * keep;
        this.yd = this.airY + (this.yd - this.airY) * keep;
        this.zd = this.airZ + (this.zd - this.airZ) * keep;
    }

    /** How hard the air drags on the particle for its weight, per block (see {@link #weighs}); 0 if it is not a thing of its own weight. */
    protected final float drag() {
        return this.drag;
    }

    /** For the test harness: what the particle weighs, in kilograms; 0 if it is not a thing of its own weight in the air. */
    float mass() {
        return this.mass;
    }

    /**
     * For the test harness: the fastest the particle falls through still air under the Earth's gravity, in metres a
     * second, from its weight and drag (see {@link #drift}); 0 if it is not a thing of its own weight in the air.
     */
    float fallSpeed() {
        return this.drag > 0.0F ? Mth.sqrt(9.81F / this.drag) : 0.0F;
    }

    /** For the test harness: whether the particle is a wisp of the air itself. */
    boolean ofAir() {
        return this.ofAir;
    }

    /** For the test harness: what kind of particle it is, as it counts them. */
    String kind() {
        return this.getClass().getSimpleName();
    }

    /**
     * Moves the particle by its velocity against the blocks it meets, as a thing of its own weight (see {@link #weighs}): in
     * the air it flies free; lying on a block or pressed against one, the block holds it. A block it is pushed into pushes
     * back as hard, taking the particle's speed into it, and along the block's face friction holds it by its {@link #grip}
     * times that push, as far as stopping it. So a chip lying on the ground, pressed down by its weight, stays where it fell
     * until something drags on it harder than its weight times its grip (a gust on a light scrap does; nothing does on a
     * chip of stone), and then slides with that much holding it back. The wind can press a leaf against a fence or a hedge,
     * which the air goes through, hard enough to hold it there; when the wind lets go, the leaf slides down. Ice holds
     * hardly anything. A springy bit that hits a block hard bounces back, as springy as both let it ({@link #rebound}).
     */
    protected void moveTouching() {
        // Lying or leaning where it was last move, and pressing there still: held by how hard it presses now, before it
        // moves, so that what friction holds does not creep. Each press is signed the way its block is.
        double pressX = this.touchX != 0 && this.xd * this.touchX > 0.0 ? this.xd : 0.0;
        double pressY = this.touchY != 0 && this.yd * this.touchY > 0.0 ? this.yd : 0.0;
        double pressZ = this.touchZ != 0 && this.zd * this.touchZ > 0.0 ? this.zd : 0.0;
        this.hold(pressX, pressY, pressZ);
        double vx = this.xd;
        double vy = this.yd;
        double vz = this.zd;
        this.move(vx, vy, vz);
        // Where a block stopped it, move took its speed into the block.
        double nx = vx - this.xd;
        double ny = vy - this.yd;
        double nz = vz - this.zd;
        this.touchX = (byte)Math.signum(nx);
        this.touchY = (byte)Math.signum(ny);
        this.touchZ = (byte)Math.signum(nz);
        // Blocks it hits anew: it bounces off them if it hits them hard, and they hold it as hard as they push it back.
        double hx = pressX != 0.0 ? 0.0 : nx;
        double hy = pressY != 0.0 ? 0.0 : ny;
        double hz = pressZ != 0.0 ? 0.0 : nz;
        double ex = this.rebound(0, hx);
        double ey = this.rebound(1, hy);
        double ez = this.rebound(2, hz);
        this.hold(hx * (1.0 + ex), hy * (1.0 + ey), hz * (1.0 + ez));
        if (ex > 0.0) {
            this.xd = -hx * ex;
        }

        if (ey > 0.0) {
            this.yd = -hy * ey;
        }

        if (ez > 0.0) {
            this.zd = -hz * ez;
        }
    }

    /**
     * Friction from the blocks the particle presses on, along each axis as hard as given, signed the way the block is (see
     * {@link #moveTouching}): each face holds it by the grip there times how hard it presses on it, against its sliding along
     * the faces, as far as stopping it.
     */
    private void hold(double pressX, double pressY, double pressZ) {
        double held = this.gripOn(0, pressX) * Math.abs(pressX) + this.gripOn(1, pressY) * Math.abs(pressY) + this.gripOn(2, pressZ) * Math.abs(pressZ);
        if (held <= 0.0) {
            return;
        }

        double tx = pressX != 0.0 ? 0.0 : this.xd;
        double ty = pressY != 0.0 ? 0.0 : this.yd;
        double tz = pressZ != 0.0 ? 0.0 : this.zd;
        double sliding = Math.sqrt(tx * tx + ty * ty + tz * tz);
        if (sliding > 0.0) {
            double keep = Math.max(0.0, 1.0 - held / sliding);
            this.xd = pressX != 0.0 ? this.xd : this.xd * keep;
            this.yd = pressY != 0.0 ? this.yd : this.yd * keep;
            this.zd = pressZ != 0.0 ? this.zd : this.zd * keep;
        }
    }

    /** How hard the particle grips the block it presses on along an axis (0 x, 1 y, 2 z), the way given: its grip, as the block's face lets it. */
    private float gripOn(int axis, double press) {
        if (press == 0.0) {
            return 0.0F;
        }

        Tile tile = this.touched(axis, press);
        return tile == null ? this.grip : this.grip * holds(tile);
    }

    /**
     * How much a block's face holds what lies on it, against most blocks': from the game's slipperiness, 0.6 for most and
     * 0.98 for ice, which holds hardly anything.
     */
    private static float holds(Tile tile) {
        return Math.max(0.05F, Math.min((1.0F - tile.friction) / 0.4F, 1.5F));
    }

    /**
     * The share of its speed the particle bounces back with off the block it hits along an axis (0 x, 1 y, 2 z), as fast as
     * given into it, signed the way the block is: the mean of its own springiness and the block's (see {@link #springiness}),
     * if it hits harder than {@link #BOUNCE_SPEED}; 0 if not, or if it is not springy.
     */
    private double rebound(int axis, double hit) {
        if (this.bounce <= 0.0F || Math.abs(hit) <= BOUNCE_SPEED) {
            return 0.0;
        }

        Tile tile = this.touched(axis, hit);
        return tile == null ? 0.0 : Math.sqrt(this.bounce * springiness(tile.material));
    }

    /**
     * How springy a material is: the share of its speed a piece of it keeps, bouncing off a broad face of the same (as
     * measured for rockfall, a ball or a chip of each). Rock, glass and metal half or more, wood less, earth and sand
     * little, clay, leaves and plants hardly at all, wool, snow, sponge and cake nothing to speak of. Two different ones
     * bounce off each other as the mean of the two, their product's root.
     */
    static float springiness(Material m) {
        if (m == Material.metal) {
            return 0.6F;
        } else if (m == Material.stone || m == Material.glass) {
            return 0.5F;
        } else if (m == Material.wood || m == Material.piston) {
            return 0.4F;
        } else if (m == Material.ice) {
            return 0.35F;
        } else if (m == Material.cactus) {
            return 0.2F;
        } else if (m == Material.dirt || m == Material.grass) {
            return 0.15F;
        } else if (m == Material.sand) {
            return 0.1F;
        } else if (m == Material.clay || m == Material.leaves || m == Material.plant) {
            return 0.05F;
        } else if (m == Material.cloth || m == Material.snow || m == Material.topSnow || m == Material.sponge || m == Material.cake || m == Material.web) {
            return 0.02F;
        } else {
            // TNT, pumpkins, torches, rails, levers and the like: firm, of wood and iron and stone.
            return 0.3F;
        }
    }

    /** The block just past the particle's side along an axis (0 x, 1 y, 2 z), the way given by its sign; null if none. */
    private Tile touched(int axis, double way) {
        double px = axis == 0 ? way > 0.0 ? this.bb.x1 + 0.01 : this.bb.x0 - 0.01 : (this.bb.x0 + this.bb.x1) * 0.5;
        double py = axis == 1 ? way > 0.0 ? this.bb.y1 + 0.01 : this.bb.y0 - 0.01 : (this.bb.y0 + this.bb.y1) * 0.5;
        double pz = axis == 2 ? way > 0.0 ? this.bb.z1 + 0.01 : this.bb.z0 - 0.01 : (this.bb.z0 + this.bb.z1) * 0.5;
        int id = this.level.getTile(Mth.floor(px), Mth.floor(py), Mth.floor(pz));
        return id > 0 ? Tile.tiles[id] : null;
    }

    /** Whether the particle lay on a block in its last move (see {@link #moveTouching}). */
    protected final boolean lying() {
        return this.touchY < 0;
    }

    /** The side of a block the particle leaned on in its last move (see {@link #moveTouching}): 1 one facing along x, 2 along z; 0 none. */
    protected final int side() {
        return this.touchX != 0 ? 1 : this.touchZ != 0 ? 2 : 0;
    }

    /** For the test harness: 0 in the air, 1 lying on a block, 2 against a block's side or under one (see {@link #moveTouching}). */
    int contact() {
        return this.touchY < 0 ? 1 : this.touchX != 0 || this.touchY != 0 || this.touchZ != 0 ? 2 : 0;
    }

    /** Whether x, y, z is under water: in a water block, below the water's surface in it. */
    static boolean isUnderWater(Level level, double x, double y, double z) {
        int bx = Mth.floor(x);
        int by = Mth.floor(y);
        int bz = Mth.floor(z);
        if (level.getMaterial(bx, by, bz) != Material.water) {
            return false;
        }

        return level.getMaterial(bx, by + 1, bz) == Material.water || y < by + 1 - LiquidTile.getHeight(level.getData(bx, by, bz));
    }

    public void tick() {
        this.xo = this.x;
        this.yo = this.y;
        this.zo = this.z;
        if (this.age++ >= this.lifetime) {
            this.remove();
        }

        this.yd = this.yd - 0.04 * this.gravity;
        if (this.drag > 0.0F) {
            // A thing of its own weight: the air drags on it (drift), and the blocks it lies on or touches hold it.
            this.moveTouching();
        } else {
            // Not one: it slows by itself, as the game's particles did.
            this.move(this.xd, this.yd, this.zd);
            this.xd *= 0.98F;
            this.yd *= 0.98F;
            this.zd *= 0.98F;
            if (this.onGround) {
                this.xd *= 0.7F;
                this.zd *= 0.7F;
            }
        }
    }

    public void render(Tesselator t, float a, float xa, float ya, float za, float xa2, float za2) {
        if (this.sprite == null) {
            return;
        }

        float u0 = this.sprite.getU0();
        float u1 = this.sprite.getU(15.984F);
        float v0 = this.sprite.getV0();
        float v1 = this.sprite.getV(15.984F);
        float r = 0.1F * this.size * this.shrink(a);
        float x = (float)(this.xo + (this.x - this.xo) * a - xOff);
        float y = (float)(this.yo + (this.y - this.yo) * a - yOff);
        float z = (float)(this.zo + (this.z - this.zo) * a - zOff);
        this.useLight(t, a);
        t.color(this.rCol, this.gCol, this.bCol, this.alpha(a));
        t.vertexUV(x - xa * r - xa2 * r, y - ya * r, z - za * r - za2 * r, u1, v1);
        t.vertexUV(x - xa * r + xa2 * r, y + ya * r, z - za * r + za2 * r, u1, v0);
        t.vertexUV(x + xa * r + xa2 * r, y + ya * r, z + za * r + za2 * r, u0, v0);
        t.vertexUV(x + xa * r - xa2 * r, y - ya * r, z + za * r - za2 * r, u0, v1);
    }

    public int getParticleTexture() {
        return 0;
    }

    /** Draws the particle's next vertices in its light. */
    protected void useLight(Tesselator t, float a) {
        t.tex2(this.getLightColor(a));
    }

    public void addAdditonalSaveData(CompoundTag entityTag) {
    }

    public void readAdditionalSaveData(CompoundTag tag) {
    }
}
