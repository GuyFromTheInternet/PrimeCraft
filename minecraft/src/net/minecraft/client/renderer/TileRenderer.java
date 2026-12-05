package net.minecraft.client.renderer;

import java.util.Arrays;
import net.minecraft.Direction;
import net.minecraft.client.Minecraft;
import net.minecraft.client.renderer.gpu.RenderSystem;
import net.minecraft.client.renderer.texture.FlippedIcon;
import net.minecraft.client.renderer.texture.Icon;
import net.minecraft.world.level.Level;
import net.minecraft.world.level.LevelSource;
import net.minecraft.world.level.LightColor;
import net.minecraft.world.level.material.Material;
import net.minecraft.world.level.tile.BedTile;
import net.minecraft.world.level.tile.DiodeTile;
import net.minecraft.world.level.tile.DoorTile;
import net.minecraft.world.level.tile.FireTile;
import net.minecraft.world.level.tile.GrassTile;
import net.minecraft.world.level.tile.LiquidTile;
import net.minecraft.world.level.tile.PistonArmTile;
import net.minecraft.world.level.tile.PistonBaseTile;
import net.minecraft.world.level.tile.RailTile;
import net.minecraft.world.level.tile.RedStoneDustTile;
import net.minecraft.world.level.tile.ScaffoldTile;
import net.minecraft.world.level.tile.Tile;
import net.minecraft.world.phys.Vec3;
import util.Mth;

public class TileRenderer {
    private LevelSource level;
    private Icon fixedTexture = null;
    private boolean noCulling = false;
    public static boolean fancyGraphics = true;
    public boolean useColor = true;
    /** While renderTile draws a block that gives off light, in the world: the light it is drawn in; otherwise -1. */
    private int itemLight = -1;
    private int northRotation = 0;
    private int southRotation = 0;
    private int eastRotation = 0;
    private int westRotation = 0;
    private int downRotation = 0;
    private int upRotation = 0;
    /** Whether the face methods draw each corner in its own light, light1 to light4: see lightCorners. */
    private boolean applyAmbienceOcclusion;
    /** The light at each corner of a face, as LightColors with their ambient occlusion. */
    private int light1;
    private int light2;
    private int light3;
    private int light4;
    /** For renderFalling: the falling blocks where they are, which take light from the places round them as blocks do. */
    private LightVolume cover;

    /** The flowing liquid texture covers this many blocks in each direction. */
    private static final float LIQUID_FLOW_SPAN = 2.0F;
    /** The way each face of a block looks: bottom, top, north, south, west, east. */
    private static final int[][] FACE_NORMAL = new int[][]{{0, -1, 0}, {0, 1, 0}, {0, 0, -1}, {0, 0, 1}, {-1, 0, 0}, {1, 0, 0}};
    /** The two directions across each face, U and V, which its corners lie along. */
    private static final int[][] FACE_U = new int[][]{{1, 0, 0}, {1, 0, 0}, {1, 0, 0}, {1, 0, 0}, {0, 0, 1}, {0, 0, 1}};
    private static final int[][] FACE_V = new int[][]{{0, 0, 1}, {0, 0, 1}, {0, 1, 0}, {0, 1, 0}, {0, 1, 0}, {0, 1, 0}};
    /** For each face, the corners the face methods colour as c1 to c4, as the signs of U and V. */
    private static final int[][] FACE_CORNERS = new int[][]{
        {-1, 1, -1, -1, 1, -1, 1, 1},
        {1, 1, 1, -1, -1, -1, -1, 1},
        {-1, 1, 1, 1, 1, -1, -1, -1},
        {-1, 1, -1, -1, 1, -1, 1, 1},
        {1, 1, -1, 1, -1, -1, 1, -1},
        {1, -1, -1, -1, -1, 1, 1, 1}
    };
    private final int[] edgeLight = new int[4];
    private final int[] edgeHidden = new int[4];
    private final boolean[] edgeOpen = new boolean[4];
    /** For renderFalling: the sums of the parts of the light of each corner of each face, four parts a corner. */
    private final float[] fallingLight = new float[6 * 4 * 4];

    /**
     * What this draws into. The game thread's renderers share the one {@link Tesselator#instance}; a renderer that builds
     * a chunk's meshes on another thread has a tesselator of its own, so that nothing it touches is shared.
     */
    private final Tesselator t;

    public TileRenderer(LevelSource level) {
        this(level, Tesselator.instance);
    }

    public TileRenderer(LevelSource level, Tesselator t) {
        this.level = level;
        this.t = t;
    }

    public TileRenderer() {
        this.t = Tesselator.instance;
    }

    /** Draws from another world from now on: a chunk builder reuses one renderer for the copy of each section it builds. */
    public void setLevel(LevelSource level) {
        this.level = level;
    }

    public void tesselateInWorld(Tile tile, int x, int y, int z, Icon fixedTexture) {
        this.fixedTexture = fixedTexture;
        this.tesselateInWorld(tile, x, y, z);
        this.fixedTexture = null;
    }

    public void tesselateInWorldNoCulling(Tile tile, int x, int y, int z) {
        this.noCulling = true;
        this.tesselateInWorld(tile, x, y, z);
        this.noCulling = false;
    }

    /**
     * Draws a block whole, every face of it, whatever stands beside it: as {@link #tesselateInWorld} draws it, or, for one
     * the world's mesh does not draw (a sign, which its tile entity draws), as the box of its shape with its own textures.
     * For what the block is made of to the eye, where it breaks into chips (see TileSurface).
     */
    public void tesselateWhole(Tile tile, int x, int y, int z) {
        int before = this.t.vertexCount();
        this.noCulling = true;
        try {
            this.tesselateInWorld(tile, x, y, z);
            if (this.t.vertexCount() == before) {
                tile.updateShape(this.level, x, y, z);
                this.tesselateBlockInWorld(tile, x, y, z);
            }
        } finally {
            this.noCulling = false;
        }
    }

    /**
     * Adds a block to the mesh being built, lit by the light around it. Faces carry the way they look, for the sun to
     * light them by; what has no faces of its own (a plant, a torch, fire) is lit from all round.
     */
    public boolean tesselateInWorld(Tile tt, int x, int y, int z) {
        int shape = tt.getRenderShape();
        tt.updateShape(this.level, x, y, z);
        this.t.normal(0.0F, 0.0F, 0.0F);
        if (shape == 0) {
            return this.tesselateBlockInWorld(tt, x, y, z);
        } else if (shape == 4) {
            return this.tesselateWaterInWorld(tt, x, y, z);
        } else if (shape == 13) {
            return this.tesselateCactusInWorld(tt, x, y, z);
        } else if (shape == 1) {
            return this.tesselateCrossInWorld(tt, x, y, z);
        } else if (shape == 6) {
            return this.tesselateRowInWorld(tt, x, y, z);
        } else if (shape == 2) {
            return this.tesselateTorchInWorld(tt, x, y, z);
        } else if (shape == 3) {
            return this.tesselateFireInWorld(tt, x, y, z);
        } else if (shape == 5) {
            return this.tesselateDustInWorld(tt, x, y, z);
        } else if (shape == 8) {
            return this.tesselateLadderInWorld(tt, x, y, z);
        } else if (shape == 7) {
            return this.tesselateDoorInWorld(tt, x, y, z);
        } else if (shape == 9) {
            return this.tesselateRailInWorld((RailTile)tt, x, y, z);
        } else if (shape == 10) {
            return this.tesselateStairsInWorld(tt, x, y, z);
        } else if (shape == 11) {
            return this.tesselateFenceInWorld(tt, x, y, z);
        } else if (shape == 12) {
            return this.tesselateLeverInWorld(tt, x, y, z);
        } else if (shape == 14) {
            return this.tesselateBedInWorld(tt, x, y, z);
        } else if (shape == 15) {
            return this.tesselateDiodeInWorld(tt, x, y, z);
        } else if (shape == 16) {
            return this.tesselatePistonBaseInWorld(tt, x, y, z, false);
        } else if (shape == 17) {
            return this.tesselatePistonArmInWorld(tt, x, y, z, true);
        } else {
            return shape == ScaffoldTile.RENDER_SHAPE ? this.tesselateScaffoldInWorld((ScaffoldTile)tt, x, y, z) : false;
        }
    }

    /** A scaffold tube: a thin post where the tube runs on up or down, and a thin rail to each tube beside it. */
    public boolean tesselateScaffoldInWorld(ScaffoldTile tt, int x, int y, int z) {
        float a = ScaffoldTile.LO;
        float b = ScaffoldTile.HI;
        boolean w = this.level.getTile(x - 1, y, z) == tt.id;
        boolean e = this.level.getTile(x + 1, y, z) == tt.id;
        boolean n = this.level.getTile(x, y, z - 1) == tt.id;
        boolean s = this.level.getTile(x, y, z + 1) == tt.id;
        if (tt.hasPost(this.level, x, y, z)) {
            tt.setShape(a, 0.0F, a, b, 1.0F, b);
            this.tesselateBlockInWorld(tt, x, y, z);
        }

        if (w || e) {
            tt.setShape(w ? 0.0F : a, a, a, e ? 1.0F : b, b, b);
            this.tesselateBlockInWorld(tt, x, y, z);
        }

        if (n || s) {
            tt.setShape(a, a, n ? 0.0F : a, b, b, s ? 1.0F : b);
            this.tesselateBlockInWorld(tt, x, y, z);
        }

        tt.setShape(0.0F, 0.0F, 0.0F, 1.0F, 1.0F, 1.0F);
        return true;
    }

    private boolean tesselateBedInWorld(Tile tt, int x, int y, int z) {
        Tesselator t = this.t;
        int data = this.level.getData(x, y, z);
        int direction = BedTile.getDirection(data);
        boolean isHead = BedTile.isHeadPiece(data);
        int centerLight = tt.getLightColor(this.level, x, y, z);
        t.color(1.0F, 1.0F, 1.0F);
        this.useLight(centerLight);
        t.normal(0.0F, -1.0F, 0.0F);
        Icon bottom = tt.getTexture(this.level, x, y, z, 0);
        double u2 = bottom.getU(0.0);
        double u = bottom.getU(16 - 0.01);
        double v2 = bottom.getV(0.0);
        double v = bottom.getV(16 - 0.01);
        double x0 = x + tt.xx0;
        double x1 = x + tt.xx1;
        double y0 = y + tt.yy0 + 0.1875;
        double z0 = z + tt.zz0;
        double z1 = z + tt.zz1;
        t.vertexUV(x0, y0, z1, u2, v);
        t.vertexUV(x0, y0, z0, u2, v2);
        t.vertexUV(x1, y0, z0, u, v2);
        t.vertexUV(x1, y0, z1, u, v);
        this.useLight(tt.getLightColor(this.level, x, y + 1, z));
        t.normal(0.0F, 1.0F, 0.0F);
        Icon top = tt.getTexture(this.level, x, y, z, 1);
        double u0 = top.getU(0.0);
        double u1 = top.getU(16 - 0.01);
        double v0 = top.getV(0.0);
        double v1 = top.getV(16 - 0.01);
        double topLeftU = u0;
        double topRightU = u1;
        double topLeftV = v0;
        double topRightV = v0;
        double bottomLeftU = u0;
        double bottomRightU = u1;
        double bottomLeftV = v1;
        double bottomRightV = v1;
        if (direction == 0) {
            topRightU = u0;
            topLeftV = v1;
            bottomLeftU = u1;
            bottomRightV = v0;
        } else if (direction == 2) {
            topLeftU = u1;
            topRightV = v1;
            bottomRightU = u0;
            bottomLeftV = v0;
        } else if (direction == 3) {
            topLeftU = u1;
            topRightV = v1;
            bottomRightU = u0;
            bottomLeftV = v0;
            topRightU = u0;
            topLeftV = v1;
            bottomLeftU = u1;
            bottomRightV = v0;
        }

        double x2 = x + tt.xx0;
        double x3 = x + tt.xx1;
        double y1 = y + tt.yy1;
        double z2 = z + tt.zz0;
        double z3 = z + tt.zz1;
        t.vertexUV(x3, y1, z3, bottomLeftU, bottomLeftV);
        t.vertexUV(x3, y1, z2, topLeftU, topLeftV);
        t.vertexUV(x2, y1, z2, topRightU, topRightV);
        t.vertexUV(x2, y1, z3, bottomRightU, bottomRightV);
        int skipEdge = Direction.DIRECTION_FACING[direction];
        if (isHead) {
            skipEdge = Direction.DIRECTION_FACING[Direction.DIRECTION_OPPOSITE[direction]];
        }

        byte flipEdge = 4;
        switch (direction) {
            case 0:
                flipEdge = 5;
                break;
            case 1:
                flipEdge = 3;
            case 2:
            default:
                break;
            case 3:
                flipEdge = 2;
        }

        if (skipEdge != 2 && (this.noCulling || tt.shouldRenderFace(this.level, x, y, z - 1, 2))) {
            int light = tt.getLightColor(this.level, x, y, z - 1);
            if (tt.zz0 > 0.0) {
                light = centerLight;
            }

            this.useLight(light);
            this.renderNorth(tt, x, y, z, flipU(flipEdge == 2, tt.getTexture(this.level, x, y, z, 2)));
        }

        if (skipEdge != 3 && (this.noCulling || tt.shouldRenderFace(this.level, x, y, z + 1, 3))) {
            int light = tt.getLightColor(this.level, x, y, z + 1);
            if (tt.zz1 < 1.0) {
                light = centerLight;
            }

            this.useLight(light);
            this.renderSouth(tt, x, y, z, flipU(flipEdge == 3, tt.getTexture(this.level, x, y, z, 3)));
        }

        if (skipEdge != 4 && (this.noCulling || tt.shouldRenderFace(this.level, x - 1, y, z, 4))) {
            int light = tt.getLightColor(this.level, x - 1, y, z);
            if (tt.xx0 > 0.0) {
                light = centerLight;
            }

            this.useLight(light);
            this.renderWest(tt, x, y, z, flipU(flipEdge == 4, tt.getTexture(this.level, x, y, z, 4)));
        }

        if (skipEdge != 5 && (this.noCulling || tt.shouldRenderFace(this.level, x + 1, y, z, 5))) {
            int light = tt.getLightColor(this.level, x + 1, y, z);
            if (tt.xx1 < 1.0) {
                light = centerLight;
            }

            this.useLight(light);
            this.renderEast(tt, x, y, z, flipU(flipEdge == 5, tt.getTexture(this.level, x, y, z, 5)));
        }

        return true;
    }

    /** {@code icon} mirrored left to right if {@code flip} is set. */
    private static Icon flipU(boolean flip, Icon icon) {
        return flip ? new FlippedIcon(icon, true, false) : icon;
    }

    public boolean tesselateTorchInWorld(Tile tt, int x, int y, int z) {
        int dir = this.level.getData(x, y, z);
        Tesselator t = this.t;
        // A burning torch's flame shines by itself.
        this.useLight(LightColor.glowing(tt.getLightColor(this.level, x, y, z), Tile.lightEmission[tt.id]));
        t.color(1.0F, 1.0F, 1.0F);
        double r = 0.4F;
        double r2 = 0.5 - r;
        double h = 0.2F;
        if (dir == 1) {
            this.tesselateTorch(tt, x - r2, y + h, z, -r, 0.0);
        } else if (dir == 2) {
            this.tesselateTorch(tt, x + r2, y + h, z, r, 0.0);
        } else if (dir == 3) {
            this.tesselateTorch(tt, x, y + h, z - r2, 0.0, -r);
        } else if (dir == 4) {
            this.tesselateTorch(tt, x, y + h, z + r2, 0.0, r);
        } else {
            this.tesselateTorch(tt, x, y, z, 0.0, 0.0);
        }

        return true;
    }

