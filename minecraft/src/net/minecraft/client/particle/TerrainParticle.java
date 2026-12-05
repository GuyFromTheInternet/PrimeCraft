package net.minecraft.client.particle;

import net.minecraft.client.renderer.Tesselator;
import net.minecraft.client.renderer.texture.Icon;
import net.minecraft.world.level.Level;
import net.minecraft.world.level.LightColor;
import net.minecraft.world.level.material.Material;
import net.minecraft.world.level.tile.Tile;

/**
 * A chip of a block, broken off it or knocked off it by a blow (see ParticleEngine#destroy and #crack): a flat square
 * facing the camera, as the game's chips always have been, that shows the square of the block's texture where it came
 * from, a quarter of it each way, in the tint of the face there (see {@link TileSurface}).
 */
public class TerrainParticle extends Particle {
    /**
     * How fast a blow strikes a block, in blocks a tick: 4.8 metres a second, a tool swung at arm's length. What it breaks
     * off comes away as springily as the block's stuff gives back a blow (see {@link Particle#springiness}): off rock and
     * glass at half that, 2.4 metres a second on average, as fast as the game's chips have always flown; off wood a little
     * slower, off earth and sand slowly, and off leaves, plants and wool hardly at all, which fall apart rather than burst.
     */
    static final float BLOW = 0.24F;
    /** How long at most a chip flies on past its life while it is still in the air (see {@link #tick}): five seconds. */
    private static final int FLIES_ON = 100;
    /** Half the width of a chip broken off a block, which keeps it clear of the blocks beside it: its box is 0.2 wide. */
    static final float HALF_WIDTH = 0.1F;
    private final Tile tile;
    /** The square of its texture the chip shows: the sixteenths across and down the texture of its top left corner. */
    private final int squareS;
    private final int squareT;
    /** What is drawn over that texture where the chip came from (the grass's fringe), its square and its colour; or null. */
    private final Icon over;
    private final int overS;
    private final int overT;
    private final float overR;
    private final float overG;
    private final float overB;
    /** How strongly the chip glows, 0 to 15: as the face it came from did, where its square shines by itself. */
    private final int glow;
    /** The ticks the chip has flown on past its life, still in the air (see {@link #tick}). */
    private int flownOn;

    /** A chip of a block, at x, y, z in the world and so fast each way, showing what the piece of the block shows. */
    public TerrainParticle(Level level, double x, double y, double z, double xd, double yd, double zd, Tile tile, TileSurface.Piece piece) {
        super(level, x, y, z, 0.0, 0.0, 0.0);
        this.xd = xd;
        this.yd = yd;
        this.zd = zd;
        this.tile = tile;
        this.sprite = piece.sprite;
        this.squareS = piece.squareS;
        this.squareT = piece.squareT;
        this.rCol = piece.shade * (piece.tint >> 16 & 0xFF) / 255.0F;
        this.gCol = piece.shade * (piece.tint >> 8 & 0xFF) / 255.0F;
        this.bCol = piece.shade * (piece.tint & 0xFF) / 255.0F;
        this.over = piece.over;
        this.overS = piece.overS;
        this.overT = piece.overT;
        this.overR = piece.shade * (piece.overTint >> 16 & 0xFF) / 255.0F;
        this.overG = piece.shade * (piece.overTint >> 8 & 0xFF) / 255.0F;
        this.overB = piece.shade * (piece.overTint & 0xFF) / 255.0F;
        this.glow = piece.glow;
        this.gravity = tile.gravity;
        this.size /= 2.0F;
        this.weigh();
        this.endTicks = 4;
    }

    /**
     * How fast, on average, the chips of a block of a material fly when a blow breaks or knocks them off it, in blocks a
     * tick: the blow's speed as springily as the stuff gives it back (see {@link #BLOW}).
     */
    static float burst(Material material) {
        return BLOW * springiness(material);
    }

    public Particle scale(float scale) {
        super.scale(scale);
        // A smaller chip weighs less for its area.
        this.weigh();
        return this;
    }

    /**
     * What the chip weighs (see {@link Particle#weighs}): a piece of what the block is made of, as big as it is drawn. Most
     * blocks break into chunks of their stuff, heavy for their size, which fall as stones do and which the wind hardly
     * moves; leaves, plants, wool, cobweb and fresh snow into thin light scraps, all surface, which flutter down and go
     * with the wind; redstone into dust that hangs in the air. A chunk bounces as springy as its stuff is (see
     * Particle#springiness); a scrap does not.
     */
    private void weigh() {
        // Drawn a tenth of its size out from its middle each way.
        float side = 0.2F * this.size;
        Material m = this.tile.material;
        this.bounce = 0.0F;
        if (this.tile == Tile.redStoneDust) {
            this.flakeOf(0.01F, side);
        } else if (m == Material.leaves) {
            this.flakeOf(0.15F, side);
        } else if (m == Material.plant) {
            this.flakeOf(0.2F, side);
        } else if (m == Material.cloth) {
            this.flakeOf(0.3F, side);
        } else if (m == Material.web) {
            this.flakeOf(0.02F, side);
        } else if (m == Material.topSnow) {
            this.flakeOf(0.06F, side);
        } else {
            this.chunkOf(density(m), side);
            this.bounce = springiness(m);
        }
    }