    private boolean tesselateDiodeInWorld(Tile tt, int x, int y, int z) {
        int data = this.level.getData(x, y, z);
        int dir = data & 3;
        int delay = (data & 12) >> 2;
        this.tesselateBlockInWorld(tt, x, y, z);
        Tesselator t = this.t;
        int light = tt.getLightColor(this.level, x, y, z);
        // The torches of a powered repeater shine by themselves; they are lit from all round.
        t.color(1.0F, 1.0F, 1.0F);
        this.useLight(LightColor.glowing(light, Tile.lightEmission[tt.id]));
        t.normal(0.0F, 0.0F, 0.0F);
        double yo = -0.1875;
        double xo0 = 0.0;
        double zo0 = 0.0;
        double xo1 = 0.0;
        double zo1 = 0.0;
        switch (dir) {
            case 0:
                zo1 = -0.3125;
                zo0 = DiodeTile.TORCH_OFFSETS[delay];
                break;
            case 1:
                xo1 = 0.3125;
                xo0 = -DiodeTile.TORCH_OFFSETS[delay];
                break;
            case 2:
                zo1 = 0.3125;
                zo0 = -DiodeTile.TORCH_OFFSETS[delay];
                break;
            case 3:
                xo1 = -0.3125;
                xo0 = DiodeTile.TORCH_OFFSETS[delay];
        }

        this.tesselateTorch(tt, x + xo0, y + yo, z + zo0, 0.0, 0.0);
        this.tesselateTorch(tt, x + xo1, y + yo, z + zo1, 0.0, 0.0);
        this.useLight(light);
        t.normal(0.0F, 1.0F, 0.0F);
        Icon tex = tt.getTexture(1);
        double u0 = tex.getU(0.0);
        double u1 = tex.getU(15.99F);
        double v0 = tex.getV(0.0);
        double v1 = tex.getV(15.99F);
        float r = 0.125F;
        float x0 = x + 1;
        float x1 = x + 1;
        float x2 = x + 0;
        float x3 = x + 0;
        float z0 = z + 0;
        float z1 = z + 1;
        float z2 = z + 1;
        float z3 = z + 0;
        float y0 = y + r;
        if (dir == 2) {
            x0 = x1 = x + 0;
            x2 = x3 = x + 1;
            z0 = z3 = z + 1;
            z1 = z2 = z + 0;
        } else if (dir == 3) {
            x0 = x3 = x + 0;
            x1 = x2 = x + 1;
            z0 = z1 = z + 0;
            z2 = z3 = z + 1;
        } else if (dir == 1) {
            x0 = x3 = x + 1;
            x1 = x2 = x + 0;
            z0 = z1 = z + 1;
            z2 = z3 = z + 0;
        }

        t.vertexUV(x3, y0, z3, u0, v0);
        t.vertexUV(x2, y0, z2, u0, v1);
        t.vertexUV(x1, y0, z1, u1, v1);
        t.vertexUV(x0, y0, z0, u1, v0);
        return true;
    }

    public void tesselatePistonBaseInWorldNoCulling(Tile tile, int x, int y, int z) {
        this.noCulling = true;
        this.tesselatePistonBaseInWorld(tile, x, y, z, true);
        this.noCulling = false;
    }

    private boolean tesselatePistonBaseInWorld(Tile tt, int x, int y, int z, boolean extended) {
        int data = this.level.getData(x, y, z);
        boolean isExtended = extended || (data & 8) != 0;
        int facing = PistonBaseTile.getFacingFromData(data);
        if (isExtended) {
            switch (facing) {
                case 0:
                    this.northRotation = 3;
                    this.southRotation = 3;
                    this.eastRotation = 3;
                    this.westRotation = 3;
                    tt.setShape(0.0F, 0.25F, 0.0F, 1.0F, 1.0F, 1.0F);
                    break;
                case 1:
                    tt.setShape(0.0F, 0.0F, 0.0F, 1.0F, 0.75F, 1.0F);
                    break;
                case 2:
                    this.eastRotation = 1;
                    this.westRotation = 2;
                    tt.setShape(0.0F, 0.0F, 0.25F, 1.0F, 1.0F, 1.0F);
                    break;
                case 3:
                    this.eastRotation = 2;
                    this.westRotation = 1;
                    this.downRotation = 3;
                    this.upRotation = 3;
                    tt.setShape(0.0F, 0.0F, 0.0F, 1.0F, 1.0F, 0.75F);
                    break;
                case 4:
                    this.northRotation = 1;
                    this.southRotation = 2;
                    this.downRotation = 2;
                    this.upRotation = 1;
                    tt.setShape(0.25F, 0.0F, 0.0F, 1.0F, 1.0F, 1.0F);
                    break;
                case 5:
                    this.northRotation = 2;
                    this.southRotation = 1;
                    this.downRotation = 1;
                    this.upRotation = 2;
                    tt.setShape(0.0F, 0.0F, 0.0F, 0.75F, 1.0F, 1.0F);
            }

            this.tesselateBlockInWorld(tt, x, y, z);
            this.northRotation = 0;
            this.southRotation = 0;
            this.eastRotation = 0;
            this.westRotation = 0;
            this.downRotation = 0;
            this.upRotation = 0;
            tt.setShape(0.0F, 0.0F, 0.0F, 1.0F, 1.0F, 1.0F);
        } else {
            switch (facing) {
                case 0:
                    this.northRotation = 3;
                    this.southRotation = 3;
                    this.eastRotation = 3;
                    this.westRotation = 3;
                case 1:
                default:
                    break;
                case 2:
                    this.eastRotation = 1;
                    this.westRotation = 2;
                    break;
                case 3:
                    this.eastRotation = 2;
                    this.westRotation = 1;
                    this.downRotation = 3;
                    this.upRotation = 3;
                    break;
                case 4:
                    this.northRotation = 1;
                    this.southRotation = 2;
                    this.downRotation = 2;
                    this.upRotation = 1;
                    break;
                case 5:
                    this.northRotation = 2;
                    this.southRotation = 1;
                    this.downRotation = 1;
                    this.upRotation = 2;
            }

            this.tesselateBlockInWorld(tt, x, y, z);
            this.northRotation = 0;
            this.southRotation = 0;
            this.eastRotation = 0;
            this.westRotation = 0;
            this.downRotation = 0;
            this.upRotation = 0;
        }

        return true;
    }

    private void renderPistonSideY(double x0, double x1, double y0, double y1, double z0, double z1, int light, int face, double w) {
        Icon tex = this.fixedTexture != null ? this.fixedTexture : Tile.pistonArm.getSideIcon();
        Tesselator t = this.t;
        double u = tex.getU(0);
        double v = tex.getV(0);
        double u1 = tex.getU(w - 0.01);
        double v1 = tex.getV(4.0F - 0.01);
        t.tex2(light);
        faceNormal(face);
        t.vertexUV(x0, y1, z0, u1, v);
        t.vertexUV(x0, y0, z0, u, v);
        t.vertexUV(x1, y0, z1, u, v1);
        t.vertexUV(x1, y1, z1, u1, v1);
    }

    private void renderPistonSideZ(double x0, double x1, double y0, double y1, double z0, double z1, int light, int face, double w) {
        Icon tex = this.fixedTexture != null ? this.fixedTexture : Tile.pistonArm.getSideIcon();
        Tesselator t = this.t;
        double u = tex.getU(0);
        double v = tex.getV(0);
        double u1 = tex.getU(w - 0.01);
        double v1 = tex.getV(4.0F - 0.01);
        t.tex2(light);
        faceNormal(face);
        t.vertexUV(x0, y0, z1, u1, v);
        t.vertexUV(x0, y0, z0, u, v);
        t.vertexUV(x1, y1, z0, u, v1);
        t.vertexUV(x1, y1, z1, u1, v1);
    }

    private void renderPistonSideX(double x0, double x1, double y0, double y1, double z0, double z1, int light, int face, double w) {
        Icon tex = this.fixedTexture != null ? this.fixedTexture : Tile.pistonArm.getSideIcon();
        Tesselator t = this.t;
        double u = tex.getU(0);
        double v = tex.getV(0);
        double u1 = tex.getU(w - 0.01);
        double v1 = tex.getV(4.0F - 0.01);
        t.tex2(light);
        faceNormal(face);
        t.vertexUV(x1, y0, z0, u1, v);
        t.vertexUV(x0, y0, z0, u, v);
        t.vertexUV(x0, y1, z1, u, v1);
        t.vertexUV(x1, y1, z1, u1, v1);
    }

    public void tesselatePistonArmInWorldNoCulling(Tile tt, int x, int y, int z, boolean extended) {
        this.noCulling = true;
        this.tesselatePistonArmInWorld(tt, x, y, z, extended);
        this.noCulling = false;
    }

    private boolean tesselatePistonArmInWorld(Tile tt, int x, int y, int z, boolean extended) {
        int data = this.level.getData(x, y, z);
        int facing = PistonArmTile.getFacingFromData(data);
        int light = tt.getLightColor(this.level, x, y, z);
        this.t.color(1.0F, 1.0F, 1.0F);
        float length = extended ? 1.0F : 0.5F;
        double w = extended ? 16.0 : 8.0;
        switch (facing) {
            case 0:
                this.northRotation = 3;
                this.southRotation = 3;
                this.eastRotation = 3;
                this.westRotation = 3;
                tt.setShape(0.0F, 0.0F, 0.0F, 1.0F, 0.25F, 1.0F);
                this.tesselateBlockInWorld(tt, x, y, z);
                this.renderPistonSideY(x + 0.375F, x + 0.625F, y + 0.25F, y + 0.25F + length, z + 0.625F, z + 0.625F, light, 3, w);
                this.renderPistonSideY(x + 0.625F, x + 0.375F, y + 0.25F, y + 0.25F + length, z + 0.375F, z + 0.375F, light, 2, w);
                this.renderPistonSideY(x + 0.375F, x + 0.375F, y + 0.25F, y + 0.25F + length, z + 0.375F, z + 0.625F, light, 4, w);
                this.renderPistonSideY(x + 0.625F, x + 0.625F, y + 0.25F, y + 0.25F + length, z + 0.625F, z + 0.375F, light, 5, w);
                break;
            case 1:
                tt.setShape(0.0F, 0.75F, 0.0F, 1.0F, 1.0F, 1.0F);
                this.tesselateBlockInWorld(tt, x, y, z);
                this.renderPistonSideY(x + 0.375F, x + 0.625F, y - 0.25F + 1.0F - length, y - 0.25F + 1.0F, z + 0.625F, z + 0.625F, light, 3, w);
                this.renderPistonSideY(x + 0.625F, x + 0.375F, y - 0.25F + 1.0F - length, y - 0.25F + 1.0F, z + 0.375F, z + 0.375F, light, 2, w);
                this.renderPistonSideY(x + 0.375F, x + 0.375F, y - 0.25F + 1.0F - length, y - 0.25F + 1.0F, z + 0.375F, z + 0.625F, light, 4, w);
                this.renderPistonSideY(x + 0.625F, x + 0.625F, y - 0.25F + 1.0F - length, y - 0.25F + 1.0F, z + 0.625F, z + 0.375F, light, 5, w);
                break;
            case 2:
                this.eastRotation = 1;
                this.westRotation = 2;
                tt.setShape(0.0F, 0.0F, 0.0F, 1.0F, 1.0F, 0.25F);
                this.tesselateBlockInWorld(tt, x, y, z);
                this.renderPistonSideZ(x + 0.375F, x + 0.375F, y + 0.625F, y + 0.375F, z + 0.25F, z + 0.25F + length, light, 4, w);
                this.renderPistonSideZ(x + 0.625F, x + 0.625F, y + 0.375F, y + 0.625F, z + 0.25F, z + 0.25F + length, light, 5, w);
                this.renderPistonSideZ(x + 0.375F, x + 0.625F, y + 0.375F, y + 0.375F, z + 0.25F, z + 0.25F + length, light, 0, w);
                this.renderPistonSideZ(x + 0.625F, x + 0.375F, y + 0.625F, y + 0.625F, z + 0.25F, z + 0.25F + length, light, 1, w);
                break;
            case 3:
                this.eastRotation = 2;
                this.westRotation = 1;
                this.downRotation = 3;
                this.upRotation = 3;
                tt.setShape(0.0F, 0.0F, 0.75F, 1.0F, 1.0F, 1.0F);
                this.tesselateBlockInWorld(tt, x, y, z);
                this.renderPistonSideZ(x + 0.375F, x + 0.375F, y + 0.625F, y + 0.375F, z - 0.25F + 1.0F - length, z - 0.25F + 1.0F, light, 4, w);
                this.renderPistonSideZ(x + 0.625F, x + 0.625F, y + 0.375F, y + 0.625F, z - 0.25F + 1.0F - length, z - 0.25F + 1.0F, light, 5, w);
                this.renderPistonSideZ(x + 0.375F, x + 0.625F, y + 0.375F, y + 0.375F, z - 0.25F + 1.0F - length, z - 0.25F + 1.0F, light, 0, w);
                this.renderPistonSideZ(x + 0.625F, x + 0.375F, y + 0.625F, y + 0.625F, z - 0.25F + 1.0F - length, z - 0.25F + 1.0F, light, 1, w);
                break;
            case 4:
                this.northRotation = 1;
                this.southRotation = 2;
                this.downRotation = 2;
                this.upRotation = 1;
                tt.setShape(0.0F, 0.0F, 0.0F, 0.25F, 1.0F, 1.0F);
                this.tesselateBlockInWorld(tt, x, y, z);
                this.renderPistonSideX(x + 0.25F, x + 0.25F + length, y + 0.375F, y + 0.375F, z + 0.625F, z + 0.375F, light, 0, w);
                this.renderPistonSideX(x + 0.25F, x + 0.25F + length, y + 0.625F, y + 0.625F, z + 0.375F, z + 0.625F, light, 1, w);
                this.renderPistonSideX(x + 0.25F, x + 0.25F + length, y + 0.375F, y + 0.625F, z + 0.375F, z + 0.375F, light, 2, w);
                this.renderPistonSideX(x + 0.25F, x + 0.25F + length, y + 0.625F, y + 0.375F, z + 0.625F, z + 0.625F, light, 3, w);
                break;
            case 5:
                this.northRotation = 2;
                this.southRotation = 1;
                this.downRotation = 1;
                this.upRotation = 2;
                tt.setShape(0.75F, 0.0F, 0.0F, 1.0F, 1.0F, 1.0F);
                this.tesselateBlockInWorld(tt, x, y, z);
                this.renderPistonSideX(x - 0.25F + 1.0F - length, x - 0.25F + 1.0F, y + 0.375F, y + 0.375F, z + 0.625F, z + 0.375F, light, 0, w);
                this.renderPistonSideX(x - 0.25F + 1.0F - length, x - 0.25F + 1.0F, y + 0.625F, y + 0.625F, z + 0.375F, z + 0.625F, light, 1, w);
                this.renderPistonSideX(x - 0.25F + 1.0F - length, x - 0.25F + 1.0F, y + 0.375F, y + 0.625F, z + 0.375F, z + 0.375F, light, 2, w);
                this.renderPistonSideX(x - 0.25F + 1.0F - length, x - 0.25F + 1.0F, y + 0.625F, y + 0.375F, z + 0.625F, z + 0.625F, light, 3, w);
        }

        this.northRotation = 0;
        this.southRotation = 0;
        this.eastRotation = 0;
        this.westRotation = 0;
        this.downRotation = 0;
        this.upRotation = 0;
        tt.setShape(0.0F, 0.0F, 0.0F, 1.0F, 1.0F, 1.0F);
        return true;
    }

    public boolean tesselateLeverInWorld(Tile tt, int x, int y, int z) {
        int data = this.level.getData(x, y, z);
        int dir = data & 7;
        boolean flipped = (data & 8) > 0;
        Tesselator t = this.t;
        boolean hadFixed = this.fixedTexture != null;
        if (!hadFixed) {
            this.fixedTexture = Tile.stoneBrick.getTexture(0);
        }

        float w1 = 0.25F;
        float w2 = 0.1875F;
        float h = 0.1875F;
        if (dir == 5) {
            tt.setShape(0.5F - w2, 0.0F, 0.5F - w1, 0.5F + w2, h, 0.5F + w1);
        } else if (dir == 6) {
            tt.setShape(0.5F - w1, 0.0F, 0.5F - w2, 0.5F + w1, h, 0.5F + w2);
        } else if (dir == 4) {
            tt.setShape(0.5F - w2, 0.5F - w1, 1.0F - h, 0.5F + w2, 0.5F + w1, 1.0F);
        } else if (dir == 3) {
            tt.setShape(0.5F - w2, 0.5F - w1, 0.0F, 0.5F + w2, 0.5F + w1, h);
        } else if (dir == 2) {
            tt.setShape(1.0F - h, 0.5F - w1, 0.5F - w2, 1.0F, 0.5F + w1, 0.5F + w2);
        } else if (dir == 1) {
            tt.setShape(0.0F, 0.5F - w1, 0.5F - w2, h, 0.5F + w1, 0.5F + w2);
        }

        this.tesselateBlockInWorld(tt, x, y, z);
        if (!hadFixed) {
            this.fixedTexture = null;
        }

        this.useLight(tt.getLightColor(this.level, x, y, z));
        t.color(1.0F, 1.0F, 1.0F);
        Icon tex = tt.getTexture(0);
        if (this.fixedTexture != null) {
            tex = this.fixedTexture;
        }

        float u0 = tex.getU(0.0);
        float u1 = tex.getU(15.99F);
        float v0 = tex.getV(0.0);
        float v1 = tex.getV(15.99F);
        Vec3[] corners = new Vec3[8];
        float xv = 0.0625F;
        float zv = 0.0625F;
        float yv = 0.625F;
        corners[0] = Vec3.newPermanent(-xv, 0.0, -zv);
        corners[1] = Vec3.newPermanent(xv, 0.0, -zv);
        corners[2] = Vec3.newPermanent(xv, 0.0, zv);
        corners[3] = Vec3.newPermanent(-xv, 0.0, zv);
        corners[4] = Vec3.newPermanent(-xv, yv, -zv);
        corners[5] = Vec3.newPermanent(xv, yv, -zv);
        corners[6] = Vec3.newPermanent(xv, yv, zv);
        corners[7] = Vec3.newPermanent(-xv, yv, zv);

        for (int i = 0; i < 8; i++) {
            if (flipped) {
                corners[i].z -= 0.0625;
                corners[i].xRot((float) Math.PI * 2.0F / 9.0F);
            } else {
                corners[i].z += 0.0625;
                corners[i].xRot((float) -Math.PI * 2.0F / 9.0F);
            }

            if (dir == 6) {
                corners[i].yRot((float) (Math.PI / 2));
            }

            if (dir < 5) {
                corners[i].y -= 0.375;
                corners[i].xRot((float) (Math.PI / 2));
                if (dir == 4) {
                    corners[i].yRot(0.0F);
                }

                if (dir == 3) {
                    corners[i].yRot((float) Math.PI);
                }

                if (dir == 2) {
                    corners[i].yRot((float) (Math.PI / 2));
                }

                if (dir == 1) {
                    corners[i].yRot((float) (-Math.PI / 2));
                }

                corners[i].x += x + 0.5;
                corners[i].y += y + 0.5F;
                corners[i].z += z + 0.5;
            } else {
                corners[i].x += x + 0.5;
                corners[i].y += y + 0.125F;
                corners[i].z += z + 0.5;
            }
        }

        Vec3 c0 = null;
        Vec3 c1 = null;
        Vec3 c2 = null;
        Vec3 c3 = null;

        for (int i = 0; i < 6; i++) {
            if (i == 0) {
                u0 = tex.getU(7);
                u1 = tex.getU(9 - 0.01F);
                v0 = tex.getV(6);
                v1 = tex.getV(8 - 0.01F);
            } else if (i == 2) {
                u0 = tex.getU(7);
                u1 = tex.getU(9 - 0.01F);
                v0 = tex.getV(6);
                v1 = tex.getV(16 - 0.01F);
            }

            if (i == 0) {
                c0 = corners[0];
                c1 = corners[1];
                c2 = corners[2];
                c3 = corners[3];
            } else if (i == 1) {
                c0 = corners[7];
                c1 = corners[6];
                c2 = corners[5];
                c3 = corners[4];
            } else if (i == 2) {
                c0 = corners[1];
                c1 = corners[0];
                c2 = corners[4];
                c3 = corners[5];
            } else if (i == 3) {
                c0 = corners[2];
                c1 = corners[1];
                c2 = corners[5];
                c3 = corners[6];
            } else if (i == 4) {
                c0 = corners[3];
                c1 = corners[2];
                c2 = corners[6];
                c3 = corners[7];
            } else if (i == 5) {
                c0 = corners[0];
                c1 = corners[3];
                c2 = corners[7];
                c3 = corners[4];
            }

            quadNormal(c0.x, c0.y, c0.z, c1.x, c1.y, c1.z, c2.x, c2.y, c2.z);
            t.vertexUV(c0.x, c0.y, c0.z, u0, v1);
            t.vertexUV(c1.x, c1.y, c1.z, u1, v1);
            t.vertexUV(c2.x, c2.y, c2.z, u1, v0);
            t.vertexUV(c3.x, c3.y, c3.z, u0, v0);
        }

        return true;
    }

    public boolean tesselateFireInWorld(Tile tt, int x, int y, int z) {
        Tesselator t = this.t;
        Icon tex = ((FireTile)tt).getLayerIcon(0);
        Icon tex2 = ((FireTile)tt).getLayerIcon(1);
        if (this.fixedTexture != null) {
            tex = this.fixedTexture;
            tex2 = this.fixedTexture;
        }

        this.useLight(LightColor.glowing(tt.getLightColor(this.level, x, y, z), Tile.lightEmission[tt.id]));
        t.color(1.0F, 1.0F, 1.0F);
        double u0 = tex.getU(0.0);
        double u1 = tex.getU(15.99F);
        double v0 = tex.getV(0.0);
        double v1 = tex.getV(15.99F);
        float h = 1.4F;
        if (!this.level.isSolidTile(x, y - 1, z) && !Tile.fire.canBurn(this.level, x, y - 1, z)) {
            float r = 0.2F;
            float yo = 0.0625F;
            if ((x + y + z & 1) == 1) {
                u0 = tex2.getU(0.0);
                u1 = tex2.getU(15.99F);
                v0 = tex2.getV(0.0);
                v1 = tex2.getV(15.99F);
            }

            if ((x / 2 + y / 2 + z / 2 & 1) == 1) {
                double tmp = u1;
                u1 = u0;
                u0 = tmp;
            }

            if (Tile.fire.canBurn(this.level, x - 1, y, z)) {
                t.vertexUV(x + r, y + h + yo, z + 1, u1, v0);
                t.vertexUV(x + 0, y + 0 + yo, z + 1, u1, v1);
                t.vertexUV(x + 0, y + 0 + yo, z + 0, u0, v1);
                t.vertexUV(x + r, y + h + yo, z + 0, u0, v0);
                t.vertexUV(x + r, y + h + yo, z + 0, u0, v0);
                t.vertexUV(x + 0, y + 0 + yo, z + 0, u0, v1);
                t.vertexUV(x + 0, y + 0 + yo, z + 1, u1, v1);
                t.vertexUV(x + r, y + h + yo, z + 1, u1, v0);
            }

            if (Tile.fire.canBurn(this.level, x + 1, y, z)) {
                t.vertexUV(x + 1 - r, y + h + yo, z + 0, u0, v0);
                t.vertexUV(x + 1 - 0, y + 0 + yo, z + 0, u0, v1);
                t.vertexUV(x + 1 - 0, y + 0 + yo, z + 1, u1, v1);
                t.vertexUV(x + 1 - r, y + h + yo, z + 1, u1, v0);
                t.vertexUV(x + 1 - r, y + h + yo, z + 1, u1, v0);
                t.vertexUV(x + 1 - 0, y + 0 + yo, z + 1, u1, v1);
                t.vertexUV(x + 1 - 0, y + 0 + yo, z + 0, u0, v1);
                t.vertexUV(x + 1 - r, y + h + yo, z + 0, u0, v0);
            }

            if (Tile.fire.canBurn(this.level, x, y, z - 1)) {
                t.vertexUV(x + 0, y + h + yo, z + r, u1, v0);
                t.vertexUV(x + 0, y + 0 + yo, z + 0, u1, v1);
                t.vertexUV(x + 1, y + 0 + yo, z + 0, u0, v1);
                t.vertexUV(x + 1, y + h + yo, z + r, u0, v0);
                t.vertexUV(x + 1, y + h + yo, z + r, u0, v0);
                t.vertexUV(x + 1, y + 0 + yo, z + 0, u0, v1);
                t.vertexUV(x + 0, y + 0 + yo, z + 0, u1, v1);
                t.vertexUV(x + 0, y + h + yo, z + r, u1, v0);
            }

            if (Tile.fire.canBurn(this.level, x, y, z + 1)) {
                t.vertexUV(x + 1, y + h + yo, z + 1 - r, u0, v0);
                t.vertexUV(x + 1, y + 0 + yo, z + 1 - 0, u0, v1);
                t.vertexUV(x + 0, y + 0 + yo, z + 1 - 0, u1, v1);
                t.vertexUV(x + 0, y + h + yo, z + 1 - r, u1, v0);
                t.vertexUV(x + 0, y + h + yo, z + 1 - r, u1, v0);
                t.vertexUV(x + 0, y + 0 + yo, z + 1 - 0, u1, v1);
                t.vertexUV(x + 1, y + 0 + yo, z + 1 - 0, u0, v1);
                t.vertexUV(x + 1, y + h + yo, z + 1 - r, u0, v0);
            }

            if (Tile.fire.canBurn(this.level, x, y + 1, z)) {
                double x0 = x + 0.5 + 0.5;
                double x1 = x + 0.5 - 0.5;
                double z0 = z + 0.5 + 0.5;
                double z1 = z + 0.5 - 0.5;
                double x0_ = x + 0.5 - 0.5;
                double x1_ = x + 0.5 + 0.5;
                double z0_ = z + 0.5 - 0.5;
                double z1_ = z + 0.5 + 0.5;
                u0 = tex.getU(0.0);
                u1 = tex.getU(15.99F);
                v0 = tex.getV(0.0);
                v1 = tex.getV(15.99F);
                y++;
                h = -0.2F;
                if ((x + y + z & 1) == 0) {
                    t.vertexUV(x0_, y + h, z + 0, u1, v0);
                    t.vertexUV(x0, y + 0, z + 0, u1, v1);
                    t.vertexUV(x0, y + 0, z + 1, u0, v1);
                    t.vertexUV(x0_, y + h, z + 1, u0, v0);
                    u0 = tex2.getU(0.0);
                    u1 = tex2.getU(15.99F);
                    v0 = tex2.getV(0.0);
                    v1 = tex2.getV(15.99F);
                    t.vertexUV(x1_, y + h, z + 1, u1, v0);
                    t.vertexUV(x1, y + 0, z + 1, u1, v1);
                    t.vertexUV(x1, y + 0, z + 0, u0, v1);
                    t.vertexUV(x1_, y + h, z + 0, u0, v0);
                } else {
                    t.vertexUV(x + 0, y + h, z1_, u1, v0);
                    t.vertexUV(x + 0, y + 0, z1, u1, v1);
                    t.vertexUV(x + 1, y + 0, z1, u0, v1);
                    t.vertexUV(x + 1, y + h, z1_, u0, v0);
                    u0 = tex2.getU(0.0);
                    u1 = tex2.getU(15.99F);
                    v0 = tex2.getV(0.0);
                    v1 = tex2.getV(15.99F);
                    t.vertexUV(x + 1, y + h, z0_, u1, v0);
                    t.vertexUV(x + 1, y + 0, z0, u1, v1);
                    t.vertexUV(x + 0, y + 0, z0, u0, v1);
                    t.vertexUV(x + 0, y + h, z0_, u0, v0);
                }
            }
        } else {
            double x0 = x + 0.5 + 0.2;
            double x1 = x + 0.5 - 0.2;
            double z0 = z + 0.5 + 0.2;
            double z1 = z + 0.5 - 0.2;
            double x0_ = x + 0.5 - 0.3;
            double x1_ = x + 0.5 + 0.3;
            double z0_ = z + 0.5 - 0.3;
            double z1_ = z + 0.5 + 0.3;
            t.vertexUV(x0_, y + h, z + 1, u1, v0);
            t.vertexUV(x0, y + 0, z + 1, u1, v1);
            t.vertexUV(x0, y + 0, z + 0, u0, v1);
            t.vertexUV(x0_, y + h, z + 0, u0, v0);
            t.vertexUV(x1_, y + h, z + 0, u1, v0);
            t.vertexUV(x1, y + 0, z + 0, u1, v1);
            t.vertexUV(x1, y + 0, z + 1, u0, v1);
            t.vertexUV(x1_, y + h, z + 1, u0, v0);
            u0 = tex2.getU(0.0);
            u1 = tex2.getU(15.99F);
            v0 = tex2.getV(0.0);
            v1 = tex2.getV(15.99F);
            t.vertexUV(x + 1, y + h, z1_, u1, v0);
            t.vertexUV(x + 1, y + 0, z1, u1, v1);
            t.vertexUV(x + 0, y + 0, z1, u0, v1);
            t.vertexUV(x + 0, y + h, z1_, u0, v0);
            t.vertexUV(x + 0, y + h, z0_, u1, v0);
            t.vertexUV(x + 0, y + 0, z0, u1, v1);
            t.vertexUV(x + 1, y + 0, z0, u0, v1);
            t.vertexUV(x + 1, y + h, z0_, u0, v0);
            x0 = x + 0.5 - 0.5;
            x1 = x + 0.5 + 0.5;
            z0 = z + 0.5 - 0.5;
            z1 = z + 0.5 + 0.5;
            x0_ = x + 0.5 - 0.4;
            x1_ = x + 0.5 + 0.4;
            z0_ = z + 0.5 - 0.4;
            z1_ = z + 0.5 + 0.4;
            t.vertexUV(x0_, y + h, z + 0, u0, v0);
            t.vertexUV(x0, y + 0, z + 0, u0, v1);
            t.vertexUV(x0, y + 0, z + 1, u1, v1);
            t.vertexUV(x0_, y + h, z + 1, u1, v0);
            t.vertexUV(x1_, y + h, z + 1, u0, v0);
            t.vertexUV(x1, y + 0, z + 1, u0, v1);
            t.vertexUV(x1, y + 0, z + 0, u1, v1);
            t.vertexUV(x1_, y + h, z + 0, u1, v0);
            u0 = tex.getU(0.0);
            u1 = tex.getU(15.99F);
            v0 = tex.getV(0.0);
            v1 = tex.getV(15.99F);
            t.vertexUV(x + 0, y + h, z1_, u0, v0);
            t.vertexUV(x + 0, y + 0, z1, u0, v1);
            t.vertexUV(x + 1, y + 0, z1, u1, v1);
            t.vertexUV(x + 1, y + h, z1_, u1, v0);
            t.vertexUV(x + 1, y + h, z0_, u0, v0);
            t.vertexUV(x + 1, y + 0, z0, u0, v1);
            t.vertexUV(x + 0, y + 0, z0, u1, v1);
            t.vertexUV(x + 0, y + h, z0_, u1, v0);
        }

        return true;
    }