    /** How dense the stuff of a block is, in kilograms a cubic metre, in chunks (see {@link #weigh}). */
    private static float density(Material m) {
        if (m == Material.metal) {
            return 7800.0F;
        } else if (m == Material.stone) {
            return 2600.0F;
        } else if (m == Material.glass) {
            return 2500.0F;
        } else if (m == Material.piston) {
            return 2000.0F;
        } else if (m == Material.clay) {
            return 1800.0F;
        } else if (m == Material.sand) {
            return 1600.0F;
        } else if (m == Material.dirt || m == Material.grass) {
            return 1300.0F;
        } else if (m == Material.explosive) {
            return 1200.0F;
        } else if (m == Material.cactus) {
            return 950.0F;
        } else if (m == Material.ice) {
            return 920.0F;
        } else if (m == Material.vegetable) {
            return 800.0F;
        } else if (m == Material.wood) {
            return 600.0F;
        } else if (m == Material.cake) {
            return 400.0F;
        } else if (m == Material.snow) {
            // Snow packed hard into a block.
            return 350.0F;
        } else if (m == Material.sponge) {
            return 60.0F;
        } else {
            // Torches, rails, levers and the like: wood and iron and stone.
            return 1000.0F;
        }
    }

    /**
     * Moves the chip on a tick. A chip lasts its life and then goes, shrinking away; but one still flying when its life is
     * up flies on until it comes down on something, for a chip does not vanish in the air (no longer than
     * {@link #FLIES_ON}, for one that falls a long way).
     */
    public void tick() {
        if (this.age >= this.lifetime && this.flownOn < FLIES_ON && !this.isEnding() && !this.lying()) {
            this.lifetime = this.age + 1;
            this.flownOn++;
        }

        super.tick();
    }

    /** For the test harness: the chips of each block are counted by themselves. */
    String kind() {
        String name = this.tile.getDescriptionId();
        if (name == null) {
            name = "#" + this.tile.id;
        }

        return super.kind() + " " + (name.startsWith("tile.") ? name.substring(5) : name);
    }

    /** For the test harness: the texture the chip shows, and with a plus what is drawn over it. */
    String texture() {
        String name = this.sprite == null ? "none" : this.sprite.getName();
        return this.over == null ? name : name + "+" + this.over.getName();
    }

    /** The light the chip is drawn in where it is; glowing as the face it came from did, where its square shines. */
    public int getLightColor(float a) {
        int light = super.getLightColor(a);
        return this.glow > 0 ? LightColor.glowing(light, this.glow) : light;
    }

    public int getParticleTexture() {
        return 1;
    }

    public void render(Tesselator t, float a, float xa, float ya, float za, float xa2, float za2) {
        float r = 0.1F * this.size * this.shrink(a);
        float x = (float)(this.xo + (this.x - this.xo) * a - xOff);
        float y = (float)(this.yo + (this.y - this.yo) * a - yOff);
        float z = (float)(this.zo + (this.z - this.zo) * a - zOff);
        this.useLight(t, a);
        square(t, this.sprite, this.squareS, this.squareT, this.rCol, this.gCol, this.bCol, x, y, z, r, xa, ya, za, xa2, za2);
        if (this.over != null) {
            square(t, this.over, this.overS, this.overT, this.overR, this.overG, this.overB, x, y, z, r, xa, ya, za, xa2, za2);
        }
    }

    /**
     * Draws the chip as a square facing the camera, r out from its middle each way, showing the square of a texture a quarter
     * of it each way from the sixteenths s, t across and down it, upright, in a colour.
     */
    private static void square(Tesselator t, Icon icon, int s, int tt, float red, float green, float blue, float x, float y, float z, float r,
        float xa, float ya, float za, float xa2, float za2) {
        // Short of the square's far edges by a hair, that they never read the texel past them.
        float u0 = icon.getU(s);
        float u1 = icon.getU(s + TileSurface.SQUARE - 0.004F);
        float v0 = icon.getV(tt);
        float v1 = icon.getV(tt + TileSurface.SQUARE - 0.004F);
        t.color(red, green, blue);
        t.vertexUV(x - xa * r - xa2 * r, y - ya * r, z - za * r - za2 * r, u0, v1);
        t.vertexUV(x - xa * r + xa2 * r, y + ya * r, z - za * r + za2 * r, u0, v0);
        t.vertexUV(x + xa * r + xa2 * r, y + ya * r, z + za * r + za2 * r, u1, v0);
        t.vertexUV(x + xa * r - xa2 * r, y - ya * r, z + za * r - za2 * r, u1, v1);
    }
}