    public boolean tesselateDustInWorld(Tile tt, int x, int y, int z) {
        Tesselator t = this.t;
        RedStoneDustTile dust = (RedStoneDustTile)tt;
        int data = this.level.getData(x, y, z);
        Icon cross = dust.getTexture(1, data);
        Icon line = dust.getLineIcon();
        Icon crossOverlay = dust.getCrossOverlayIcon();
        Icon lineOverlay = dust.getLineOverlayIcon();
        if (this.fixedTexture != null) {
            cross = this.fixedTexture;
            line = this.fixedTexture;
            crossOverlay = this.fixedTexture;
            lineOverlay = this.fixedTexture;
        }

        // Powered dust gives a faint light of its own, and glows a little.
        int light = LightColor.max(tt.getLightColor(this.level, x, y, z), LightColor.pack(0, data / 2));
        this.useLight(LightColor.glowing(light, data / 3));
        t.normal(0.0F, 1.0F, 0.0F);
        float pow = data / 15.0F;
        float red = pow * 0.6F + 0.4F;
        if (data == 0) {
            red = 0.3F;
        }

        float green = pow * pow * 0.7F - 0.5F;
        float blue = pow * pow * 0.6F - 0.7F;
        if (green < 0.0F) {
            green = 0.0F;
        }

        if (blue < 0.0F) {
            blue = 0.0F;
        }

        t.color(red, green, blue);
        boolean w = RedStoneDustTile.shouldConnectTo(this.level, x - 1, y, z, 1)
            || !this.level.isSolidTile(x - 1, y, z) && RedStoneDustTile.shouldConnectTo(this.level, x - 1, y - 1, z, -1);
        boolean e = RedStoneDustTile.shouldConnectTo(this.level, x + 1, y, z, 3)
            || !this.level.isSolidTile(x + 1, y, z) && RedStoneDustTile.shouldConnectTo(this.level, x + 1, y - 1, z, -1);
        boolean n = RedStoneDustTile.shouldConnectTo(this.level, x, y, z - 1, 2)
            || !this.level.isSolidTile(x, y, z - 1) && RedStoneDustTile.shouldConnectTo(this.level, x, y - 1, z - 1, -1);
        boolean s = RedStoneDustTile.shouldConnectTo(this.level, x, y, z + 1, 0)
            || !this.level.isSolidTile(x, y, z + 1) && RedStoneDustTile.shouldConnectTo(this.level, x, y - 1, z + 1, -1);
        if (!this.level.isSolidTile(x, y + 1, z)) {
            if (this.level.isSolidTile(x - 1, y, z) && RedStoneDustTile.shouldConnectTo(this.level, x - 1, y + 1, z, -1)) {
                w = true;
            }

            if (this.level.isSolidTile(x + 1, y, z) && RedStoneDustTile.shouldConnectTo(this.level, x + 1, y + 1, z, -1)) {
                e = true;
            }

            if (this.level.isSolidTile(x, y, z - 1) && RedStoneDustTile.shouldConnectTo(this.level, x, y + 1, z - 1, -1)) {
                n = true;
            }

            if (this.level.isSolidTile(x, y, z + 1) && RedStoneDustTile.shouldConnectTo(this.level, x, y + 1, z + 1, -1)) {
                s = true;
            }
        }

        float x0 = x + 0;
        float x1 = x + 1;
        float o = z + 0;
        float z1 = z + 1;
        byte pic = 0;
        if ((w || e) && !n && !s) {
            pic = 1;
        }

        if ((n || s) && !e && !w) {
            pic = 2;
        }

        // Texel bounds of the part of the texture to draw; a crossing is cut back by 5 texels on unconnected sides.
        double uLo = 0.0;
        double uHi = 15.99F;
        double vLo = 0.0;
        double vHi = 15.99F;
        if (pic == 0 && (e || n || s || w)) {
            if (!w) {
                x0 += 0.3125F;
                uLo += 5.0;
            }

            if (!e) {
                x1 -= 0.3125F;
                uHi -= 5.0;
            }

            if (!n) {
                o += 0.3125F;
                vLo += 5.0;
            }

            if (!s) {
                z1 -= 0.3125F;
                vHi -= 5.0;
            }
        }

        Icon tex = pic == 0 ? cross : line;
        Icon overlay = pic == 0 ? crossOverlay : lineOverlay;
        double u0 = tex.getU(uLo);
        double u1 = tex.getU(uHi);
        double v0 = tex.getV(vLo);
        double v1 = tex.getV(vHi);
        double ou0 = overlay.getU(uLo);
        double ou1 = overlay.getU(uHi);
        double ov0 = overlay.getV(vLo);
        double ov1 = overlay.getV(vHi);
        if (pic != 2) {
            t.vertexUV(x1, y + 0.015625F, z1, u1, v1);
            t.vertexUV(x1, y + 0.015625F, o, u1, v0);
            t.vertexUV(x0, y + 0.015625F, o, u0, v0);
            t.vertexUV(x0, y + 0.015625F, z1, u0, v1);
            t.color(1.0F, 1.0F, 1.0F);
            t.vertexUV(x1, y + 0.015625F, z1, ou1, ov1);
            t.vertexUV(x1, y + 0.015625F, o, ou1, ov0);
            t.vertexUV(x0, y + 0.015625F, o, ou0, ov0);
            t.vertexUV(x0, y + 0.015625F, z1, ou0, ov1);
        } else {
            t.vertexUV(x1, y + 0.015625F, z1, u1, v1);
            t.vertexUV(x1, y + 0.015625F, o, u0, v1);
            t.vertexUV(x0, y + 0.015625F, o, u0, v0);
            t.vertexUV(x0, y + 0.015625F, z1, u1, v0);
            t.color(1.0F, 1.0F, 1.0F);
            t.vertexUV(x1, y + 0.015625F, z1, ou1, ov1);
            t.vertexUV(x1, y + 0.015625F, o, ou0, ov1);
            t.vertexUV(x0, y + 0.015625F, o, ou0, ov0);
            t.vertexUV(x0, y + 0.015625F, z1, ou1, ov0);
        }

        if (!this.level.isSolidTile(x, y + 1, z)) {
            u0 = line.getU(0.0);
            u1 = line.getU(15.99F);
            v0 = line.getV(0.0);
            v1 = line.getV(15.99F);
            ou0 = lineOverlay.getU(0.0);
            ou1 = lineOverlay.getU(15.99F);
            ov0 = lineOverlay.getV(0.0);
            ov1 = lineOverlay.getV(15.99F);
            if (this.level.isSolidTile(x - 1, y, z) && this.level.getTile(x - 1, y + 1, z) == Tile.redStoneDust.id) {
                t.normal(1.0F, 0.0F, 0.0F);
                t.color(red, green, blue);
                t.vertexUV(x + 0.015625F, y + 1 + 0.021875F, z + 1, u1, v0);
                t.vertexUV(x + 0.015625F, y + 0, z + 1, u0, v0);
                t.vertexUV(x + 0.015625F, y + 0, z + 0, u0, v1);
                t.vertexUV(x + 0.015625F, y + 1 + 0.021875F, z + 0, u1, v1);
                t.color(1.0F, 1.0F, 1.0F);
                t.vertexUV(x + 0.015625F, y + 1 + 0.021875F, z + 1, ou1, ov0);
                t.vertexUV(x + 0.015625F, y + 0, z + 1, ou0, ov0);
                t.vertexUV(x + 0.015625F, y + 0, z + 0, ou0, ov1);
                t.vertexUV(x + 0.015625F, y + 1 + 0.021875F, z + 0, ou1, ov1);
            }

            if (this.level.isSolidTile(x + 1, y, z) && this.level.getTile(x + 1, y + 1, z) == Tile.redStoneDust.id) {
                t.normal(-1.0F, 0.0F, 0.0F);
                t.color(red, green, blue);
                t.vertexUV(x + 1 - 0.015625F, y + 0, z + 1, u0, v1);
                t.vertexUV(x + 1 - 0.015625F, y + 1 + 0.021875F, z + 1, u1, v1);
                t.vertexUV(x + 1 - 0.015625F, y + 1 + 0.021875F, z + 0, u1, v0);
                t.vertexUV(x + 1 - 0.015625F, y + 0, z + 0, u0, v0);
                t.color(1.0F, 1.0F, 1.0F);
                t.vertexUV(x + 1 - 0.015625F, y + 0, z + 1, ou0, ov1);
                t.vertexUV(x + 1 - 0.015625F, y + 1 + 0.021875F, z + 1, ou1, ov1);
                t.vertexUV(x + 1 - 0.015625F, y + 1 + 0.021875F, z + 0, ou1, ov0);
                t.vertexUV(x + 1 - 0.015625F, y + 0, z + 0, ou0, ov0);
            }

            if (this.level.isSolidTile(x, y, z - 1) && this.level.getTile(x, y + 1, z - 1) == Tile.redStoneDust.id) {
                t.normal(0.0F, 0.0F, 1.0F);
                t.color(red, green, blue);
                t.vertexUV(x + 1, y + 0, z + 0.015625F, u0, v1);
                t.vertexUV(x + 1, y + 1 + 0.021875F, z + 0.015625F, u1, v1);
                t.vertexUV(x + 0, y + 1 + 0.021875F, z + 0.015625F, u1, v0);
                t.vertexUV(x + 0, y + 0, z + 0.015625F, u0, v0);
                t.color(1.0F, 1.0F, 1.0F);
                t.vertexUV(x + 1, y + 0, z + 0.015625F, ou0, ov1);
                t.vertexUV(x + 1, y + 1 + 0.021875F, z + 0.015625F, ou1, ov1);
                t.vertexUV(x + 0, y + 1 + 0.021875F, z + 0.015625F, ou1, ov0);
                t.vertexUV(x + 0, y + 0, z + 0.015625F, ou0, ov0);
            }

            if (this.level.isSolidTile(x, y, z + 1) && this.level.getTile(x, y + 1, z + 1) == Tile.redStoneDust.id) {
                t.normal(0.0F, 0.0F, -1.0F);
                t.color(red, green, blue);
                t.vertexUV(x + 1, y + 1 + 0.021875F, z + 1 - 0.015625F, u1, v0);
                t.vertexUV(x + 1, y + 0, z + 1 - 0.015625F, u0, v0);
                t.vertexUV(x + 0, y + 0, z + 1 - 0.015625F, u0, v1);
                t.vertexUV(x + 0, y + 1 + 0.021875F, z + 1 - 0.015625F, u1, v1);
                t.color(1.0F, 1.0F, 1.0F);
                t.vertexUV(x + 1, y + 1 + 0.021875F, z + 1 - 0.015625F, ou1, ov0);
                t.vertexUV(x + 1, y + 0, z + 1 - 0.015625F, ou0, ov0);
                t.vertexUV(x + 0, y + 0, z + 1 - 0.015625F, ou0, ov1);
                t.vertexUV(x + 0, y + 1 + 0.021875F, z + 1 - 0.015625F, ou1, ov1);
            }
        }

        return true;
    }

    public boolean tesselateRailInWorld(RailTile railTile, int x, int y, int z) {
        Tesselator t = this.t;
        int data = this.level.getData(x, y, z);
        Icon tex = railTile.getTexture(0, data);
        if (this.fixedTexture != null) {
            tex = this.fixedTexture;
        }

        if (railTile.isStraightOnly()) {
            data &= 7;
        }

        this.useLight(railTile.getLightColor(this.level, x, y, z));
        t.color(1.0F, 1.0F, 1.0F);
        double u0 = tex.getU(0.0);
        double u1 = tex.getU(15.99F);
        double v0 = tex.getV(0.0);
        double v1 = tex.getV(15.99F);
        float r = 0.0625F;
        float x0 = x + 1;
        float x1 = x + 1;
        float x2 = x + 0;
        float x3 = x + 0;
        float z0 = z + 0;
        float z1 = z + 1;
        float z2 = z + 1;
        float z3 = z + 0;
        float y0 = y + r;
        float y1 = y + r;
        float y2 = y + r;
        float y3 = y + r;
        if (data == 1 || data == 2 || data == 3 || data == 7) {
            x0 = x3 = x + 1;
            x1 = x2 = x + 0;
            z0 = z1 = z + 1;
            z2 = z3 = z + 0;
        } else if (data == 8) {
            x0 = x1 = x + 0;
            x2 = x3 = x + 1;
            z0 = z3 = z + 1;
            z1 = z2 = z + 0;
        } else if (data == 9) {
            x0 = x3 = x + 0;
            x1 = x2 = x + 1;
            z0 = z1 = z + 0;
            z2 = z3 = z + 1;
        }

        if (data == 2 || data == 4) {
            y0++;
            y3++;
        } else if (data == 3 || data == 5) {
            y1++;
            y2++;
        }

        // Both sides of the sheet are lit as its upper side.
        quadNormal(x3, y3, z3, x2, y2, z2, x1, y1, z1);
        t.vertexUV(x0, y0, z0, u1, v0);
        t.vertexUV(x1, y1, z1, u1, v1);
        t.vertexUV(x2, y2, z2, u0, v1);
        t.vertexUV(x3, y3, z3, u0, v0);
        t.vertexUV(x3, y3, z3, u0, v0);
        t.vertexUV(x2, y2, z2, u0, v1);
        t.vertexUV(x1, y1, z1, u1, v1);
        t.vertexUV(x0, y0, z0, u1, v0);
        return true;
    }

    public boolean tesselateLadderInWorld(Tile tt, int x, int y, int z) {
        Tesselator t = this.t;
        Icon tex = tt.getTexture(0);
        if (this.fixedTexture != null) {
            tex = this.fixedTexture;
        }

        this.useLight(tt.getLightColor(this.level, x, y, z));
        t.color(1.0F, 1.0F, 1.0F);
        double u0 = tex.getU(0.0);
        double u1 = tex.getU(15.99F);
        double v0 = tex.getV(0.0);
        double v1 = tex.getV(15.99F);
        int face = this.level.getData(x, y, z);
        faceNormal(face);
        float o = 0.0F;
        float r = 0.05F;
        if (face == 5) {
            t.vertexUV(x + r, y + 1 + o, z + 1 + o, u0, v0);
            t.vertexUV(x + r, y + 0 - o, z + 1 + o, u0, v1);
            t.vertexUV(x + r, y + 0 - o, z + 0 - o, u1, v1);
            t.vertexUV(x + r, y + 1 + o, z + 0 - o, u1, v0);
        }

        if (face == 4) {
            t.vertexUV(x + 1 - r, y + 0 - o, z + 1 + o, u1, v1);
            t.vertexUV(x + 1 - r, y + 1 + o, z + 1 + o, u1, v0);
            t.vertexUV(x + 1 - r, y + 1 + o, z + 0 - o, u0, v0);
            t.vertexUV(x + 1 - r, y + 0 - o, z + 0 - o, u0, v1);
        }

        if (face == 3) {
            t.vertexUV(x + 1 + o, y + 0 - o, z + r, u1, v1);
            t.vertexUV(x + 1 + o, y + 1 + o, z + r, u1, v0);
            t.vertexUV(x + 0 - o, y + 1 + o, z + r, u0, v0);
            t.vertexUV(x + 0 - o, y + 0 - o, z + r, u0, v1);
        }

        if (face == 2) {
            t.vertexUV(x + 1 + o, y + 1 + o, z + 1 - r, u0, v0);
            t.vertexUV(x + 1 + o, y + 0 - o, z + 1 - r, u0, v1);
            t.vertexUV(x + 0 - o, y + 0 - o, z + 1 - r, u1, v1);
            t.vertexUV(x + 0 - o, y + 1 + o, z + 1 - r, u1, v0);
        }

        return true;
    }

    public boolean tesselateCrossInWorld(Tile tt, int x, int y, int z) {
        Tesselator t = this.t;
        this.useLight(LightColor.glowing(tt.getLightColor(this.level, x, y, z), Tile.lightEmission[tt.id]));
        int col = tt.getColor(this.level, x, y, z);
        float r = (col >> 16 & 0xFF) / 255.0F;
        float g = (col >> 8 & 0xFF) / 255.0F;
        float b = (col & 0xFF) / 255.0F;
        if (GameRenderer.anaglyph3d) {
            float rr = (r * 30.0F + g * 59.0F + b * 11.0F) / 100.0F;
            float gg = (r * 30.0F + g * 70.0F) / 100.0F;
            float bb = (r * 30.0F + b * 70.0F) / 100.0F;
            r = rr;
            g = gg;
            b = bb;
        }

        t.color(r, g, b);
        double xt = x;
        double yt = y;
        double zt = z;
        // By id, not by the object: a chunk built on another thread draws with a copy of the block.
        if (tt.id == Tile.tallgrass.id) {
            long seed = x * 3129871 ^ z * 116129781L ^ y;
            seed = seed * seed * 42317861L + seed * 11L;
            xt += ((float)(seed >> 16 & 15L) / 15.0F - 0.5) * 0.5;
            yt += ((float)(seed >> 20 & 15L) / 15.0F - 1.0) * 0.2;
            zt += ((float)(seed >> 24 & 15L) / 15.0F - 0.5) * 0.5;
        }

        this.tesselateCrossTexture(tt, this.level.getData(x, y, z), xt, yt, zt);
        return true;
    }

    public boolean tesselateRowInWorld(Tile tt, int x, int y, int z) {
        Tesselator t = this.t;
        this.useLight(tt.getLightColor(this.level, x, y, z));
        t.color(1.0F, 1.0F, 1.0F);
        this.tesselateRowTexture(tt, this.level.getData(x, y, z), x, y - 0.0625F, z);
        return true;
    }

    public void tesselateTorch(Tile tt, double x, double y, double z, double xxa, double zza) {
        Tesselator t = this.t;
        Icon tex = tt.getTexture(0);
        if (this.fixedTexture != null) {
            tex = this.fixedTexture;
        }

        float u0 = tex.getU(0.0);
        float u1 = tex.getU(15.99F);
        float v0 = tex.getV(0.0);
        float v1 = tex.getV(15.99F);
        double uc0 = tex.getU(7.0);
        double vc0 = tex.getV(6.0);
        double uc1 = tex.getU(9.0);
        double vc1 = tex.getV(8.0);
        x += 0.5;
        z += 0.5;
        double x0 = x - 0.5;
        double x1 = x + 0.5;
        double z0 = z - 0.5;
        double z1 = z + 0.5;
        double r = 0.0625;
        double h = 0.625;
        t.vertexUV(x + xxa * (1.0 - h) - r, y + h, z + zza * (1.0 - h) - r, uc0, vc0);
        t.vertexUV(x + xxa * (1.0 - h) - r, y + h, z + zza * (1.0 - h) + r, uc0, vc1);
        t.vertexUV(x + xxa * (1.0 - h) + r, y + h, z + zza * (1.0 - h) + r, uc1, vc1);
        t.vertexUV(x + xxa * (1.0 - h) + r, y + h, z + zza * (1.0 - h) - r, uc1, vc0);
        t.vertexUV(x - r, y + 1.0, z0, u0, v0);
        t.vertexUV(x - r + xxa, y + 0.0, z0 + zza, u0, v1);
        t.vertexUV(x - r + xxa, y + 0.0, z1 + zza, u1, v1);
        t.vertexUV(x - r, y + 1.0, z1, u1, v0);
        t.vertexUV(x + r, y + 1.0, z1, u0, v0);
        t.vertexUV(x + xxa + r, y + 0.0, z1 + zza, u0, v1);
        t.vertexUV(x + xxa + r, y + 0.0, z0 + zza, u1, v1);
        t.vertexUV(x + r, y + 1.0, z0, u1, v0);
        t.vertexUV(x0, y + 1.0, z + r, u0, v0);
        t.vertexUV(x0 + xxa, y + 0.0, z + r + zza, u0, v1);
        t.vertexUV(x1 + xxa, y + 0.0, z + r + zza, u1, v1);
        t.vertexUV(x1, y + 1.0, z + r, u1, v0);
        t.vertexUV(x1, y + 1.0, z - r, u0, v0);
        t.vertexUV(x1 + xxa, y + 0.0, z - r + zza, u0, v1);
        t.vertexUV(x0 + xxa, y + 0.0, z - r + zza, u1, v1);
        t.vertexUV(x0, y + 1.0, z - r, u1, v0);
    }

    public void tesselateCrossTexture(Tile tt, int data, double x, double y, double z) {
        Tesselator t = this.t;
        Icon tex = tt.getTexture(0, data);
        if (this.fixedTexture != null) {
            tex = this.fixedTexture;
        }

        double u0 = tex.getU(0.0);
        double u1 = tex.getU(15.99F);
        double v0 = tex.getV(0.0);
        double v1 = tex.getV(15.99F);
        double x0 = x + 0.5 - 0.45F;
        double x1 = x + 0.5 + 0.45F;
        double z0 = z + 0.5 - 0.45F;
        double z1 = z + 0.5 + 0.45F;
        t.vertexUV(x0, y + 1.0, z0, u0, v0);
        t.vertexUV(x0, y + 0.0, z0, u0, v1);
        t.vertexUV(x1, y + 0.0, z1, u1, v1);
        t.vertexUV(x1, y + 1.0, z1, u1, v0);
        t.vertexUV(x1, y + 1.0, z1, u0, v0);
        t.vertexUV(x1, y + 0.0, z1, u0, v1);
        t.vertexUV(x0, y + 0.0, z0, u1, v1);
        t.vertexUV(x0, y + 1.0, z0, u1, v0);
        t.vertexUV(x0, y + 1.0, z1, u0, v0);
        t.vertexUV(x0, y + 0.0, z1, u0, v1);
        t.vertexUV(x1, y + 0.0, z0, u1, v1);
        t.vertexUV(x1, y + 1.0, z0, u1, v0);
        t.vertexUV(x1, y + 1.0, z0, u0, v0);
        t.vertexUV(x1, y + 0.0, z0, u0, v1);
        t.vertexUV(x0, y + 0.0, z1, u1, v1);
        t.vertexUV(x0, y + 1.0, z1, u1, v0);
    }

    public void tesselateRowTexture(Tile tt, int data, double x, double y, double z) {
        Tesselator t = this.t;
        Icon tex = tt.getTexture(0, data);
        if (this.fixedTexture != null) {
            tex = this.fixedTexture;
        }

        double u0 = tex.getU(0.0);
        double u1 = tex.getU(15.99F);
        double v0 = tex.getV(0.0);
        double v1 = tex.getV(15.99F);
        double x0 = x + 0.5 - 0.25;
        double x1 = x + 0.5 + 0.25;
        double z0 = z + 0.5 - 0.5;
        double z1 = z + 0.5 + 0.5;
        t.vertexUV(x0, y + 1.0, z0, u0, v0);
        t.vertexUV(x0, y + 0.0, z0, u0, v1);
        t.vertexUV(x0, y + 0.0, z1, u1, v1);
        t.vertexUV(x0, y + 1.0, z1, u1, v0);
        t.vertexUV(x0, y + 1.0, z1, u0, v0);
        t.vertexUV(x0, y + 0.0, z1, u0, v1);
        t.vertexUV(x0, y + 0.0, z0, u1, v1);
        t.vertexUV(x0, y + 1.0, z0, u1, v0);
        t.vertexUV(x1, y + 1.0, z1, u0, v0);
        t.vertexUV(x1, y + 0.0, z1, u0, v1);
        t.vertexUV(x1, y + 0.0, z0, u1, v1);
        t.vertexUV(x1, y + 1.0, z0, u1, v0);
        t.vertexUV(x1, y + 1.0, z0, u0, v0);
        t.vertexUV(x1, y + 0.0, z0, u0, v1);
        t.vertexUV(x1, y + 0.0, z1, u1, v1);
        t.vertexUV(x1, y + 1.0, z1, u1, v0);
        x0 = x + 0.5 - 0.5;
        x1 = x + 0.5 + 0.5;
        z0 = z + 0.5 - 0.25;
        z1 = z + 0.5 + 0.25;
        t.vertexUV(x0, y + 1.0, z0, u0, v0);
        t.vertexUV(x0, y + 0.0, z0, u0, v1);
        t.vertexUV(x1, y + 0.0, z0, u1, v1);
        t.vertexUV(x1, y + 1.0, z0, u1, v0);
        t.vertexUV(x1, y + 1.0, z0, u0, v0);
        t.vertexUV(x1, y + 0.0, z0, u0, v1);
        t.vertexUV(x0, y + 0.0, z0, u1, v1);
        t.vertexUV(x0, y + 1.0, z0, u1, v0);
        t.vertexUV(x1, y + 1.0, z1, u0, v0);
        t.vertexUV(x1, y + 0.0, z1, u0, v1);
        t.vertexUV(x0, y + 0.0, z1, u1, v1);
        t.vertexUV(x0, y + 1.0, z1, u1, v0);
        t.vertexUV(x0, y + 1.0, z1, u0, v0);
        t.vertexUV(x0, y + 0.0, z1, u0, v1);
        t.vertexUV(x1, y + 0.0, z1, u1, v1);
        t.vertexUV(x1, y + 1.0, z1, u1, v0);
    }

    public boolean tesselateWaterInWorld(Tile tt, int x, int y, int z) {
        Tesselator t = this.t;
        int col = tt.getColor(this.level, x, y, z);
        float r = (col >> 16 & 0xFF) / 255.0F;
        float g = (col >> 8 & 0xFF) / 255.0F;
        float b = (col & 0xFF) / 255.0F;
        boolean up = tt.shouldRenderFace(this.level, x, y + 1, z, 1);
        boolean down = tt.shouldRenderFace(this.level, x, y - 1, z, 0);
        boolean[] dirs = new boolean[]{
            tt.shouldRenderFace(this.level, x, y, z - 1, 2),
            tt.shouldRenderFace(this.level, x, y, z + 1, 3),
            tt.shouldRenderFace(this.level, x - 1, y, z, 4),
            tt.shouldRenderFace(this.level, x + 1, y, z, 5)
        };
        if (!up && !down && !dirs[0] && !dirs[1] && !dirs[2] && !dirs[3]) {
            return false;
        }

        boolean changed = false;
        // Lava shines by itself.
        int glow = Tile.lightEmission[tt.id];
        double yo0 = 0.0;
        double yo1 = 1.0;
        Material m = tt.material;
        int data = this.level.getData(x, y, z);
        float h0 = this.getWaterHeight(x, y, z, m);
        float h1 = this.getWaterHeight(x, y, z + 1, m);
        float h2 = this.getWaterHeight(x + 1, y, z + 1, m);
        float h3 = this.getWaterHeight(x + 1, y, z, m);
        if (this.noCulling || up) {
            changed = true;
            Icon tex = tt.getTexture(1, data);
            float angle = (float)LiquidTile.getSlopeAngle(this.level, x, y, z, m);
            float radius = 8.0F;
            if (angle > -999.0F) {
                // The flowing texture spans two blocks: show a one-block window at its centre, turned downstream.
                tex = tt.getTexture(2, data);
                radius = 8.0F / LIQUID_FLOW_SPAN;
            }

            if (angle < -999.0F) {
                angle = 0.0F;
            }

            double s = Mth.sin(angle) * radius;
            double c = Mth.cos(angle) * radius;
            this.useLight(LightColor.glowing(tt.getLightColor(this.level, x, y, z), glow));
            t.color(r, g, b);
            // The surface leans with the flow: its normal follows the heights at its corners.
            float dx = (h2 + h3 - h0 - h1) * 0.5F;
            float dz = (h1 + h2 - h0 - h3) * 0.5F;
            float len = Mth.sqrt(dx * dx + 1.0F + dz * dz);
            t.normal(-dx / len, 1.0F / len, -dz / len);
            t.vertexUV(x + 0, y + h0, z + 0, tex.getU(8.0 - c - s), tex.getV(8.0 - c + s));
            t.vertexUV(x + 0, y + h1, z + 1, tex.getU(8.0 - c + s), tex.getV(8.0 + c + s));
            t.vertexUV(x + 1, y + h2, z + 1, tex.getU(8.0 + c + s), tex.getV(8.0 + c - s));
            t.vertexUV(x + 1, y + h3, z + 0, tex.getU(8.0 + c - s), tex.getV(8.0 - c - s));
        }

        if (this.noCulling || down) {
            this.useLight(LightColor.glowing(tt.getLightColor(this.level, x, y - 1, z), glow));
            t.color(1.0F, 1.0F, 1.0F);
            this.renderFaceUp(tt, x, y, z, tt.getTexture(0));
            changed = true;
        }

        for (int face = 0; face < 4; face++) {
            int xt = x;
            int yt = y;
            int zt = z;
            if (face == 0) {
                zt--;
            }

            if (face == 1) {
                zt++;
            }

            if (face == 2) {
                xt--;
            }

            if (face == 3) {
                xt++;
            }

            Icon tex = tt.getTexture(face + 2, data);
            if (this.noCulling || dirs[face]) {
                float hh0;
                float x1;
                float z1;
                float hh1;
                float x0;
                float z0;
                if (face == 0) {
                    hh0 = h0;
                    hh1 = h3;
                    x0 = x;
                    x1 = x + 1;
                    z0 = z;
                    z1 = z;
                } else if (face == 1) {
                    hh0 = h2;
                    hh1 = h1;
                    x0 = x + 1;
                    x1 = x;
                    z0 = z + 1;
                    z1 = z + 1;
                } else if (face == 2) {
                    hh0 = h1;
                    hh1 = h0;
                    x0 = x;
                    x1 = x;
                    z0 = z + 1;
                    z1 = z;
                } else {
                    hh0 = h3;
                    hh1 = h2;
                    x0 = x + 1;
                    x1 = x + 1;
                    z0 = z;
                    z1 = z + 1;
                }

                changed = true;
                // Sides show one block's worth (the top left corner) of the two-block flowing texture.
                double scale = 1.0 / LIQUID_FLOW_SPAN;
                double u0 = tex.getU(0.0);
                double u1 = tex.getU((16 - 0.01) * scale);
                double v01 = tex.getV((1.0F - hh0) * 16.0F * scale);
                double v02 = tex.getV((1.0F - hh1) * 16.0F * scale);
                double v1 = tex.getV((16 - 0.01) * scale);
                this.useLight(LightColor.glowing(tt.getLightColor(this.level, xt, yt, zt), glow));
                faceNormal(face + 2);
                t.color(r, g, b);
                t.vertexUV(x0, y + hh0, z0, u0, v01);
                t.vertexUV(x1, y + hh1, z1, u1, v02);
                t.vertexUV(x1, y + 0, z1, u1, v1);
                t.vertexUV(x0, y + 0, z0, u0, v1);
            }
        }

        tt.yy0 = yo0;
        tt.yy1 = yo1;
        return changed;
    }

    private float getWaterHeight(int x, int y, int z, Material m) {
        int count = 0;
        float h = 0.0F;

        for (int i = 0; i < 4; i++) {
            int xx = x - (i & 1);
            int yy = y;
            int zz = z - (i >> 1 & 1);
            if (this.level.getMaterial(xx, yy + 1, zz) == m) {
                return 1.0F;
            }

            Material tm = this.level.getMaterial(xx, yy, zz);
            if (tm == m) {
                int d = this.level.getData(xx, yy, zz);
                if (d >= 8 || d == 0) {
                    h += LiquidTile.getHeight(d) * 10.0F;
                    count += 10;
                }

                h += LiquidTile.getHeight(d);
                count++;
            } else if (!tm.isSolid()) {
                h++;
                count++;
            }
        }

        return 1.0F - h / count;
    }

    /**
     * Draws a falling block (sand, gravel) round the origin, its lowest corner at x, y, z in the world, as the mesh draws
     * the block placed in the world: every corner of every face in the light the mesh gives it there, with its ambient
     * occlusion. Between places, the light of each corner is the light it would have in each place the block overlaps,
     * weighed by how much of the block is in it. The places round it are lit as they would be with the falling blocks
     * as blocks where they are (cover, the falling blocks this frame: see LightVolume.fallingLightAt), as the mesh shades
     * the world's blocks round it. So a block looks just as it did placed when it starts to fall, its light changes
     * smoothly as it falls, and it looks just as it will once it lands.
     */
    public void renderFalling(Tile tt, LevelSource level, double x, double y, double z, LightVolume cover) {
        this.level = level;
        this.cover = cover;
        boolean smooth = Minecraft.useAmbientOcclusion();
        int bx = Mth.floor(x);
        int by = Mth.floor(y);
        int bz = Mth.floor(z);
        float fx = (float)(x - bx);
        float fy = (float)(y - by);
        float fz = (float)(z - bz);
        float[] sums = this.fallingLight;
        Arrays.fill(sums, 0.0F);
        float total = 0.0F;

        for (int place = 0; place < 8; place++) {
            float w = ((place & 1) == 0 ? 1.0F - fx : fx) * ((place & 2) == 0 ? 1.0F - fy : fy) * ((place & 4) == 0 ? 1.0F - fz : fz);
            if (w <= 1.0E-4F) {
                continue;
            }

            int px = bx + (place & 1);
            int py = by + (place >> 1 & 1);
            int pz = bz + (place >> 2 & 1);
            total += w;

            for (int face = 0; face < 6; face++) {
                if (smooth) {
                    this.lightCorners(tt, px, py, pz, face);
                } else {
                    // Flat lighting, as the mesh draws it without smooth lighting: the face in the light in front of it.
                    int[] n = FACE_NORMAL[face];
                    int light = onEdge(tt, face) ? this.lightAt(tt, px + n[0], py + n[1], pz + n[2]) : this.lightAt(tt, px, py, pz);
                    this.light1 = this.light2 = this.light3 = this.light4 = LightColor.glowing(light, tt.getGlow(level, px, py, pz, face));
                }

                int at = face * 16;
                LightColor.addTo(sums, at, this.light1, w);
                LightColor.addTo(sums, at + 4, this.light2, w);
                LightColor.addTo(sums, at + 8, this.light3, w);
                LightColor.addTo(sums, at + 12, this.light4, w);
            }
        }

        this.cover = null;
        int col = tt.getColor(level, bx, by, bz);
        float r = (col >> 16 & 0xFF) / 255.0F;
        float g = (col >> 8 & 0xFF) / 255.0F;
        float b = (col & 0xFF) / 255.0F;
        if (GameRenderer.anaglyph3d) {
            float rr = (r * 30.0F + g * 59.0F + b * 11.0F) / 100.0F;
            float gg = (r * 30.0F + g * 70.0F) / 100.0F;
            float bb = (r * 30.0F + b * 70.0F) / 100.0F;
            r = rr;
            g = gg;
            b = bb;
        }

        Tesselator t = this.t;
        t.begin();
        t.color(r, g, b);
        this.applyAmbienceOcclusion = true;

        for (int face = 0; face < 6; face++) {
            int at = face * 16;
            this.light1 = LightColor.average(sums, at, total);
            this.light2 = LightColor.average(sums, at + 4, total);
            this.light3 = LightColor.average(sums, at + 8, total);
            this.light4 = LightColor.average(sums, at + 12, total);
            this.renderFace(tt, face, -0.5, -0.5, -0.5, tt.getTexture(face));
        }

        this.applyAmbienceOcclusion = false;
        t.end();
    }

    public boolean tesselateBlockInWorld(Tile tt, int x, int y, int z) {
        int col = tt.getColor(this.level, x, y, z);
        float r = (col >> 16 & 0xFF) / 255.0F;
        float g = (col >> 8 & 0xFF) / 255.0F;
        float b = (col & 0xFF) / 255.0F;
        if (GameRenderer.anaglyph3d) {
            float rr = (r * 30.0F + g * 59.0F + b * 11.0F) / 100.0F;
            float gg = (r * 30.0F + g * 70.0F) / 100.0F;
            float bb = (r * 30.0F + b * 70.0F) / 100.0F;
            r = rr;
            g = gg;
            b = bb;
        }

        return this.tesselateBlockInWorld(tt, x, y, z, r, g, b);
    }

    /** Draws the next vertices in a light, a {@link LightColor}. */
    private void useLight(int light) {
        this.t.tex2(light);
    }

    /** Sets the normal of the next vertices to the way a face of a block looks: see {@link #FACE_NORMAL}. */
    private void faceNormal(int face) {
        if (face >= 0 && face < 6) {
            int[] n = FACE_NORMAL[face];
            this.t.normal(n[0], n[1], n[2]);
        } else {
            this.t.normal(0.0F, 0.0F, 0.0F);
        }
    }

    /** Sets the normal of the next vertices to that of a flat quad whose first three corners, anticlockwise, are a, b, c. */
    private void quadNormal(double ax, double ay, double az, double bx, double by, double bz, double cx, double cy, double cz) {
        double ux = bx - ax;
        double uy = by - ay;
        double uz = bz - az;
        double vx = cx - ax;
        double vy = cy - ay;
        double vz = cz - az;
        double nx = uy * vz - uz * vy;
        double ny = uz * vx - ux * vz;
        double nz = ux * vy - uy * vx;
        double length = Math.sqrt(nx * nx + ny * ny + nz * nz);
        if (length > 1.0E-9) {
            this.t.normal((float)(nx / length), (float)(ny / length), (float)(nz / length));
        }
    }

    /** Whether a face of the block's current shape lies on the edge of its place, so that it looks into the next one. */
    private static boolean onEdge(Tile tt, int face) {
        switch (face) {
            case 0:
                return tt.yy0 <= 0.0;
            case 1:
                return tt.yy1 >= 1.0;
            case 2:
                return tt.zz0 <= 0.0;
            case 3:
                return tt.zz1 >= 1.0;
            case 4:
                return tt.xx0 <= 0.0;
            default:
                return tt.xx1 >= 1.0;
        }
    }

    /**
     * Draws the faces of a block's current shape that can be seen, coloured r, g, b. Each face is lit by the space it
     * looks into (the next place for a face on the edge of the block, its own for one inside it, such as the top of a
     * slab) and glows as much as it shines by itself. With smooth lighting each corner of a face takes the light of
     * the places around it instead, and how many of them are filled by blocks that hide it (ambient occlusion): see
     * {@link #lightCorners}.
     */
    public boolean tesselateBlockInWorld(Tile tt, int x, int y, int z, float r, float g, float b) {
        Tesselator t = this.t;
        boolean smooth = Minecraft.useAmbientOcclusion();
        // Each corner in its own light, even lit flat: the light tells the shaders where the corner's places are.
        this.applyAmbienceOcclusion = true;
        boolean changed = false;
        boolean grass = tt instanceof GrassTile;
        int centerLight = smooth ? 0 : tt.getLightColor(this.level, x, y, z);

        for (int face = 0; face < 6; face++) {
            int[] n = FACE_NORMAL[face];
            int nx = x + n[0];
            int ny = y + n[1];
            int nz = z + n[2];
            if (this.noCulling || tt.shouldRenderFace(this.level, nx, ny, nz, face)) {
                if (smooth) {
                    this.lightCorners(tt, x, y, z, face);
                } else {
                    boolean edge = onEdge(tt, face);
                    int light = LightColor.glowing(edge ? tt.getLightColor(this.level, nx, ny, nz) : centerLight, tt.getGlow(this.level, x, y, z, face));
                    this.lightFlat(light, face, edge);
                }

                // As in b1.7.3, grass and a block drawn with a texture of its own (a crack) take their colour on top only.
                boolean tint = face == 1 || !grass && this.fixedTexture == null;
                t.color(tint ? r : 1.0F, tint ? g : 1.0F, tint ? b : 1.0F);
                Icon tex = tt.getTexture(this.level, x, y, z, face);
                this.renderFace(tt, face, x, y, z, tex);
                if (face >= 2 && fancyGraphics && this.fixedTexture == null && isGrassSide(tt, tex)) {
                    t.color(r, g, b);
                    this.renderFace(tt, face, x, y, z, ((GrassTile)tt).getSideOverlayIcon());
                }

                changed = true;
            }
        }

        this.applyAmbienceOcclusion = false;
        return changed;
    }

    /**
     * Works out the light of the four corners of a face, for the face methods to draw. Each corner takes the light of
     * the space in front of the face and of the three places around the corner, sky and block light each on their own,
     * and counts how many of those four are filled by a block that hides the corner from the light all round; the
     * shader darkens it for them (ambient occlusion), so light running along a wall stays as bright as it is and only
     * the corners go dark.
     */
    private void lightCorners(Tile tt, int x, int y, int z, int face) {
        int[] n = FACE_NORMAL[face];
        int[] u = FACE_U[face];
        int[] v = FACE_V[face];
        boolean edge = onEdge(tt, face);
        int fx = edge ? x + n[0] : x;
        int fy = edge ? y + n[1] : y;
        int fz = edge ? z + n[2] : z;
        int center = this.lightAt(tt, fx, fy, fz);
        int centerHidden = this.hides(this.level.getTile(fx, fy, fz));
        int glow = tt.getGlow(this.level, x, y, z, face);

        // The four places beside the front one: along -U, +U, -V and +V.
        for (int e = 0; e < 4; e++) {
            int[] d = e < 2 ? u : v;
            int sign = (e & 1) == 0 ? -1 : 1;
            int ex = fx + d[0] * sign;
            int ey = fy + d[1] * sign;
            int ez = fz + d[2] * sign;
            int tile = this.level.getTile(ex, ey, ez);
            this.edgeLight[e] = this.lightAt(tt, ex, ey, ez);
            this.edgeHidden[e] = this.hides(tile);
            this.edgeOpen[e] = Tile.transculent[tile];
        }

        for (int corner = 0; corner < 4; corner++) {
            int su = FACE_CORNERS[face][corner * 2];
            int sv = FACE_CORNERS[face][corner * 2 + 1];
            int eu = su < 0 ? 0 : 1;
            int ev = sv < 0 ? 2 : 3;
            int cornerLight;
            int cornerHidden;
            if (!this.edgeOpen[eu] && !this.edgeOpen[ev]) {
                // Walled off on both sides: the corner block cannot be seen, so the U side stands in for it.
                cornerLight = this.edgeLight[eu];
                cornerHidden = this.edgeHidden[eu];
            } else {
                int cx = fx + u[0] * su + v[0] * sv;
                int cy = fy + u[1] * su + v[1] * sv;
                int cz = fz + u[2] * su + v[2] * sv;
                cornerLight = this.lightAt(tt, cx, cy, cz);
                cornerHidden = this.hides(this.level.getTile(cx, cy, cz));
            }

            int light = LightColor.blend(this.edgeLight[eu], this.edgeLight[ev], cornerLight, center);
            int hidden = this.edgeHidden[eu] + this.edgeHidden[ev] + cornerHidden + centerHidden;
            light = LightColor.glowing(LightColor.occluded(light, hidden), glow);
            if (edge) {
                light = LightColor.placed(light, frontOf(face, su, sv, true));
            }

            switch (corner) {
                case 0:
                    this.light1 = light;
                    break;
                case 1:
                    this.light2 = light;
                    break;
                case 2:
                    this.light3 = light;
                    break;
                default:
                    this.light4 = light;
            }
        }
    }

    /** Whether a block hides the corners beside it from the light all round: 1 if it fills its place and gives off no light. */
    private int hides(int tile) {
        return Tile.solid[tile] && Tile.lightEmission[tile] == 0 ? 1 : 0;
    }

    /**
     * The light a block is drawn with where it faces the place at x, y, z: for a falling block, the light there with the
     * falling blocks as blocks where they are (see LightVolume.fallingLightAt).
     */
    private int lightAt(Tile tt, int x, int y, int z) {
        int light = tt.getLightColor(this.level, x, y, z);
        return this.cover == null ? light : this.cover.fallingLightAt(x, y, z, light);
    }

    /**
     * Lights a face flat, all its corners alike; on the edge of its place, each corner tells the shaders which way the
     * place in front of the face lies from it, as lightCorners does.
     */
    private void lightFlat(int light, int face, boolean edge) {
        int[] corners = FACE_CORNERS[face];
        this.light1 = edge ? LightColor.placed(light, frontOf(face, corners[0], corners[1], false)) : light;
        this.light2 = edge ? LightColor.placed(light, frontOf(face, corners[2], corners[3], false)) : light;
        this.light3 = edge ? LightColor.placed(light, frontOf(face, corners[4], corners[5], false)) : light;
        this.light4 = edge ? LightColor.placed(light, frontOf(face, corners[6], corners[7], false)) : light;
    }

    /**
     * Which way the place in front of a face lies from its corner su, sv (the signs along the face's U and V), as
     * {@link LightColor#placed} keeps it, for a corner lit smoothly or flat.
     */
    private static int frontOf(int face, int su, int sv, boolean smooth) {
        int[] n = FACE_NORMAL[face];
        int[] u = FACE_U[face];
        int[] v = FACE_V[face];
        // The face's two axes: x and z for one that looks up or down, x and y for one that looks along z, y and z for
        // one that looks along x.
        int first = n[0] != 0 ? 1 : 0;
        int second = n[2] != 0 ? 1 : 2;
        // The place's middle is half a block from the corner against su along U and against sv along V.
        int along1 = -(su * u[first] + sv * v[first]);
        int along2 = -(su * u[second] + sv * v[second]);
        int place = (along1 > 0 ? 2 : 0) | (along2 > 0 ? 4 : 0);
        return smooth ? place | 1 | (u[second] != 0 ? 8 : 0) : place | 8;
    }

    private void renderFace(Tile tt, int face, double x, double y, double z, Icon tex) {
        switch (face) {
            case 0:
                this.renderFaceUp(tt, x, y, z, tex);
                break;
            case 1:
                this.renderFaceDown(tt, x, y, z, tex);
                break;
            case 2:
                this.renderNorth(tt, x, y, z, tex);
                break;
            case 3:
                this.renderSouth(tt, x, y, z, tex);
                break;
            case 4:
                this.renderWest(tt, x, y, z, tex);
                break;
            default:
                this.renderEast(tt, x, y, z, tex);
        }
    }

    public boolean tesselateCactusInWorld(Tile tt, int x, int y, int z) {
        int col = tt.getColor(this.level, x, y, z);
        float r = (col >> 16 & 0xFF) / 255.0F;
        float g = (col >> 8 & 0xFF) / 255.0F;
        float b = (col & 0xFF) / 255.0F;
        if (GameRenderer.anaglyph3d) {
            float rr = (r * 30.0F + g * 59.0F + b * 11.0F) / 100.0F;
            float gg = (r * 30.0F + g * 70.0F) / 100.0F;
            float bb = (r * 30.0F + b * 70.0F) / 100.0F;
            r = rr;
            g = gg;
            b = bb;
        }

        return this.tesselateCactusInWorld(tt, x, y, z, r, g, b);
    }

    public boolean tesselateCactusInWorld(Tile tt, int x, int y, int z, float r, float g, float b) {
        Tesselator t = this.t;
        boolean changed = false;
        t.color(r, g, b);
        float s = 0.0625F;
        int centerLight = tt.getLightColor(this.level, x, y, z);
        if (this.noCulling || tt.shouldRenderFace(this.level, x, y - 1, z, 0)) {
            this.useLight(tt.getLightColor(this.level, x, y - 1, z));
            this.renderFaceUp(tt, x, y, z, tt.getTexture(this.level, x, y, z, 0));
            changed = true;
        }

        if (this.noCulling || tt.shouldRenderFace(this.level, x, y + 1, z, 1)) {
            int light = tt.getLightColor(this.level, x, y + 1, z);
            if (tt.yy1 != 1.0 && !tt.material.isLiquid()) {
                light = centerLight;
            }

            this.useLight(light);
            this.renderFaceDown(tt, x, y, z, tt.getTexture(this.level, x, y, z, 1));
            changed = true;
        }

        if (this.noCulling || tt.shouldRenderFace(this.level, x, y, z - 1, 2)) {
            int light = tt.getLightColor(this.level, x, y, z - 1);
            if (tt.zz0 > 0.0) {
                light = centerLight;
            }

            this.useLight(light);
            t.addOffset(0.0F, 0.0F, s);
            this.renderNorth(tt, x, y, z, tt.getTexture(this.level, x, y, z, 2));
            t.addOffset(0.0F, 0.0F, -s);
            changed = true;
        }

        if (this.noCulling || tt.shouldRenderFace(this.level, x, y, z + 1, 3)) {
            int light = tt.getLightColor(this.level, x, y, z + 1);
            if (tt.zz1 < 1.0) {
                light = centerLight;
            }

            this.useLight(light);
            t.addOffset(0.0F, 0.0F, -s);
            this.renderSouth(tt, x, y, z, tt.getTexture(this.level, x, y, z, 3));
            t.addOffset(0.0F, 0.0F, s);
            changed = true;
        }

        if (this.noCulling || tt.shouldRenderFace(this.level, x - 1, y, z, 4)) {
            int light = tt.getLightColor(this.level, x - 1, y, z);
            if (tt.xx0 > 0.0) {
                light = centerLight;
            }

            this.useLight(light);
            t.addOffset(s, 0.0F, 0.0F);
            this.renderWest(tt, x, y, z, tt.getTexture(this.level, x, y, z, 4));
            t.addOffset(-s, 0.0F, 0.0F);
            changed = true;
        }

        if (this.noCulling || tt.shouldRenderFace(this.level, x + 1, y, z, 5)) {
            int light = tt.getLightColor(this.level, x + 1, y, z);
            if (tt.xx1 < 1.0) {
                light = centerLight;
            }

            this.useLight(light);
            t.addOffset(-s, 0.0F, 0.0F);
            this.renderEast(tt, x, y, z, tt.getTexture(this.level, x, y, z, 5));
            t.addOffset(s, 0.0F, 0.0F);
            changed = true;
        }

        return changed;
    }

    public boolean tesselateFenceInWorld(Tile tt, int x, int y, int z) {
        boolean changed = false;
        float a = 0.375F;
        float b = 0.625F;
        tt.setShape(a, 0.0F, a, b, 1.0F, b);
        this.tesselateBlockInWorld(tt, x, y, z);
        changed = true;
        boolean vertical = false;
        boolean horizontal = false;
        if (this.level.getTile(x - 1, y, z) == tt.id || this.level.getTile(x + 1, y, z) == tt.id) {
            vertical = true;
        }

        if (this.level.getTile(x, y, z - 1) == tt.id || this.level.getTile(x, y, z + 1) == tt.id) {
            horizontal = true;
        }

        boolean l = this.level.getTile(x - 1, y, z) == tt.id;
        boolean r = this.level.getTile(x + 1, y, z) == tt.id;
        boolean u = this.level.getTile(x, y, z - 1) == tt.id;
        boolean d = this.level.getTile(x, y, z + 1) == tt.id;
        if (!vertical && !horizontal) {
            vertical = true;
        }

        a = 0.4375F;
        b = 0.5625F;
        float h0 = 0.75F;
        float h1 = 0.9375F;
        float x0 = l ? 0.0F : a;
        float x1 = r ? 1.0F : b;
        float z0 = u ? 0.0F : a;
        float z1 = d ? 1.0F : b;
        if (vertical) {
            tt.setShape(x0, h0, a, x1, h1, b);
            this.tesselateBlockInWorld(tt, x, y, z);
            changed = true;
        }

        if (horizontal) {
            tt.setShape(a, h0, z0, b, h1, z1);
            this.tesselateBlockInWorld(tt, x, y, z);
            changed = true;
        }

        h0 = 0.375F;
        h1 = 0.5625F;
        if (vertical) {
            tt.setShape(x0, h0, a, x1, h1, b);
            this.tesselateBlockInWorld(tt, x, y, z);
            changed = true;
        }

        if (horizontal) {
            tt.setShape(a, h0, z0, b, h1, z1);
            this.tesselateBlockInWorld(tt, x, y, z);
            changed = true;
        }

        tt.setShape(0.0F, 0.0F, 0.0F, 1.0F, 1.0F, 1.0F);
        return changed;
    }

    public boolean tesselateStairsInWorld(Tile tt, int x, int y, int z) {
        boolean changed = false;
        int dir = this.level.getData(x, y, z);
        if (dir == 0) {
            tt.setShape(0.0F, 0.0F, 0.0F, 0.5F, 0.5F, 1.0F);
            this.tesselateBlockInWorld(tt, x, y, z);
            tt.setShape(0.5F, 0.0F, 0.0F, 1.0F, 1.0F, 1.0F);
            this.tesselateBlockInWorld(tt, x, y, z);
            changed = true;
        } else if (dir == 1) {
            tt.setShape(0.0F, 0.0F, 0.0F, 0.5F, 1.0F, 1.0F);
            this.tesselateBlockInWorld(tt, x, y, z);
            tt.setShape(0.5F, 0.0F, 0.0F, 1.0F, 0.5F, 1.0F);
            this.tesselateBlockInWorld(tt, x, y, z);
            changed = true;
        } else if (dir == 2) {
            tt.setShape(0.0F, 0.0F, 0.0F, 1.0F, 0.5F, 0.5F);
            this.tesselateBlockInWorld(tt, x, y, z);
            tt.setShape(0.0F, 0.0F, 0.5F, 1.0F, 1.0F, 1.0F);
            this.tesselateBlockInWorld(tt, x, y, z);
            changed = true;
        } else if (dir == 3) {
            tt.setShape(0.0F, 0.0F, 0.0F, 1.0F, 1.0F, 0.5F);
            this.tesselateBlockInWorld(tt, x, y, z);
            tt.setShape(0.0F, 0.0F, 0.5F, 1.0F, 0.5F, 1.0F);
            this.tesselateBlockInWorld(tt, x, y, z);
            changed = true;
        }

        tt.setShape(0.0F, 0.0F, 0.0F, 1.0F, 1.0F, 1.0F);
        return changed;
    }

    public boolean tesselateDoorInWorld(Tile tt, int x, int y, int z) {
        Tesselator t = this.t;
        int centerLight = tt.getLightColor(this.level, x, y, z);
        t.color(1.0F, 1.0F, 1.0F);

        for (int face = 0; face < 6; face++) {
            int[] n = FACE_NORMAL[face];
            this.useLight(onEdge(tt, face) ? tt.getLightColor(this.level, x + n[0], y + n[1], z + n[2]) : centerLight);
            this.renderFace(tt, face, x, y, z, tt.getTexture(this.level, x, y, z, face));
        }

        return true;
    }

    public void renderFaceUp(Tile tt, double x, double y, double z, Icon tex) {
        Tesselator t = this.t;
        t.normal(0.0F, -1.0F, 0.0F);
        if (this.fixedTexture != null) {
            tex = this.fixedTexture;
        }

        double u0 = tex.getU(tt.xx0 * 16.0);
        double u1 = tex.getU(tt.xx1 * 16.0 - 0.01);
        double v0 = tex.getV(tt.zz0 * 16.0);
        double v1 = tex.getV(tt.zz1 * 16.0 - 0.01);
        if (tt.xx0 < 0.0 || tt.xx1 > 1.0) {
            u0 = tex.getU(0.0F);
            u1 = tex.getU(15.99F);
        }

        if (tt.zz0 < 0.0 || tt.zz1 > 1.0) {
            v0 = tex.getV(0.0F);
            v1 = tex.getV(15.99F);
        }

        double u = u1;
        double u2 = u0;
        double v = v0;
        double v2 = v1;
        if (this.upRotation == 2) {
            u0 = tex.getU(tt.zz0 * 16.0);
            v0 = tex.getV(16 - tt.xx1 * 16.0);
            u1 = tex.getU(tt.zz1 * 16.0);
            v1 = tex.getV(16 - tt.xx0 * 16.0);
            v = v0;
            v2 = v1;
            u = u0;
            u2 = u1;
            v0 = v1;
            v1 = v;
        } else if (this.upRotation == 1) {
            u0 = tex.getU(16 - tt.zz1 * 16.0);
            v0 = tex.getV(tt.xx0 * 16.0);
            u1 = tex.getU(16 - tt.zz0 * 16.0);
            v1 = tex.getV(tt.xx1 * 16.0);
            u = u1;
            u2 = u0;
            u0 = u;
            u1 = u2;
            v = v1;
            v2 = v0;
        } else if (this.upRotation == 3) {
            u0 = tex.getU(16 - tt.xx0 * 16.0);
            u1 = tex.getU(16 - tt.xx1 * 16.0 - 0.01);
            v0 = tex.getV(16 - tt.zz0 * 16.0);
            v1 = tex.getV(16 - tt.zz1 * 16.0 - 0.01);
            u = u1;
            u2 = u0;
            v = v0;
            v2 = v1;
        }

        double x0 = x + tt.xx0;
        double x1 = x + tt.xx1;
        double y0 = y + tt.yy0;
        double z0 = z + tt.zz0;
        double z1 = z + tt.zz1;
        if (this.applyAmbienceOcclusion) {
            t.tex2(this.light1);
            t.vertexUV(x0, y0, z1, u2, v2);
            t.tex2(this.light2);
            t.vertexUV(x0, y0, z0, u0, v0);
            t.tex2(this.light3);
            t.vertexUV(x1, y0, z0, u, v);
            t.tex2(this.light4);
            t.vertexUV(x1, y0, z1, u1, v1);
        } else {
            t.vertexUV(x0, y0, z1, u2, v2);
            t.vertexUV(x0, y0, z0, u0, v0);
            t.vertexUV(x1, y0, z0, u, v);
            t.vertexUV(x1, y0, z1, u1, v1);
        }
    }

    public void renderFaceDown(Tile tt, double x, double y, double z, Icon tex) {
        Tesselator t = this.t;
        t.normal(0.0F, 1.0F, 0.0F);
        if (this.fixedTexture != null) {
            tex = this.fixedTexture;
        }

        double u0 = tex.getU(tt.xx0 * 16.0);
        double u1 = tex.getU(tt.xx1 * 16.0 - 0.01);
        double v0 = tex.getV(tt.zz0 * 16.0);
        double v1 = tex.getV(tt.zz1 * 16.0 - 0.01);
        if (tt.xx0 < 0.0 || tt.xx1 > 1.0) {
            u0 = tex.getU(0.0F);
            u1 = tex.getU(15.99F);
        }

        if (tt.zz0 < 0.0 || tt.zz1 > 1.0) {
            v0 = tex.getV(0.0F);
            v1 = tex.getV(15.99F);
        }

        double u = u1;
        double u2 = u0;
        double v = v0;
        double v2 = v1;
        if (this.downRotation == 1) {
            u0 = tex.getU(tt.zz0 * 16.0);
            v0 = tex.getV(16 - tt.xx1 * 16.0);
            u1 = tex.getU(tt.zz1 * 16.0);
            v1 = tex.getV(16 - tt.xx0 * 16.0);
            v = v0;
            v2 = v1;
            u = u0;
            u2 = u1;
            v0 = v1;
            v1 = v;
        } else if (this.downRotation == 2) {
            u0 = tex.getU(16 - tt.zz1 * 16.0);
            v0 = tex.getV(tt.xx0 * 16.0);
            u1 = tex.getU(16 - tt.zz0 * 16.0);
            v1 = tex.getV(tt.xx1 * 16.0);
            u = u1;
            u2 = u0;
            u0 = u;
            u1 = u2;
            v = v1;
            v2 = v0;
        } else if (this.downRotation == 3) {
            u0 = tex.getU(16 - tt.xx0 * 16.0);
            u1 = tex.getU(16 - tt.xx1 * 16.0 - 0.01);
            v0 = tex.getV(16 - tt.zz0 * 16.0);
            v1 = tex.getV(16 - tt.zz1 * 16.0 - 0.01);
            u = u1;
            u2 = u0;
            v = v0;
            v2 = v1;
        }

        double x0 = x + tt.xx0;
        double x1 = x + tt.xx1;
        double y1 = y + tt.yy1;
        double z0 = z + tt.zz0;
        double z1 = z + tt.zz1;
        if (this.applyAmbienceOcclusion) {
            t.tex2(this.light1);
            t.vertexUV(x1, y1, z1, u1, v1);
            t.tex2(this.light2);
            t.vertexUV(x1, y1, z0, u, v);
            t.tex2(this.light3);
            t.vertexUV(x0, y1, z0, u0, v0);
            t.tex2(this.light4);
            t.vertexUV(x0, y1, z1, u2, v2);
        } else {
            t.vertexUV(x1, y1, z1, u1, v1);
            t.vertexUV(x1, y1, z0, u, v);
            t.vertexUV(x0, y1, z0, u0, v0);
            t.vertexUV(x0, y1, z1, u2, v2);
        }
    }

    public void renderNorth(Tile tt, double x, double y, double z, Icon tex) {
        Tesselator t = this.t;
        t.normal(0.0F, 0.0F, -1.0F);
        if (this.fixedTexture != null) {
            tex = this.fixedTexture;
        }

        double u0 = tex.getU(tt.xx0 * 16.0);
        double u1 = tex.getU(tt.xx1 * 16.0 - 0.01);
        double v0 = tex.getV(16 - tt.yy1 * 16.0);
        double v1 = tex.getV(16 - tt.yy0 * 16.0 - 0.01);
        if (tt.xx0 < 0.0 || tt.xx1 > 1.0) {
            u0 = tex.getU(0.0F);
            u1 = tex.getU(15.99F);
        }

        if (tt.yy0 < 0.0 || tt.yy1 > 1.0) {
            v0 = tex.getV(0.0F);
            v1 = tex.getV(15.99F);
        }

        double u = u1;
        double u2 = u0;
        double v = v0;
        double v2 = v1;
        if (this.northRotation == 2) {
            u0 = tex.getU(tt.yy0 * 16.0);
            v0 = tex.getV(16 - tt.xx0 * 16.0);
            u1 = tex.getU(tt.yy1 * 16.0);
            v1 = tex.getV(16 - tt.xx1 * 16.0);
            v = v0;
            v2 = v1;
            u = u0;
            u2 = u1;
            v0 = v1;
            v1 = v;
        } else if (this.northRotation == 1) {
            u0 = tex.getU(16 - tt.yy1 * 16.0);
            v0 = tex.getV(tt.xx1 * 16.0);
            u1 = tex.getU(16 - tt.yy0 * 16.0);
            v1 = tex.getV(tt.xx0 * 16.0);
            u = u1;
            u2 = u0;
            u0 = u;
            u1 = u2;
            v = v1;
            v2 = v0;
        } else if (this.northRotation == 3) {
            u0 = tex.getU(16 - tt.xx0 * 16.0);
            u1 = tex.getU(16 - tt.xx1 * 16.0 - 0.01);
            v0 = tex.getV(tt.yy1 * 16.0);
            v1 = tex.getV(tt.yy0 * 16.0 - 0.01);
            u = u1;
            u2 = u0;
            v = v0;
            v2 = v1;
        }

        double x0 = x + tt.xx0;
        double x1 = x + tt.xx1;
        double y0 = y + tt.yy0;
        double y1 = y + tt.yy1;
        double z0 = z + tt.zz0;
        if (this.applyAmbienceOcclusion) {
            t.tex2(this.light1);
            t.vertexUV(x0, y1, z0, u, v);
            t.tex2(this.light2);
            t.vertexUV(x1, y1, z0, u0, v0);
            t.tex2(this.light3);
            t.vertexUV(x1, y0, z0, u2, v2);
            t.tex2(this.light4);
            t.vertexUV(x0, y0, z0, u1, v1);
        } else {
            t.vertexUV(x0, y1, z0, u, v);
            t.vertexUV(x1, y1, z0, u0, v0);
            t.vertexUV(x1, y0, z0, u2, v2);
            t.vertexUV(x0, y0, z0, u1, v1);
        }
    }

    public void renderSouth(Tile tt, double x, double y, double z, Icon tex) {
        Tesselator t = this.t;
        t.normal(0.0F, 0.0F, 1.0F);
        if (this.fixedTexture != null) {
            tex = this.fixedTexture;
        }

        double u0 = tex.getU(tt.xx0 * 16.0);
        double u1 = tex.getU(tt.xx1 * 16.0 - 0.01);
        double v0 = tex.getV(16 - tt.yy1 * 16.0);
        double v1 = tex.getV(16 - tt.yy0 * 16.0 - 0.01);
        if (tt.xx0 < 0.0 || tt.xx1 > 1.0) {
            u0 = tex.getU(0.0F);
            u1 = tex.getU(15.99F);
        }

        if (tt.yy0 < 0.0 || tt.yy1 > 1.0) {
            v0 = tex.getV(0.0F);
            v1 = tex.getV(15.99F);
        }

        double u = u1;
        double u2 = u0;
        double v = v0;
        double v2 = v1;
        if (this.southRotation == 1) {
            u0 = tex.getU(tt.yy0 * 16.0);
            v1 = tex.getV(16 - tt.xx0 * 16.0);
            u1 = tex.getU(tt.yy1 * 16.0);
            v0 = tex.getV(16 - tt.xx1 * 16.0);
            v = v0;
            v2 = v1;
            u = u0;
            u2 = u1;
            v0 = v1;
            v1 = v;
        } else if (this.southRotation == 2) {
            u0 = tex.getU(16 - tt.yy1 * 16.0);
            v0 = tex.getV(tt.xx0 * 16.0);
            u1 = tex.getU(16 - tt.yy0 * 16.0);
            v1 = tex.getV(tt.xx1 * 16.0);
            u = u1;
            u2 = u0;
            u0 = u;
            u1 = u2;
            v = v1;
            v2 = v0;
        } else if (this.southRotation == 3) {
            u0 = tex.getU(16 - tt.xx0 * 16.0);
            u1 = tex.getU(16 - tt.xx1 * 16.0 - 0.01);
            v0 = tex.getV(tt.yy1 * 16.0);
            v1 = tex.getV(tt.yy0 * 16.0 - 0.01);
            u = u1;
            u2 = u0;
            v = v0;
            v2 = v1;
        }

        double x0 = x + tt.xx0;
        double x1 = x + tt.xx1;
        double y0 = y + tt.yy0;
        double y1 = y + tt.yy1;
        double z1 = z + tt.zz1;
        if (this.applyAmbienceOcclusion) {
            t.tex2(this.light1);
            t.vertexUV(x0, y1, z1, u0, v0);
            t.tex2(this.light2);
            t.vertexUV(x0, y0, z1, u2, v2);
            t.tex2(this.light3);
            t.vertexUV(x1, y0, z1, u1, v1);
            t.tex2(this.light4);
            t.vertexUV(x1, y1, z1, u, v);
        } else {
            t.vertexUV(x0, y1, z1, u0, v0);
            t.vertexUV(x0, y0, z1, u2, v2);
            t.vertexUV(x1, y0, z1, u1, v1);
            t.vertexUV(x1, y1, z1, u, v);
        }
    }

    public void renderWest(Tile tt, double x, double y, double z, Icon tex) {
        Tesselator t = this.t;
        t.normal(-1.0F, 0.0F, 0.0F);
        if (this.fixedTexture != null) {
            tex = this.fixedTexture;
        }

        double u0 = tex.getU(tt.zz0 * 16.0);
        double u1 = tex.getU(tt.zz1 * 16.0 - 0.01);
        double v0 = tex.getV(16 - tt.yy1 * 16.0);
        double v1 = tex.getV(16 - tt.yy0 * 16.0 - 0.01);
        if (tt.zz0 < 0.0 || tt.zz1 > 1.0) {
            u0 = tex.getU(0.0F);
            u1 = tex.getU(15.99F);
        }

        if (tt.yy0 < 0.0 || tt.yy1 > 1.0) {
            v0 = tex.getV(0.0F);
            v1 = tex.getV(15.99F);
        }

        double u = u1;
        double u2 = u0;
        double v = v0;
        double v2 = v1;
        if (this.westRotation == 1) {
            u0 = tex.getU(tt.yy0 * 16.0);
            v0 = tex.getV(16 - tt.zz1 * 16.0);
            u1 = tex.getU(tt.yy1 * 16.0);
            v1 = tex.getV(16 - tt.zz0 * 16.0);
            v = v0;
            v2 = v1;
            u = u0;
            u2 = u1;
            v0 = v1;
            v1 = v;
        } else if (this.westRotation == 2) {
            u0 = tex.getU(16 - tt.yy1 * 16.0);
            v0 = tex.getV(tt.zz0 * 16.0);
            u1 = tex.getU(16 - tt.yy0 * 16.0);
            v1 = tex.getV(tt.zz1 * 16.0);
            u = u1;
            u2 = u0;
            u0 = u;
            u1 = u2;
            v = v1;
            v2 = v0;
        } else if (this.westRotation == 3) {
            u0 = tex.getU(16 - tt.zz0 * 16.0);
            u1 = tex.getU(16 - tt.zz1 * 16.0 - 0.01);
            v0 = tex.getV(tt.yy1 * 16.0);
            v1 = tex.getV(tt.yy0 * 16.0 - 0.01);
            u = u1;
            u2 = u0;
            v = v0;
            v2 = v1;
        }

        double x0 = x + tt.xx0;
        double y0 = y + tt.yy0;
        double y1 = y + tt.yy1;
        double z0 = z + tt.zz0;
        double z1 = z + tt.zz1;
        if (this.applyAmbienceOcclusion) {
            t.tex2(this.light1);
            t.vertexUV(x0, y1, z1, u, v);
            t.tex2(this.light2);
            t.vertexUV(x0, y1, z0, u0, v0);
            t.tex2(this.light3);
            t.vertexUV(x0, y0, z0, u2, v2);
            t.tex2(this.light4);
            t.vertexUV(x0, y0, z1, u1, v1);
        } else {
            t.vertexUV(x0, y1, z1, u, v);
            t.vertexUV(x0, y1, z0, u0, v0);
            t.vertexUV(x0, y0, z0, u2, v2);
            t.vertexUV(x0, y0, z1, u1, v1);
        }
    }

    public void renderEast(Tile tt, double x, double y, double z, Icon tex) {
        Tesselator t = this.t;
        t.normal(1.0F, 0.0F, 0.0F);
        if (this.fixedTexture != null) {
            tex = this.fixedTexture;
        }

        double u0 = tex.getU(tt.zz0 * 16.0);
        double u1 = tex.getU(tt.zz1 * 16.0 - 0.01);
        double v0 = tex.getV(16 - tt.yy1 * 16.0);
        double v1 = tex.getV(16 - tt.yy0 * 16.0 - 0.01);
        if (tt.zz0 < 0.0 || tt.zz1 > 1.0) {
            u0 = tex.getU(0.0F);
            u1 = tex.getU(15.99F);
        }

        if (tt.yy0 < 0.0 || tt.yy1 > 1.0) {
            v0 = tex.getV(0.0F);
            v1 = tex.getV(15.99F);
        }

        double u = u1;
        double u2 = u0;
        double v = v0;
        double v2 = v1;
        if (this.eastRotation == 2) {
            u0 = tex.getU(tt.yy0 * 16.0);
            v0 = tex.getV(16 - tt.zz0 * 16.0);
            u1 = tex.getU(tt.yy1 * 16.0);
            v1 = tex.getV(16 - tt.zz1 * 16.0);
            v = v0;
            v2 = v1;
            u = u0;
            u2 = u1;
            v0 = v1;
            v1 = v;
        } else if (this.eastRotation == 1) {
            u0 = tex.getU(16 - tt.yy1 * 16.0);
            v0 = tex.getV(tt.zz1 * 16.0);
            u1 = tex.getU(16 - tt.yy0 * 16.0);
            v1 = tex.getV(tt.zz0 * 16.0);
            u = u1;
            u2 = u0;
            u0 = u;
            u1 = u2;
            v = v1;
            v2 = v0;
        } else if (this.eastRotation == 3) {
            u0 = tex.getU(16 - tt.zz0 * 16.0);
            u1 = tex.getU(16 - tt.zz1 * 16.0 - 0.01);
            v0 = tex.getV(tt.yy1 * 16.0);
            v1 = tex.getV(tt.yy0 * 16.0 - 0.01);
            u = u1;
            u2 = u0;
            v = v0;
            v2 = v1;
        }

        double x1 = x + tt.xx1;
        double y0 = y + tt.yy0;
        double y1 = y + tt.yy1;
        double z0 = z + tt.zz0;
        double z1 = z + tt.zz1;
        if (this.applyAmbienceOcclusion) {
            t.tex2(this.light1);
            t.vertexUV(x1, y0, z1, u2, v2);
            t.tex2(this.light2);
            t.vertexUV(x1, y0, z0, u1, v1);
            t.tex2(this.light3);
            t.vertexUV(x1, y1, z0, u, v);
            t.tex2(this.light4);
            t.vertexUV(x1, y1, z1, u0, v0);
        } else {
            t.vertexUV(x1, y0, z1, u2, v2);
            t.vertexUV(x1, y0, z0, u1, v1);
            t.vertexUV(x1, y1, z0, u, v);
            t.vertexUV(x1, y1, z1, u0, v0);
        }
    }

    /**
     * Draws a block as an item (in a menu, in the hand, dropped, in a minecart), centred on the origin, in the current
     * light: by the item lights in menus, by the world's light (see {@link WorldLight#setLight}) in the world. In the
     * world a block that gives off light shines by itself, on the faces that do (see {@link Tile#getItemGlow}).
     */
    public void renderTile(Tile tile, int data) {
        Tesselator t = this.t;
        if (this.useColor) {
            int col = tile.getColor(data);
            float r = (col >> 16 & 0xFF) / 255.0F;
            float g = (col >> 8 & 0xFF) / 255.0F;
            float b = (col & 0xFF) / 255.0F;
            RenderSystem.color(r, g, b, 1.0F);
        }

        this.itemLight = WorldLight.isOn() && Tile.lightEmission[tile.id] > 0 ? WorldLight.getLight() : -1;
        int shape = tile.getRenderShape();
        if (shape == 1 || shape == 6 || shape == 2) {
            // Plants, crops and torches are lit from all round, as in the world.
            t.begin();
            t.normal(0.0F, 0.0F, 0.0F);
            if (this.itemLight != -1) {
                t.tex2(LightColor.glowing(this.itemLight, tile.getItemGlow(0, data)));
            }

            if (shape == 1) {
                this.tesselateCrossTexture(tile, data, -0.5, -0.5, -0.5);
            } else if (shape == 6) {
                this.tesselateRowTexture(tile, data, -0.5, -0.5, -0.5);
            } else {
                this.tesselateTorch(tile, -0.5, -0.5, -0.5, 0.0, 0.0);
            }

            t.end();
        } else if (canRender(shape)) {
            RenderSystem.translate(-0.5F, -0.5F, -0.5F);
            t.begin();
            if (shape == 13) {
                // The cactus's sides are set in from the edge of its place.
                tile.updateDefaultShape();
                float s = 0.0625F;
                this.renderFaceUp(tile, 0.0, 0.0, 0.0, tile.getTexture(0, data));
                this.renderFaceDown(tile, 0.0, 0.0, 0.0, tile.getTexture(1, data));
                t.addOffset(0.0F, 0.0F, s);
                this.renderNorth(tile, 0.0, 0.0, 0.0, tile.getTexture(2, data));
                t.addOffset(0.0F, 0.0F, -s * 2.0F);
                this.renderSouth(tile, 0.0, 0.0, 0.0, tile.getTexture(3, data));
                t.addOffset(s, 0.0F, s);
                this.renderWest(tile, 0.0, 0.0, 0.0, tile.getTexture(4, data));
                t.addOffset(-s * 2.0F, 0.0F, 0.0F);
                this.renderEast(tile, 0.0, 0.0, 0.0, tile.getTexture(5, data));
                t.addOffset(s, 0.0F, 0.0F);
            } else if (shape == 10) {
                // Stairs: a full-width slab and the step on it.
                tile.setShape(0.0F, 0.0F, 0.0F, 1.0F, 1.0F, 0.5F);
                this.renderItemFaces(tile, data);
                tile.setShape(0.0F, 0.0F, 0.5F, 1.0F, 0.5F, 1.0F);
                this.renderItemFaces(tile, data);
                tile.setShape(0.0F, 0.0F, 0.0F, 1.0F, 1.0F, 1.0F);
            } else if (shape == 11) {
                // A fence: two posts and the two rails between them.
                float w = 0.125F;
                tile.setShape(0.5F - w, 0.0F, 0.0F, 0.5F + w, 1.0F, w * 2.0F);
                this.renderItemFaces(tile, data);
                tile.setShape(0.5F - w, 0.0F, 1.0F - w * 2.0F, 0.5F + w, 1.0F, 1.0F);
                this.renderItemFaces(tile, data);
                w = 0.0625F;
                tile.setShape(0.5F - w, 1.0F - w * 3.0F, -w * 2.0F, 0.5F + w, 1.0F - w, 1.0F + w * 2.0F);
                this.renderItemFaces(tile, data);
                tile.setShape(0.5F - w, 0.5F - w * 3.0F, -w * 2.0F, 0.5F + w, 0.5F - w, 1.0F + w * 2.0F);
                this.renderItemFaces(tile, data);
                tile.setShape(0.0F, 0.0F, 0.0F, 1.0F, 1.0F, 1.0F);
            } else {
                // A piston is shown facing up.
                tile.updateDefaultShape();
                this.renderItemFaces(tile, shape == 16 ? 1 : data);
            }

            t.end();
            RenderSystem.translate(0.5F, 0.5F, 0.5F);
        }
    }

    /** Draws the six faces of a block's current shape with the textures of an item of this data. */
    private void renderItemFaces(Tile tile, int data) {
        for (int face = 0; face < 6; face++) {
            if (this.itemLight != -1) {
                this.t.tex2(LightColor.glowing(this.itemLight, tile.getItemGlow(face, data)));
            }

            this.renderFace(tile, face, 0.0, 0.0, 0.0, tile.getTexture(face, data));
        }
    }

    /** Whether {@code tex} is the plain side of a grass block, which gets the biome-coloured fringe drawn over it. */
    private static boolean isGrassSide(Tile tt, Icon tex) {
        return tt instanceof GrassTile && tex == ((GrassTile)tt).getSideIcon();
    }

    public static boolean canRender(int renderShape) {
        if (renderShape == 0) {
            return true;
        } else if (renderShape == 13) {
            return true;
        } else if (renderShape == 10) {
            return true;
        } else {
            return renderShape == 11 ? true : renderShape == 16;
        }
    }
}
