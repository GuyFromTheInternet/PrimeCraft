package net.minecraft.client.renderer;

import net.minecraft.world.level.tile.GrassTile;
import net.minecraft.world.level.tile.FireTile;
import net.minecraft.client.renderer.texture.Icon;
import net.minecraft.client.renderer.texture.FlippedIcon;
import net.minecraft.Direction;
import net.minecraft.client.Minecraft;
import net.minecraft.world.level.Level;
import net.minecraft.world.level.LevelSource;
import net.minecraft.world.level.material.Material;
import net.minecraft.world.level.tile.BedTile;
import net.minecraft.world.level.tile.DiodeTile;
import net.minecraft.world.level.tile.DoorTile;
import net.minecraft.world.level.tile.LiquidTile;
import net.minecraft.world.level.tile.PistonArmTile;
import net.minecraft.world.level.tile.PistonBaseTile;
import net.minecraft.world.level.tile.RailTile;
import net.minecraft.world.level.tile.RedStoneDustTile;
import net.minecraft.world.level.tile.ScaffoldTile;
import net.minecraft.world.level.tile.Tile;
import net.minecraft.world.phys.Vec3;
import org.lwjgl.opengl.GL11;
import util.Mth;

public class TileRenderer {
    private LevelSource level;
    private Icon fixedTexture = null;
    private boolean noCulling = false;
    public static boolean fancyGraphics = true;
    public boolean useColor = true;
    private int northRotation = 0;
    private int southRotation = 0;
    private int eastRotation = 0;
    private int westRotation = 0;
    private int downRotation = 0;
    private int upRotation = 0;
    private boolean applyAmbienceOcclusion;
    private float ll000;
    private float llx00;
    private float ll0y0;
    private float ll00z;
    private float llX00;
    private float ll0Y0;
    private float ll00Z;
    private float llxyz;
    private float llxy0;
    private float llxyZ;
    private float ll0yz;
    private float ll0yZ;
    private float llXyz;
    private float llXy0;
    private float llXyZ;
    private float llxYz;
    private float llxY0;
    private float llxYZ;
    private float ll0Yz;
    private float llXYz;
    private float llXY0;
    private float ll0YZ;
    private float llXYZ;
    private float llx0z;
    private float llX0z;
    private float llx0Z;
    private float llX0Z;
    private int blsmooth = 1;
    private float c1r;
    private float c2r;
    private float c3r;
    private float c4r;
    private float c1g;
    private float c2g;
    private float c3g;
    private float c4g;
    private float c1b;
    private float c2b;
    private float c3b;
    private float c4b;
    private boolean llTrans0Yz;
    private boolean llTransXY0;
    private boolean llTransxY0;
    private boolean llTrans0YZ;
    private boolean llTransx0z;
    private boolean llTransX0Z;
    private boolean llTransx0Z;
    private boolean llTransX0z;
    private boolean llTrans0yz;
    private boolean llTransXy0;
    private boolean llTransxy0;
    private boolean llTrans0yZ;

    /** The flowing liquid texture covers this many blocks in each direction. */
    private static final float LIQUID_FLOW_SPAN = 2.0F;

    public TileRenderer(LevelSource level) {
        this.level = level;
    }

    public TileRenderer() {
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

    public boolean tesselateInWorld(Tile tt, int x, int y, int z) {
        int shape = tt.getRenderShape();
        tt.updateShape(this.level, x, y, z);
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
        Tesselator t = Tesselator.instance;
        int data = this.level.getData(x, y, z);
        int direction = BedTile.getDirection(data);
        boolean isHead = BedTile.isHeadPiece(data);
        float c10 = 0.5F;
        float c11 = 1.0F;
        float c2 = 0.8F;
        float c3 = 0.6F;
        float r11 = c11;
        float g11 = c11;
        float b11 = c11;
        float r10 = c10;
        float r2 = c2;
        float r3 = c3;
        float g10 = c10;
        float g2 = c2;
        float g3 = c3;
        float b10 = c10;
        float b2 = c2;
        float b3 = c3;
        float centerBrightness = tt.getBrightness(this.level, x, y, z);
        t.color(r10 * centerBrightness, g10 * centerBrightness, b10 * centerBrightness);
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
        float brightness = tt.getBrightness(this.level, x, y + 1, z);
        t.color(r11 * brightness, g11 * brightness, b11 * brightness);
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
            float br = tt.getBrightness(this.level, x, y, z - 1);
            if (tt.zz0 > 0.0) {
                br = centerBrightness;
            }

            t.color(r2 * br, g2 * br, b2 * br);
            this.renderNorth(tt, x, y, z, flipU(flipEdge == 2, tt.getTexture(this.level, x, y, z, 2)));
        }

        if (skipEdge != 3 && (this.noCulling || tt.shouldRenderFace(this.level, x, y, z + 1, 3))) {
            float br = tt.getBrightness(this.level, x, y, z + 1);
            if (tt.zz1 < 1.0) {
                br = centerBrightness;
            }

            t.color(r2 * br, g2 * br, b2 * br);
            this.renderSouth(tt, x, y, z, flipU(flipEdge == 3, tt.getTexture(this.level, x, y, z, 3)));
        }

        if (skipEdge != 4 && (this.noCulling || tt.shouldRenderFace(this.level, x - 1, y, z, 4))) {
            float br = tt.getBrightness(this.level, x - 1, y, z);
            if (tt.xx0 > 0.0) {
                br = centerBrightness;
            }

            t.color(r3 * br, g3 * br, b3 * br);
            this.renderWest(tt, x, y, z, flipU(flipEdge == 4, tt.getTexture(this.level, x, y, z, 4)));
        }

        if (skipEdge != 5 && (this.noCulling || tt.shouldRenderFace(this.level, x + 1, y, z, 5))) {
            float br = tt.getBrightness(this.level, x + 1, y, z);
            if (tt.xx1 < 1.0) {
                br = centerBrightness;
            }

            t.color(r3 * br, g3 * br, b3 * br);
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
        Tesselator t = Tesselator.instance;
        float br = tt.getBrightness(this.level, x, y, z);
        if (Tile.lightEmission[tt.id] > 0) {
            br = 1.0F;
        }

        t.color(br, br, br);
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
        Tesselator t = Tesselator.instance;
        float br = tt.getBrightness(this.level, x, y, z);
        if (Tile.lightEmission[tt.id] > 0) {
            br = (br + 1.0F) * 0.5F;
        }

        t.color(br, br, br);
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

    private void renderPistonSideY(double x0, double x1, double y0, double y1, double z0, double z1, float br, double w) {
        Icon tex = this.fixedTexture != null ? this.fixedTexture : Tile.pistonArm.getSideIcon();
        Tesselator t = Tesselator.instance;
        double u = tex.getU(0);
        double v = tex.getV(0);
        double u1 = tex.getU(w - 0.01);
        double v1 = tex.getV(4.0F - 0.01);
        t.color(br, br, br);
        t.vertexUV(x0, y1, z0, u1, v);
        t.vertexUV(x0, y0, z0, u, v);
        t.vertexUV(x1, y0, z1, u, v1);
        t.vertexUV(x1, y1, z1, u1, v1);
    }

    private void renderPistonSideZ(double x0, double x1, double y0, double y1, double z0, double z1, float br, double w) {
        Icon tex = this.fixedTexture != null ? this.fixedTexture : Tile.pistonArm.getSideIcon();
        Tesselator t = Tesselator.instance;
        double u = tex.getU(0);
        double v = tex.getV(0);
        double u1 = tex.getU(w - 0.01);
        double v1 = tex.getV(4.0F - 0.01);
        t.color(br, br, br);
        t.vertexUV(x0, y0, z1, u1, v);
        t.vertexUV(x0, y0, z0, u, v);
        t.vertexUV(x1, y1, z0, u, v1);
        t.vertexUV(x1, y1, z1, u1, v1);
    }

    private void renderPistonSideX(double x0, double x1, double y0, double y1, double z0, double z1, float br, double w) {
        Icon tex = this.fixedTexture != null ? this.fixedTexture : Tile.pistonArm.getSideIcon();
        Tesselator t = Tesselator.instance;
        double u = tex.getU(0);
        double v = tex.getV(0);
        double u1 = tex.getU(w - 0.01);
        double v1 = tex.getV(4.0F - 0.01);
        t.color(br, br, br);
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
        float br = tt.getBrightness(this.level, x, y, z);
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
                this.renderPistonSideY(x + 0.375F, x + 0.625F, y + 0.25F, y + 0.25F + length, z + 0.625F, z + 0.625F, br * 0.8F, w);
                this.renderPistonSideY(x + 0.625F, x + 0.375F, y + 0.25F, y + 0.25F + length, z + 0.375F, z + 0.375F, br * 0.8F, w);
                this.renderPistonSideY(x + 0.375F, x + 0.375F, y + 0.25F, y + 0.25F + length, z + 0.375F, z + 0.625F, br * 0.6F, w);
                this.renderPistonSideY(x + 0.625F, x + 0.625F, y + 0.25F, y + 0.25F + length, z + 0.625F, z + 0.375F, br * 0.6F, w);
                break;
            case 1:
                tt.setShape(0.0F, 0.75F, 0.0F, 1.0F, 1.0F, 1.0F);
                this.tesselateBlockInWorld(tt, x, y, z);
                this.renderPistonSideY(x + 0.375F, x + 0.625F, y - 0.25F + 1.0F - length, y - 0.25F + 1.0F, z + 0.625F, z + 0.625F, br * 0.8F, w);
                this.renderPistonSideY(x + 0.625F, x + 0.375F, y - 0.25F + 1.0F - length, y - 0.25F + 1.0F, z + 0.375F, z + 0.375F, br * 0.8F, w);
                this.renderPistonSideY(x + 0.375F, x + 0.375F, y - 0.25F + 1.0F - length, y - 0.25F + 1.0F, z + 0.375F, z + 0.625F, br * 0.6F, w);
                this.renderPistonSideY(x + 0.625F, x + 0.625F, y - 0.25F + 1.0F - length, y - 0.25F + 1.0F, z + 0.625F, z + 0.375F, br * 0.6F, w);
                break;
            case 2:
                this.eastRotation = 1;
                this.westRotation = 2;
                tt.setShape(0.0F, 0.0F, 0.0F, 1.0F, 1.0F, 0.25F);
                this.tesselateBlockInWorld(tt, x, y, z);
                this.renderPistonSideZ(x + 0.375F, x + 0.375F, y + 0.625F, y + 0.375F, z + 0.25F, z + 0.25F + length, br * 0.6F, w);
                this.renderPistonSideZ(x + 0.625F, x + 0.625F, y + 0.375F, y + 0.625F, z + 0.25F, z + 0.25F + length, br * 0.6F, w);
                this.renderPistonSideZ(x + 0.375F, x + 0.625F, y + 0.375F, y + 0.375F, z + 0.25F, z + 0.25F + length, br * 0.5F, w);
                this.renderPistonSideZ(x + 0.625F, x + 0.375F, y + 0.625F, y + 0.625F, z + 0.25F, z + 0.25F + length, br, w);
                break;
            case 3:
                this.eastRotation = 2;
                this.westRotation = 1;
                this.downRotation = 3;
                this.upRotation = 3;
                tt.setShape(0.0F, 0.0F, 0.75F, 1.0F, 1.0F, 1.0F);
                this.tesselateBlockInWorld(tt, x, y, z);
                this.renderPistonSideZ(x + 0.375F, x + 0.375F, y + 0.625F, y + 0.375F, z - 0.25F + 1.0F - length, z - 0.25F + 1.0F, br * 0.6F, w);
                this.renderPistonSideZ(x + 0.625F, x + 0.625F, y + 0.375F, y + 0.625F, z - 0.25F + 1.0F - length, z - 0.25F + 1.0F, br * 0.6F, w);
                this.renderPistonSideZ(x + 0.375F, x + 0.625F, y + 0.375F, y + 0.375F, z - 0.25F + 1.0F - length, z - 0.25F + 1.0F, br * 0.5F, w);
                this.renderPistonSideZ(x + 0.625F, x + 0.375F, y + 0.625F, y + 0.625F, z - 0.25F + 1.0F - length, z - 0.25F + 1.0F, br, w);
                break;
            case 4:
                this.northRotation = 1;
                this.southRotation = 2;
                this.downRotation = 2;
                this.upRotation = 1;
                tt.setShape(0.0F, 0.0F, 0.0F, 0.25F, 1.0F, 1.0F);
                this.tesselateBlockInWorld(tt, x, y, z);
                this.renderPistonSideX(x + 0.25F, x + 0.25F + length, y + 0.375F, y + 0.375F, z + 0.625F, z + 0.375F, br * 0.5F, w);
                this.renderPistonSideX(x + 0.25F, x + 0.25F + length, y + 0.625F, y + 0.625F, z + 0.375F, z + 0.625F, br, w);
                this.renderPistonSideX(x + 0.25F, x + 0.25F + length, y + 0.375F, y + 0.625F, z + 0.375F, z + 0.375F, br * 0.6F, w);
                this.renderPistonSideX(x + 0.25F, x + 0.25F + length, y + 0.625F, y + 0.375F, z + 0.625F, z + 0.625F, br * 0.6F, w);
                break;
            case 5:
                this.northRotation = 2;
                this.southRotation = 1;
                this.downRotation = 1;
                this.upRotation = 2;
                tt.setShape(0.75F, 0.0F, 0.0F, 1.0F, 1.0F, 1.0F);
                this.tesselateBlockInWorld(tt, x, y, z);
                this.renderPistonSideX(x - 0.25F + 1.0F - length, x - 0.25F + 1.0F, y + 0.375F, y + 0.375F, z + 0.625F, z + 0.375F, br * 0.5F, w);
                this.renderPistonSideX(x - 0.25F + 1.0F - length, x - 0.25F + 1.0F, y + 0.625F, y + 0.625F, z + 0.375F, z + 0.625F, br, w);
                this.renderPistonSideX(x - 0.25F + 1.0F - length, x - 0.25F + 1.0F, y + 0.375F, y + 0.625F, z + 0.375F, z + 0.375F, br * 0.6F, w);
                this.renderPistonSideX(x - 0.25F + 1.0F - length, x - 0.25F + 1.0F, y + 0.625F, y + 0.375F, z + 0.625F, z + 0.625F, br * 0.6F, w);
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
        Tesselator t = Tesselator.instance;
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

        float br = tt.getBrightness(this.level, x, y, z);
        if (Tile.lightEmission[tt.id] > 0) {
            br = 1.0F;
        }

        t.color(br, br, br);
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
        corners[0] = Vec3.newTemp(-xv, 0.0, -zv);
        corners[1] = Vec3.newTemp(xv, 0.0, -zv);
        corners[2] = Vec3.newTemp(xv, 0.0, zv);
        corners[3] = Vec3.newTemp(-xv, 0.0, zv);
        corners[4] = Vec3.newTemp(-xv, yv, -zv);
        corners[5] = Vec3.newTemp(xv, yv, -zv);
        corners[6] = Vec3.newTemp(xv, yv, zv);
        corners[7] = Vec3.newTemp(-xv, yv, zv);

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

            t.vertexUV(c0.x, c0.y, c0.z, u0, v1);
            t.vertexUV(c1.x, c1.y, c1.z, u1, v1);
            t.vertexUV(c2.x, c2.y, c2.z, u1, v0);
            t.vertexUV(c3.x, c3.y, c3.z, u0, v0);
        }

        return true;
    }

    public boolean tesselateFireInWorld(Tile tt, int x, int y, int z) {
        Tesselator t = Tesselator.instance;
        Icon tex = ((FireTile)tt).getLayerIcon(0);
        Icon tex2 = ((FireTile)tt).getLayerIcon(1);
        if (this.fixedTexture != null) {
            tex = this.fixedTexture;
            tex2 = this.fixedTexture;
        }

        float br = tt.getBrightness(this.level, x, y, z);
        t.color(br, br, br);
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
        Tesselator t = Tesselator.instance;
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

        float br = tt.getBrightness(this.level, x, y, z);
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

        t.color(br * red, br * green, br * blue);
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
            t.color(br, br, br);
            t.vertexUV(x1, y + 0.015625F, z1, ou1, ov1);
            t.vertexUV(x1, y + 0.015625F, o, ou1, ov0);
            t.vertexUV(x0, y + 0.015625F, o, ou0, ov0);
            t.vertexUV(x0, y + 0.015625F, z1, ou0, ov1);
        } else {
            t.vertexUV(x1, y + 0.015625F, z1, u1, v1);
            t.vertexUV(x1, y + 0.015625F, o, u0, v1);
            t.vertexUV(x0, y + 0.015625F, o, u0, v0);
            t.vertexUV(x0, y + 0.015625F, z1, u1, v0);
            t.color(br, br, br);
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
                t.color(br * red, br * green, br * blue);
                t.vertexUV(x + 0.015625F, y + 1 + 0.021875F, z + 1, u1, v0);
                t.vertexUV(x + 0.015625F, y + 0, z + 1, u0, v0);
                t.vertexUV(x + 0.015625F, y + 0, z + 0, u0, v1);
                t.vertexUV(x + 0.015625F, y + 1 + 0.021875F, z + 0, u1, v1);
                t.color(br, br, br);
                t.vertexUV(x + 0.015625F, y + 1 + 0.021875F, z + 1, ou1, ov0);
                t.vertexUV(x + 0.015625F, y + 0, z + 1, ou0, ov0);
                t.vertexUV(x + 0.015625F, y + 0, z + 0, ou0, ov1);
                t.vertexUV(x + 0.015625F, y + 1 + 0.021875F, z + 0, ou1, ov1);
            }

            if (this.level.isSolidTile(x + 1, y, z) && this.level.getTile(x + 1, y + 1, z) == Tile.redStoneDust.id) {
                t.color(br * red, br * green, br * blue);
                t.vertexUV(x + 1 - 0.015625F, y + 0, z + 1, u0, v1);
                t.vertexUV(x + 1 - 0.015625F, y + 1 + 0.021875F, z + 1, u1, v1);
                t.vertexUV(x + 1 - 0.015625F, y + 1 + 0.021875F, z + 0, u1, v0);
                t.vertexUV(x + 1 - 0.015625F, y + 0, z + 0, u0, v0);
                t.color(br, br, br);
                t.vertexUV(x + 1 - 0.015625F, y + 0, z + 1, ou0, ov1);
                t.vertexUV(x + 1 - 0.015625F, y + 1 + 0.021875F, z + 1, ou1, ov1);
                t.vertexUV(x + 1 - 0.015625F, y + 1 + 0.021875F, z + 0, ou1, ov0);
                t.vertexUV(x + 1 - 0.015625F, y + 0, z + 0, ou0, ov0);
            }

            if (this.level.isSolidTile(x, y, z - 1) && this.level.getTile(x, y + 1, z - 1) == Tile.redStoneDust.id) {
                t.color(br * red, br * green, br * blue);
                t.vertexUV(x + 1, y + 0, z + 0.015625F, u0, v1);
                t.vertexUV(x + 1, y + 1 + 0.021875F, z + 0.015625F, u1, v1);
                t.vertexUV(x + 0, y + 1 + 0.021875F, z + 0.015625F, u1, v0);
                t.vertexUV(x + 0, y + 0, z + 0.015625F, u0, v0);
                t.color(br, br, br);
                t.vertexUV(x + 1, y + 0, z + 0.015625F, ou0, ov1);
                t.vertexUV(x + 1, y + 1 + 0.021875F, z + 0.015625F, ou1, ov1);
                t.vertexUV(x + 0, y + 1 + 0.021875F, z + 0.015625F, ou1, ov0);
                t.vertexUV(x + 0, y + 0, z + 0.015625F, ou0, ov0);
            }

            if (this.level.isSolidTile(x, y, z + 1) && this.level.getTile(x, y + 1, z + 1) == Tile.redStoneDust.id) {
                t.color(br * red, br * green, br * blue);
                t.vertexUV(x + 1, y + 1 + 0.021875F, z + 1 - 0.015625F, u1, v0);
                t.vertexUV(x + 1, y + 0, z + 1 - 0.015625F, u0, v0);
                t.vertexUV(x + 0, y + 0, z + 1 - 0.015625F, u0, v1);
                t.vertexUV(x + 0, y + 1 + 0.021875F, z + 1 - 0.015625F, u1, v1);
                t.color(br, br, br);
                t.vertexUV(x + 1, y + 1 + 0.021875F, z + 1 - 0.015625F, ou1, ov0);
                t.vertexUV(x + 1, y + 0, z + 1 - 0.015625F, ou0, ov0);
                t.vertexUV(x + 0, y + 0, z + 1 - 0.015625F, ou0, ov1);
                t.vertexUV(x + 0, y + 1 + 0.021875F, z + 1 - 0.015625F, ou1, ov1);
            }
        }

        return true;
    }

    public boolean tesselateRailInWorld(RailTile railTile, int x, int y, int z) {
        Tesselator t = Tesselator.instance;
        int data = this.level.getData(x, y, z);
        Icon tex = railTile.getTexture(0, data);
        if (this.fixedTexture != null) {
            tex = this.fixedTexture;
        }

        if (railTile.isStraightOnly()) {
            data &= 7;
        }

        float br = railTile.getBrightness(this.level, x, y, z);
        t.color(br, br, br);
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
        Tesselator t = Tesselator.instance;
        Icon tex = tt.getTexture(0);
        if (this.fixedTexture != null) {
            tex = this.fixedTexture;
        }

        float br = tt.getBrightness(this.level, x, y, z);
        t.color(br, br, br);
        double u0 = tex.getU(0.0);
        double u1 = tex.getU(15.99F);
        double v0 = tex.getV(0.0);
        double v1 = tex.getV(15.99F);
        int face = this.level.getData(x, y, z);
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
        Tesselator t = Tesselator.instance;
        float br = tt.getBrightness(this.level, x, y, z);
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

        t.color(br * r, br * g, br * b);
        double xt = x;
        double yt = y;
        double zt = z;
        if (tt == Tile.tallgrass) {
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
        Tesselator t = Tesselator.instance;
        float br = tt.getBrightness(this.level, x, y, z);
        t.color(br, br, br);
        this.tesselateRowTexture(tt, this.level.getData(x, y, z), x, y - 0.0625F, z);
        return true;
    }

    public void tesselateTorch(Tile tt, double x, double y, double z, double xxa, double zza) {
        Tesselator t = Tesselator.instance;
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
        Tesselator t = Tesselator.instance;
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
        Tesselator t = Tesselator.instance;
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
        Tesselator t = Tesselator.instance;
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
        float c10 = 0.5F;
        float c11 = 1.0F;
        float c2 = 0.8F;
        float c3 = 0.6F;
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
            float br = tt.getBrightness(this.level, x, y, z);
            t.color(c11 * br * r, c11 * br * g, c11 * br * b);
            t.vertexUV(x + 0, y + h0, z + 0, tex.getU(8.0 - c - s), tex.getV(8.0 - c + s));
            t.vertexUV(x + 0, y + h1, z + 1, tex.getU(8.0 - c + s), tex.getV(8.0 + c + s));
            t.vertexUV(x + 1, y + h2, z + 1, tex.getU(8.0 + c + s), tex.getV(8.0 + c - s));
            t.vertexUV(x + 1, y + h3, z + 0, tex.getU(8.0 + c - s), tex.getV(8.0 - c - s));
        }

        if (this.noCulling || down) {
            float br = tt.getBrightness(this.level, x, y - 1, z);
            t.color(c10 * br, c10 * br, c10 * br);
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
                float br = tt.getBrightness(this.level, xt, yt, zt);
                if (face < 2) {
                    br *= c2;
                } else {
                    br *= c3;
                }

                t.color(c11 * br * r, c11 * br * g, c11 * br * b);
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

    public void renderBlock(Tile tt, Level level, int x, int y, int z) {
        float c10 = 0.5F;
        float c11 = 1.0F;
        float c2 = 0.8F;
        float c3 = 0.6F;
        Tesselator t = Tesselator.instance;
        t.begin();
        float center = tt.getBrightness(level, x, y, z);
        float br = tt.getBrightness(level, x, y - 1, z);
        if (br < center) {
            br = center;
        }

        t.color(c10 * br, c10 * br, c10 * br);
        this.renderFaceUp(tt, -0.5, -0.5, -0.5, tt.getTexture(0));
        br = tt.getBrightness(level, x, y + 1, z);
        if (br < center) {
            br = center;
        }

        t.color(c11 * br, c11 * br, c11 * br);
        this.renderFaceDown(tt, -0.5, -0.5, -0.5, tt.getTexture(1));
        br = tt.getBrightness(level, x, y, z - 1);
        if (br < center) {
            br = center;
        }

        t.color(c2 * br, c2 * br, c2 * br);
        this.renderNorth(tt, -0.5, -0.5, -0.5, tt.getTexture(2));
        br = tt.getBrightness(level, x, y, z + 1);
        if (br < center) {
            br = center;
        }

        t.color(c2 * br, c2 * br, c2 * br);
        this.renderSouth(tt, -0.5, -0.5, -0.5, tt.getTexture(3));
        br = tt.getBrightness(level, x - 1, y, z);
        if (br < center) {
            br = center;
        }

        t.color(c3 * br, c3 * br, c3 * br);
        this.renderWest(tt, -0.5, -0.5, -0.5, tt.getTexture(4));
        br = tt.getBrightness(level, x + 1, y, z);
        if (br < center) {
            br = center;
        }

        t.color(c3 * br, c3 * br, c3 * br);
        this.renderEast(tt, -0.5, -0.5, -0.5, tt.getTexture(5));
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

        return Minecraft.useAmbientOcclusion()
            ? this.tesselateBlockInWorldWithAmbienceOcclusion(tt, x, y, z, r, g, b)
            : this.tesselateBlockInWorld(tt, x, y, z, r, g, b);
    }

    public boolean tesselateBlockInWorldWithAmbienceOcclusion(Tile tt, int pX, int pY, int pZ, float pBaseRed, float pBaseGreen, float pBaseBlue) {
        this.applyAmbienceOcclusion = true;
        boolean i = false;
        float ll1 = this.ll000;
        float ll2 = this.ll000;
        float ll3 = this.ll000;
        float ll4 = this.ll000;
        boolean tint0 = true;
        boolean tint1 = true;
        boolean tint2 = true;
        boolean tint3 = true;
        boolean tint4 = true;
        boolean tint5 = true;
        this.ll000 = tt.getBrightness(this.level, pX, pY, pZ);
        this.llx00 = tt.getBrightness(this.level, pX - 1, pY, pZ);
        this.ll0y0 = tt.getBrightness(this.level, pX, pY - 1, pZ);
        this.ll00z = tt.getBrightness(this.level, pX, pY, pZ - 1);
        this.llX00 = tt.getBrightness(this.level, pX + 1, pY, pZ);
        this.ll0Y0 = tt.getBrightness(this.level, pX, pY + 1, pZ);
        this.ll00Z = tt.getBrightness(this.level, pX, pY, pZ + 1);
        this.llTransXY0 = Tile.transculent[this.level.getTile(pX + 1, pY + 1, pZ)];
        this.llTransXy0 = Tile.transculent[this.level.getTile(pX + 1, pY - 1, pZ)];
        this.llTransX0Z = Tile.transculent[this.level.getTile(pX + 1, pY, pZ + 1)];
        this.llTransX0z = Tile.transculent[this.level.getTile(pX + 1, pY, pZ - 1)];
        this.llTransxY0 = Tile.transculent[this.level.getTile(pX - 1, pY + 1, pZ)];
        this.llTransxy0 = Tile.transculent[this.level.getTile(pX - 1, pY - 1, pZ)];
        this.llTransx0z = Tile.transculent[this.level.getTile(pX - 1, pY, pZ - 1)];
        this.llTransx0Z = Tile.transculent[this.level.getTile(pX - 1, pY, pZ + 1)];
        this.llTrans0YZ = Tile.transculent[this.level.getTile(pX, pY + 1, pZ + 1)];
        this.llTrans0Yz = Tile.transculent[this.level.getTile(pX, pY + 1, pZ - 1)];
        this.llTrans0yZ = Tile.transculent[this.level.getTile(pX, pY - 1, pZ + 1)];
        this.llTrans0yz = Tile.transculent[this.level.getTile(pX, pY - 1, pZ - 1)];
        if (tt instanceof GrassTile) {
            tint5 = false;
            tint4 = false;
            tint3 = false;
            tint2 = false;
            tint0 = false;
        }

        if (this.fixedTexture != null) {
            tint5 = false;
            tint4 = false;
            tint3 = false;
            tint2 = false;
            tint0 = false;
        }

        if (this.noCulling || tt.shouldRenderFace(this.level, pX, pY - 1, pZ, 0)) {
            if (this.blsmooth <= 0) {
                ll4 = this.ll0y0;
                ll3 = this.ll0y0;
                ll2 = this.ll0y0;
                ll1 = this.ll0y0;
            } else {
                pY--;
                this.llxy0 = tt.getBrightness(this.level, pX - 1, pY, pZ);
                this.ll0yz = tt.getBrightness(this.level, pX, pY, pZ - 1);
                this.ll0yZ = tt.getBrightness(this.level, pX, pY, pZ + 1);
                this.llXy0 = tt.getBrightness(this.level, pX + 1, pY, pZ);
                if (!this.llTrans0yz && !this.llTransxy0) {
                    this.llxyz = this.llxy0;
                } else {
                    this.llxyz = tt.getBrightness(this.level, pX - 1, pY, pZ - 1);
                }

                if (!this.llTrans0yZ && !this.llTransxy0) {
                    this.llxyZ = this.llxy0;
                } else {
                    this.llxyZ = tt.getBrightness(this.level, pX - 1, pY, pZ + 1);
                }

                if (!this.llTrans0yz && !this.llTransXy0) {
                    this.llXyz = this.llXy0;
                } else {
                    this.llXyz = tt.getBrightness(this.level, pX + 1, pY, pZ - 1);
                }

                if (!this.llTrans0yZ && !this.llTransXy0) {
                    this.llXyZ = this.llXy0;
                } else {
                    this.llXyZ = tt.getBrightness(this.level, pX + 1, pY, pZ + 1);
                }

                pY++;
                ll1 = (this.llxyZ + this.llxy0 + this.ll0yZ + this.ll0y0) / 4.0F;
                ll4 = (this.ll0yZ + this.ll0y0 + this.llXyZ + this.llXy0) / 4.0F;
                ll3 = (this.ll0y0 + this.ll0yz + this.llXy0 + this.llXyz) / 4.0F;
                ll2 = (this.llxy0 + this.llxyz + this.ll0y0 + this.ll0yz) / 4.0F;
            }

            this.c1r = this.c2r = this.c3r = this.c4r = (tint0 ? pBaseRed : 1.0F) * 0.5F;
            this.c1g = this.c2g = this.c3g = this.c4g = (tint0 ? pBaseGreen : 1.0F) * 0.5F;
            this.c1b = this.c2b = this.c3b = this.c4b = (tint0 ? pBaseBlue : 1.0F) * 0.5F;
            this.c1r *= ll1;
            this.c1g *= ll1;
            this.c1b *= ll1;
            this.c2r *= ll2;
            this.c2g *= ll2;
            this.c2b *= ll2;
            this.c3r *= ll3;
            this.c3g *= ll3;
            this.c3b *= ll3;
            this.c4r *= ll4;
            this.c4g *= ll4;
            this.c4b *= ll4;
            this.renderFaceUp(tt, pX, pY, pZ, tt.getTexture(this.level, pX, pY, pZ, 0));
            i = true;
        }

        if (this.noCulling || tt.shouldRenderFace(this.level, pX, pY + 1, pZ, 1)) {
            if (this.blsmooth <= 0) {
                ll4 = this.ll0Y0;
                ll3 = this.ll0Y0;
                ll2 = this.ll0Y0;
                ll1 = this.ll0Y0;
            } else {
                pY++;
                this.llxY0 = tt.getBrightness(this.level, pX - 1, pY, pZ);
                this.llXY0 = tt.getBrightness(this.level, pX + 1, pY, pZ);
                this.ll0Yz = tt.getBrightness(this.level, pX, pY, pZ - 1);
                this.ll0YZ = tt.getBrightness(this.level, pX, pY, pZ + 1);
                if (!this.llTrans0Yz && !this.llTransxY0) {
                    this.llxYz = this.llxY0;
                } else {
                    this.llxYz = tt.getBrightness(this.level, pX - 1, pY, pZ - 1);
                }

                if (!this.llTrans0Yz && !this.llTransXY0) {
                    this.llXYz = this.llXY0;
                } else {
                    this.llXYz = tt.getBrightness(this.level, pX + 1, pY, pZ - 1);
                }

                if (!this.llTrans0YZ && !this.llTransxY0) {
                    this.llxYZ = this.llxY0;
                } else {
                    this.llxYZ = tt.getBrightness(this.level, pX - 1, pY, pZ + 1);
                }

                if (!this.llTrans0YZ && !this.llTransXY0) {
                    this.llXYZ = this.llXY0;
                } else {
                    this.llXYZ = tt.getBrightness(this.level, pX + 1, pY, pZ + 1);
                }

                pY--;
                ll4 = (this.llxYZ + this.llxY0 + this.ll0YZ + this.ll0Y0) / 4.0F;
                ll1 = (this.ll0YZ + this.ll0Y0 + this.llXYZ + this.llXY0) / 4.0F;
                ll2 = (this.ll0Y0 + this.ll0Yz + this.llXY0 + this.llXYz) / 4.0F;
                ll3 = (this.llxY0 + this.llxYz + this.ll0Y0 + this.ll0Yz) / 4.0F;
            }

            this.c1r = this.c2r = this.c3r = this.c4r = tint1 ? pBaseRed : 1.0F;
            this.c1g = this.c2g = this.c3g = this.c4g = tint1 ? pBaseGreen : 1.0F;
            this.c1b = this.c2b = this.c3b = this.c4b = tint1 ? pBaseBlue : 1.0F;
            this.c1r *= ll1;
            this.c1g *= ll1;
            this.c1b *= ll1;
            this.c2r *= ll2;
            this.c2g *= ll2;
            this.c2b *= ll2;
            this.c3r *= ll3;
            this.c3g *= ll3;
            this.c3b *= ll3;
            this.c4r *= ll4;
            this.c4g *= ll4;
            this.c4b *= ll4;
            this.renderFaceDown(tt, pX, pY, pZ, tt.getTexture(this.level, pX, pY, pZ, 1));
            i = true;
        }

        if (this.noCulling || tt.shouldRenderFace(this.level, pX, pY, pZ - 1, 2)) {
            if (this.blsmooth <= 0) {
                ll4 = this.ll00z;
                ll3 = this.ll00z;
                ll2 = this.ll00z;
                ll1 = this.ll00z;
            } else {
                pZ--;
                this.llx0z = tt.getBrightness(this.level, pX - 1, pY, pZ);
                this.ll0yz = tt.getBrightness(this.level, pX, pY - 1, pZ);
                this.ll0Yz = tt.getBrightness(this.level, pX, pY + 1, pZ);
                this.llX0z = tt.getBrightness(this.level, pX + 1, pY, pZ);
                if (!this.llTransx0z && !this.llTrans0yz) {
                    this.llxyz = this.llx0z;
                } else {
                    this.llxyz = tt.getBrightness(this.level, pX - 1, pY - 1, pZ);
                }

                if (!this.llTransx0z && !this.llTrans0Yz) {
                    this.llxYz = this.llx0z;
                } else {
                    this.llxYz = tt.getBrightness(this.level, pX - 1, pY + 1, pZ);
                }

                if (!this.llTransX0z && !this.llTrans0yz) {
                    this.llXyz = this.llX0z;
                } else {
                    this.llXyz = tt.getBrightness(this.level, pX + 1, pY - 1, pZ);
                }

                if (!this.llTransX0z && !this.llTrans0Yz) {
                    this.llXYz = this.llX0z;
                } else {
                    this.llXYz = tt.getBrightness(this.level, pX + 1, pY + 1, pZ);
                }

                pZ++;
                ll1 = (this.llx0z + this.llxYz + this.ll00z + this.ll0Yz) / 4.0F;
                ll2 = (this.ll00z + this.ll0Yz + this.llX0z + this.llXYz) / 4.0F;
                ll3 = (this.ll0yz + this.ll00z + this.llXyz + this.llX0z) / 4.0F;
                ll4 = (this.llxyz + this.llx0z + this.ll0yz + this.ll00z) / 4.0F;
            }

            this.c1r = this.c2r = this.c3r = this.c4r = (tint2 ? pBaseRed : 1.0F) * 0.8F;
            this.c1g = this.c2g = this.c3g = this.c4g = (tint2 ? pBaseGreen : 1.0F) * 0.8F;
            this.c1b = this.c2b = this.c3b = this.c4b = (tint2 ? pBaseBlue : 1.0F) * 0.8F;
            this.c1r *= ll1;
            this.c1g *= ll1;
            this.c1b *= ll1;
            this.c2r *= ll2;
            this.c2g *= ll2;
            this.c2b *= ll2;
            this.c3r *= ll3;
            this.c3g *= ll3;
            this.c3b *= ll3;
            this.c4r *= ll4;
            this.c4g *= ll4;
            this.c4b *= ll4;
            Icon tex = tt.getTexture(this.level, pX, pY, pZ, 2);
            this.renderNorth(tt, pX, pY, pZ, tex);
            if (fancyGraphics && this.fixedTexture == null && isGrassSide(tt, tex)) {
                this.c1r *= pBaseRed;
                this.c2r *= pBaseRed;
                this.c3r *= pBaseRed;
                this.c4r *= pBaseRed;
                this.c1g *= pBaseGreen;
                this.c2g *= pBaseGreen;
                this.c3g *= pBaseGreen;
                this.c4g *= pBaseGreen;
                this.c1b *= pBaseBlue;
                this.c2b *= pBaseBlue;
                this.c3b *= pBaseBlue;
                this.c4b *= pBaseBlue;
                this.renderNorth(tt, pX, pY, pZ, ((GrassTile)tt).getSideOverlayIcon());
            }

            i = true;
        }

        if (this.noCulling || tt.shouldRenderFace(this.level, pX, pY, pZ + 1, 3)) {
            if (this.blsmooth <= 0) {
                ll4 = this.ll00Z;
                ll3 = this.ll00Z;
                ll2 = this.ll00Z;
                ll1 = this.ll00Z;
            } else {
                pZ++;
                this.llx0Z = tt.getBrightness(this.level, pX - 1, pY, pZ);
                this.llX0Z = tt.getBrightness(this.level, pX + 1, pY, pZ);
                this.ll0yZ = tt.getBrightness(this.level, pX, pY - 1, pZ);
                this.ll0YZ = tt.getBrightness(this.level, pX, pY + 1, pZ);
                if (!this.llTransx0Z && !this.llTrans0yZ) {
                    this.llxyZ = this.llx0Z;
                } else {
                    this.llxyZ = tt.getBrightness(this.level, pX - 1, pY - 1, pZ);
                }

                if (!this.llTransx0Z && !this.llTrans0YZ) {
                    this.llxYZ = this.llx0Z;
                } else {
                    this.llxYZ = tt.getBrightness(this.level, pX - 1, pY + 1, pZ);
                }

                if (!this.llTransX0Z && !this.llTrans0yZ) {
                    this.llXyZ = this.llX0Z;
                } else {
                    this.llXyZ = tt.getBrightness(this.level, pX + 1, pY - 1, pZ);
                }

                if (!this.llTransX0Z && !this.llTrans0YZ) {
                    this.llXYZ = this.llX0Z;
                } else {
                    this.llXYZ = tt.getBrightness(this.level, pX + 1, pY + 1, pZ);
                }

                pZ--;
                ll1 = (this.llx0Z + this.llxYZ + this.ll00Z + this.ll0YZ) / 4.0F;
                ll4 = (this.ll00Z + this.ll0YZ + this.llX0Z + this.llXYZ) / 4.0F;
                ll3 = (this.ll0yZ + this.ll00Z + this.llXyZ + this.llX0Z) / 4.0F;
                ll2 = (this.llxyZ + this.llx0Z + this.ll0yZ + this.ll00Z) / 4.0F;
            }

            this.c1r = this.c2r = this.c3r = this.c4r = (tint3 ? pBaseRed : 1.0F) * 0.8F;
            this.c1g = this.c2g = this.c3g = this.c4g = (tint3 ? pBaseGreen : 1.0F) * 0.8F;
            this.c1b = this.c2b = this.c3b = this.c4b = (tint3 ? pBaseBlue : 1.0F) * 0.8F;
            this.c1r *= ll1;
            this.c1g *= ll1;
            this.c1b *= ll1;
            this.c2r *= ll2;
            this.c2g *= ll2;
            this.c2b *= ll2;
            this.c3r *= ll3;
            this.c3g *= ll3;
            this.c3b *= ll3;
            this.c4r *= ll4;
            this.c4g *= ll4;
            this.c4b *= ll4;
            Icon tex = tt.getTexture(this.level, pX, pY, pZ, 3);
            this.renderSouth(tt, pX, pY, pZ, tt.getTexture(this.level, pX, pY, pZ, 3));
            if (fancyGraphics && this.fixedTexture == null && isGrassSide(tt, tex)) {
                this.c1r *= pBaseRed;
                this.c2r *= pBaseRed;
                this.c3r *= pBaseRed;
                this.c4r *= pBaseRed;
                this.c1g *= pBaseGreen;
                this.c2g *= pBaseGreen;
                this.c3g *= pBaseGreen;
                this.c4g *= pBaseGreen;
                this.c1b *= pBaseBlue;
                this.c2b *= pBaseBlue;
                this.c3b *= pBaseBlue;
                this.c4b *= pBaseBlue;
                this.renderSouth(tt, pX, pY, pZ, ((GrassTile)tt).getSideOverlayIcon());
            }

            i = true;
        }

        if (this.noCulling || tt.shouldRenderFace(this.level, pX - 1, pY, pZ, 4)) {
            if (this.blsmooth <= 0) {
                ll4 = this.llx00;
                ll3 = this.llx00;
                ll2 = this.llx00;
                ll1 = this.llx00;
            } else {
                this.llxy0 = tt.getBrightness(this.level, --pX, pY - 1, pZ);
                this.llx0z = tt.getBrightness(this.level, pX, pY, pZ - 1);
                this.llx0Z = tt.getBrightness(this.level, pX, pY, pZ + 1);
                this.llxY0 = tt.getBrightness(this.level, pX, pY + 1, pZ);
                if (!this.llTransx0z && !this.llTransxy0) {
                    this.llxyz = this.llx0z;
                } else {
                    this.llxyz = tt.getBrightness(this.level, pX, pY - 1, pZ - 1);
                }

                if (!this.llTransx0Z && !this.llTransxy0) {
                    this.llxyZ = this.llx0Z;
                } else {
                    this.llxyZ = tt.getBrightness(this.level, pX, pY - 1, pZ + 1);
                }

                if (!this.llTransx0z && !this.llTransxY0) {
                    this.llxYz = this.llx0z;
                } else {
                    this.llxYz = tt.getBrightness(this.level, pX, pY + 1, pZ - 1);
                }

                if (!this.llTransx0Z && !this.llTransxY0) {
                    this.llxYZ = this.llx0Z;
                } else {
                    this.llxYZ = tt.getBrightness(this.level, pX, pY + 1, pZ + 1);
                }

                pX++;
                ll4 = (this.llxy0 + this.llxyZ + this.llx00 + this.llx0Z) / 4.0F;
                ll1 = (this.llx00 + this.llx0Z + this.llxY0 + this.llxYZ) / 4.0F;
                ll2 = (this.llx0z + this.llx00 + this.llxYz + this.llxY0) / 4.0F;
                ll3 = (this.llxyz + this.llxy0 + this.llx0z + this.llx00) / 4.0F;
            }

            this.c1r = this.c2r = this.c3r = this.c4r = (tint4 ? pBaseRed : 1.0F) * 0.6F;
            this.c1g = this.c2g = this.c3g = this.c4g = (tint4 ? pBaseGreen : 1.0F) * 0.6F;
            this.c1b = this.c2b = this.c3b = this.c4b = (tint4 ? pBaseBlue : 1.0F) * 0.6F;
            this.c1r *= ll1;
            this.c1g *= ll1;
            this.c1b *= ll1;
            this.c2r *= ll2;
            this.c2g *= ll2;
            this.c2b *= ll2;
            this.c3r *= ll3;
            this.c3g *= ll3;
            this.c3b *= ll3;
            this.c4r *= ll4;
            this.c4g *= ll4;
            this.c4b *= ll4;
            Icon tex = tt.getTexture(this.level, pX, pY, pZ, 4);
            this.renderWest(tt, pX, pY, pZ, tex);
            if (fancyGraphics && this.fixedTexture == null && isGrassSide(tt, tex)) {
                this.c1r *= pBaseRed;
                this.c2r *= pBaseRed;
                this.c3r *= pBaseRed;
                this.c4r *= pBaseRed;
                this.c1g *= pBaseGreen;
                this.c2g *= pBaseGreen;
                this.c3g *= pBaseGreen;
                this.c4g *= pBaseGreen;
                this.c1b *= pBaseBlue;
                this.c2b *= pBaseBlue;
                this.c3b *= pBaseBlue;
                this.c4b *= pBaseBlue;
                this.renderWest(tt, pX, pY, pZ, ((GrassTile)tt).getSideOverlayIcon());
            }

            i = true;
        }

        if (this.noCulling || tt.shouldRenderFace(this.level, pX + 1, pY, pZ, 5)) {
            if (this.blsmooth <= 0) {
                ll4 = this.llX00;
                ll3 = this.llX00;
                ll2 = this.llX00;
                ll1 = this.llX00;
            } else {
                this.llXy0 = tt.getBrightness(this.level, ++pX, pY - 1, pZ);
                this.llX0z = tt.getBrightness(this.level, pX, pY, pZ - 1);
                this.llX0Z = tt.getBrightness(this.level, pX, pY, pZ + 1);
                this.llXY0 = tt.getBrightness(this.level, pX, pY + 1, pZ);
                if (!this.llTransXy0 && !this.llTransX0z) {
                    this.llXyz = this.llX0z;
                } else {
                    this.llXyz = tt.getBrightness(this.level, pX, pY - 1, pZ - 1);
                }

                if (!this.llTransXy0 && !this.llTransX0Z) {
                    this.llXyZ = this.llX0Z;
                } else {
                    this.llXyZ = tt.getBrightness(this.level, pX, pY - 1, pZ + 1);
                }

                if (!this.llTransXY0 && !this.llTransX0z) {
                    this.llXYz = this.llX0z;
                } else {
                    this.llXYz = tt.getBrightness(this.level, pX, pY + 1, pZ - 1);
                }

                if (!this.llTransXY0 && !this.llTransX0Z) {
                    this.llXYZ = this.llX0Z;
                } else {
                    this.llXYZ = tt.getBrightness(this.level, pX, pY + 1, pZ + 1);
                }

                pX--;
                ll1 = (this.llXy0 + this.llXyZ + this.llX00 + this.llX0Z) / 4.0F;
                ll4 = (this.llX00 + this.llX0Z + this.llXY0 + this.llXYZ) / 4.0F;
                ll3 = (this.llX0z + this.llX00 + this.llXYz + this.llXY0) / 4.0F;
                ll2 = (this.llXyz + this.llXy0 + this.llX0z + this.llX00) / 4.0F;
            }

            this.c1r = this.c2r = this.c3r = this.c4r = (tint5 ? pBaseRed : 1.0F) * 0.6F;
            this.c1g = this.c2g = this.c3g = this.c4g = (tint5 ? pBaseGreen : 1.0F) * 0.6F;
            this.c1b = this.c2b = this.c3b = this.c4b = (tint5 ? pBaseBlue : 1.0F) * 0.6F;
            this.c1r *= ll1;
            this.c1g *= ll1;
            this.c1b *= ll1;
            this.c2r *= ll2;
            this.c2g *= ll2;
            this.c2b *= ll2;
            this.c3r *= ll3;
            this.c3g *= ll3;
            this.c3b *= ll3;
            this.c4r *= ll4;
            this.c4g *= ll4;
            this.c4b *= ll4;
            Icon tex = tt.getTexture(this.level, pX, pY, pZ, 5);
            this.renderEast(tt, pX, pY, pZ, tex);
            if (fancyGraphics && this.fixedTexture == null && isGrassSide(tt, tex)) {
                this.c1r *= pBaseRed;
                this.c2r *= pBaseRed;
                this.c3r *= pBaseRed;
                this.c4r *= pBaseRed;
                this.c1g *= pBaseGreen;
                this.c2g *= pBaseGreen;
                this.c3g *= pBaseGreen;
                this.c4g *= pBaseGreen;
                this.c1b *= pBaseBlue;
                this.c2b *= pBaseBlue;
                this.c3b *= pBaseBlue;
                this.c4b *= pBaseBlue;
                this.renderEast(tt, pX, pY, pZ, ((GrassTile)tt).getSideOverlayIcon());
            }

            i = true;
        }

        this.applyAmbienceOcclusion = false;
        return i;
    }

    public boolean tesselateBlockInWorld(Tile tt, int x, int y, int z, float r, float g, float b) {
        this.applyAmbienceOcclusion = false;
        Tesselator t = Tesselator.instance;
        boolean changed = false;
        float c10 = 0.5F;
        float c11 = 1.0F;
        float c2 = 0.8F;
        float c3 = 0.6F;
        float r11 = c11 * r;
        float g11 = c11 * g;
        float b11 = c11 * b;
        float r10 = c10;
        float r2 = c2;
        float r3 = c3;
        float g10 = c10;
        float g2 = c2;
        float g3 = c3;
        float b10 = c10;
        float b2 = c2;
        float b3 = c3;
        if (tt != Tile.grass) {
            r10 *= r;
            r2 *= r;
            r3 *= r;
            g10 *= g;
            g2 *= g;
            g3 *= g;
            b10 *= b;
            b2 *= b;
            b3 *= b;
        }

        float centerBrightness = tt.getBrightness(this.level, x, y, z);
        if (this.noCulling || tt.shouldRenderFace(this.level, x, y - 1, z, 0)) {
            float br = tt.getBrightness(this.level, x, y - 1, z);
            t.color(r10 * br, g10 * br, b10 * br);
            this.renderFaceUp(tt, x, y, z, tt.getTexture(this.level, x, y, z, 0));
            changed = true;
        }

        if (this.noCulling || tt.shouldRenderFace(this.level, x, y + 1, z, 1)) {
            float br = tt.getBrightness(this.level, x, y + 1, z);
            if (tt.yy1 != 1.0 && !tt.material.isLiquid()) {
                br = centerBrightness;
            }

            t.color(r11 * br, g11 * br, b11 * br);
            this.renderFaceDown(tt, x, y, z, tt.getTexture(this.level, x, y, z, 1));
            changed = true;
        }

        if (this.noCulling || tt.shouldRenderFace(this.level, x, y, z - 1, 2)) {
            float br = tt.getBrightness(this.level, x, y, z - 1);
            if (tt.zz0 > 0.0) {
                br = centerBrightness;
            }

            t.color(r2 * br, g2 * br, b2 * br);
            Icon tex = tt.getTexture(this.level, x, y, z, 2);
            this.renderNorth(tt, x, y, z, tex);
            if (fancyGraphics && this.fixedTexture == null && isGrassSide(tt, tex)) {
                t.color(r2 * br * r, g2 * br * g, b2 * br * b);
                this.renderNorth(tt, x, y, z, ((GrassTile)tt).getSideOverlayIcon());
            }

            changed = true;
        }

        if (this.noCulling || tt.shouldRenderFace(this.level, x, y, z + 1, 3)) {
            float br = tt.getBrightness(this.level, x, y, z + 1);
            if (tt.zz1 < 1.0) {
                br = centerBrightness;
            }

            t.color(r2 * br, g2 * br, b2 * br);
            Icon tex = tt.getTexture(this.level, x, y, z, 3);
            this.renderSouth(tt, x, y, z, tex);
            if (fancyGraphics && this.fixedTexture == null && isGrassSide(tt, tex)) {
                t.color(r2 * br * r, g2 * br * g, b2 * br * b);
                this.renderSouth(tt, x, y, z, ((GrassTile)tt).getSideOverlayIcon());
            }

            changed = true;
        }

        if (this.noCulling || tt.shouldRenderFace(this.level, x - 1, y, z, 4)) {
            float br = tt.getBrightness(this.level, x - 1, y, z);
            if (tt.xx0 > 0.0) {
                br = centerBrightness;
            }

            t.color(r3 * br, g3 * br, b3 * br);
            Icon tex = tt.getTexture(this.level, x, y, z, 4);
            this.renderWest(tt, x, y, z, tex);
            if (fancyGraphics && this.fixedTexture == null && isGrassSide(tt, tex)) {
                t.color(r3 * br * r, g3 * br * g, b3 * br * b);
                this.renderWest(tt, x, y, z, ((GrassTile)tt).getSideOverlayIcon());
            }

            changed = true;
        }

        if (this.noCulling || tt.shouldRenderFace(this.level, x + 1, y, z, 5)) {
            float br = tt.getBrightness(this.level, x + 1, y, z);
            if (tt.xx1 < 1.0) {
                br = centerBrightness;
            }

            t.color(r3 * br, g3 * br, b3 * br);
            Icon tex = tt.getTexture(this.level, x, y, z, 5);
            this.renderEast(tt, x, y, z, tex);
            if (fancyGraphics && this.fixedTexture == null && isGrassSide(tt, tex)) {
                t.color(r3 * br * r, g3 * br * g, b3 * br * b);
                this.renderEast(tt, x, y, z, ((GrassTile)tt).getSideOverlayIcon());
            }

            changed = true;
        }

        return changed;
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
        Tesselator t = Tesselator.instance;
        boolean changed = false;
        float c10 = 0.5F;
        float c11 = 1.0F;
        float c2 = 0.8F;
        float c3 = 0.6F;
        float r10 = c10 * r;
        float r11 = c11 * r;
        float r2 = c2 * r;
        float r3 = c3 * r;
        float g10 = c10 * g;
        float g11 = c11 * g;
        float g2 = c2 * g;
        float g3 = c3 * g;
        float b10 = c10 * b;
        float b11 = c11 * b;
        float b2 = c2 * b;
        float b3 = c3 * b;
        float s = 0.0625F;
        float centerBrightness = tt.getBrightness(this.level, x, y, z);
        if (this.noCulling || tt.shouldRenderFace(this.level, x, y - 1, z, 0)) {
            float br = tt.getBrightness(this.level, x, y - 1, z);
            t.color(r10 * br, g10 * br, b10 * br);
            this.renderFaceUp(tt, x, y, z, tt.getTexture(this.level, x, y, z, 0));
            changed = true;
        }

        if (this.noCulling || tt.shouldRenderFace(this.level, x, y + 1, z, 1)) {
            float br = tt.getBrightness(this.level, x, y + 1, z);
            if (tt.yy1 != 1.0 && !tt.material.isLiquid()) {
                br = centerBrightness;
            }

            t.color(r11 * br, g11 * br, b11 * br);
            this.renderFaceDown(tt, x, y, z, tt.getTexture(this.level, x, y, z, 1));
            changed = true;
        }

        if (this.noCulling || tt.shouldRenderFace(this.level, x, y, z - 1, 2)) {
            float br = tt.getBrightness(this.level, x, y, z - 1);
            if (tt.zz0 > 0.0) {
                br = centerBrightness;
            }

            t.color(r2 * br, g2 * br, b2 * br);
            t.addOffset(0.0F, 0.0F, s);
            this.renderNorth(tt, x, y, z, tt.getTexture(this.level, x, y, z, 2));
            t.addOffset(0.0F, 0.0F, -s);
            changed = true;
        }

        if (this.noCulling || tt.shouldRenderFace(this.level, x, y, z + 1, 3)) {
            float br = tt.getBrightness(this.level, x, y, z + 1);
            if (tt.zz1 < 1.0) {
                br = centerBrightness;
            }

            t.color(r2 * br, g2 * br, b2 * br);
            t.addOffset(0.0F, 0.0F, -s);
            this.renderSouth(tt, x, y, z, tt.getTexture(this.level, x, y, z, 3));
            t.addOffset(0.0F, 0.0F, s);
            changed = true;
        }

        if (this.noCulling || tt.shouldRenderFace(this.level, x - 1, y, z, 4)) {
            float br = tt.getBrightness(this.level, x - 1, y, z);
            if (tt.xx0 > 0.0) {
                br = centerBrightness;
            }

            t.color(r3 * br, g3 * br, b3 * br);
            t.addOffset(s, 0.0F, 0.0F);
            this.renderWest(tt, x, y, z, tt.getTexture(this.level, x, y, z, 4));
            t.addOffset(-s, 0.0F, 0.0F);
            changed = true;
        }

        if (this.noCulling || tt.shouldRenderFace(this.level, x + 1, y, z, 5)) {
            float br = tt.getBrightness(this.level, x + 1, y, z);
            if (tt.xx1 < 1.0) {
                br = centerBrightness;
            }

            t.color(r3 * br, g3 * br, b3 * br);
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
        Tesselator t = Tesselator.instance;
        DoorTile dt = (DoorTile)tt;
        boolean changed = false;
        float c10 = 0.5F;
        float c11 = 1.0F;
        float c2 = 0.8F;
        float c3 = 0.6F;
        float centerBrightness = tt.getBrightness(this.level, x, y, z);
        float br = tt.getBrightness(this.level, x, y - 1, z);
        if (dt.yy0 > 0.0) {
            br = centerBrightness;
        }

        if (Tile.lightEmission[tt.id] > 0) {
            br = 1.0F;
        }

        t.color(c10 * br, c10 * br, c10 * br);
        this.renderFaceUp(tt, x, y, z, tt.getTexture(this.level, x, y, z, 0));
        changed = true;
        br = tt.getBrightness(this.level, x, y + 1, z);
        if (dt.yy1 < 1.0) {
            br = centerBrightness;
        }

        if (Tile.lightEmission[tt.id] > 0) {
            br = 1.0F;
        }

        t.color(c11 * br, c11 * br, c11 * br);
        this.renderFaceDown(tt, x, y, z, tt.getTexture(this.level, x, y, z, 1));
        changed = true;
        br = tt.getBrightness(this.level, x, y, z - 1);
        if (dt.zz0 > 0.0) {
            br = centerBrightness;
        }

        if (Tile.lightEmission[tt.id] > 0) {
            br = 1.0F;
        }

        t.color(c2 * br, c2 * br, c2 * br);
        Icon tex = tt.getTexture(this.level, x, y, z, 2);
        this.renderNorth(tt, x, y, z, tex);
        changed = true;
        br = tt.getBrightness(this.level, x, y, z + 1);
        if (dt.zz1 < 1.0) {
            br = centerBrightness;
        }

        if (Tile.lightEmission[tt.id] > 0) {
            br = 1.0F;
        }

        t.color(c2 * br, c2 * br, c2 * br);
        tex = tt.getTexture(this.level, x, y, z, 3);
        this.renderSouth(tt, x, y, z, tex);
        changed = true;
        br = tt.getBrightness(this.level, x - 1, y, z);
        if (dt.xx0 > 0.0) {
            br = centerBrightness;
        }

        if (Tile.lightEmission[tt.id] > 0) {
            br = 1.0F;
        }

        t.color(c3 * br, c3 * br, c3 * br);
        tex = tt.getTexture(this.level, x, y, z, 4);
        this.renderWest(tt, x, y, z, tex);
        changed = true;
        br = tt.getBrightness(this.level, x + 1, y, z);
        if (dt.xx1 < 1.0) {
            br = centerBrightness;
        }

        if (Tile.lightEmission[tt.id] > 0) {
            br = 1.0F;
        }

        t.color(c3 * br, c3 * br, c3 * br);
        tex = tt.getTexture(this.level, x, y, z, 5);
        this.renderEast(tt, x, y, z, tex);
        changed = true;
        return changed;
    }

    public void renderFaceUp(Tile tt, double x, double y, double z, Icon tex) {
        Tesselator t = Tesselator.instance;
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
            t.color(this.c1r, this.c1g, this.c1b);
            t.vertexUV(x0, y0, z1, u2, v2);
            t.color(this.c2r, this.c2g, this.c2b);
            t.vertexUV(x0, y0, z0, u0, v0);
            t.color(this.c3r, this.c3g, this.c3b);
            t.vertexUV(x1, y0, z0, u, v);
            t.color(this.c4r, this.c4g, this.c4b);
            t.vertexUV(x1, y0, z1, u1, v1);
        } else {
            t.vertexUV(x0, y0, z1, u2, v2);
            t.vertexUV(x0, y0, z0, u0, v0);
            t.vertexUV(x1, y0, z0, u, v);
            t.vertexUV(x1, y0, z1, u1, v1);
        }
    }

    public void renderFaceDown(Tile tt, double x, double y, double z, Icon tex) {
        Tesselator t = Tesselator.instance;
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
            t.color(this.c1r, this.c1g, this.c1b);
            t.vertexUV(x1, y1, z1, u1, v1);
            t.color(this.c2r, this.c2g, this.c2b);
            t.vertexUV(x1, y1, z0, u, v);
            t.color(this.c3r, this.c3g, this.c3b);
            t.vertexUV(x0, y1, z0, u0, v0);
            t.color(this.c4r, this.c4g, this.c4b);
            t.vertexUV(x0, y1, z1, u2, v2);
        } else {
            t.vertexUV(x1, y1, z1, u1, v1);
            t.vertexUV(x1, y1, z0, u, v);
            t.vertexUV(x0, y1, z0, u0, v0);
            t.vertexUV(x0, y1, z1, u2, v2);
        }
    }

    public void renderNorth(Tile tt, double x, double y, double z, Icon tex) {
        Tesselator t = Tesselator.instance;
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
            t.color(this.c1r, this.c1g, this.c1b);
            t.vertexUV(x0, y1, z0, u, v);
            t.color(this.c2r, this.c2g, this.c2b);
            t.vertexUV(x1, y1, z0, u0, v0);
            t.color(this.c3r, this.c3g, this.c3b);
            t.vertexUV(x1, y0, z0, u2, v2);
            t.color(this.c4r, this.c4g, this.c4b);
            t.vertexUV(x0, y0, z0, u1, v1);
        } else {
            t.vertexUV(x0, y1, z0, u, v);
            t.vertexUV(x1, y1, z0, u0, v0);
            t.vertexUV(x1, y0, z0, u2, v2);
            t.vertexUV(x0, y0, z0, u1, v1);
        }
    }

    public void renderSouth(Tile tt, double x, double y, double z, Icon tex) {
        Tesselator t = Tesselator.instance;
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
            t.color(this.c1r, this.c1g, this.c1b);
            t.vertexUV(x0, y1, z1, u0, v0);
            t.color(this.c2r, this.c2g, this.c2b);
            t.vertexUV(x0, y0, z1, u2, v2);
            t.color(this.c3r, this.c3g, this.c3b);
            t.vertexUV(x1, y0, z1, u1, v1);
            t.color(this.c4r, this.c4g, this.c4b);
            t.vertexUV(x1, y1, z1, u, v);
        } else {
            t.vertexUV(x0, y1, z1, u0, v0);
            t.vertexUV(x0, y0, z1, u2, v2);
            t.vertexUV(x1, y0, z1, u1, v1);
            t.vertexUV(x1, y1, z1, u, v);
        }
    }

    public void renderWest(Tile tt, double x, double y, double z, Icon tex) {
        Tesselator t = Tesselator.instance;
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
            t.color(this.c1r, this.c1g, this.c1b);
            t.vertexUV(x0, y1, z1, u, v);
            t.color(this.c2r, this.c2g, this.c2b);
            t.vertexUV(x0, y1, z0, u0, v0);
            t.color(this.c3r, this.c3g, this.c3b);
            t.vertexUV(x0, y0, z0, u2, v2);
            t.color(this.c4r, this.c4g, this.c4b);
            t.vertexUV(x0, y0, z1, u1, v1);
        } else {
            t.vertexUV(x0, y1, z1, u, v);
            t.vertexUV(x0, y1, z0, u0, v0);
            t.vertexUV(x0, y0, z0, u2, v2);
            t.vertexUV(x0, y0, z1, u1, v1);
        }
    }

    public void renderEast(Tile tt, double x, double y, double z, Icon tex) {
        Tesselator t = Tesselator.instance;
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
            t.color(this.c1r, this.c1g, this.c1b);
            t.vertexUV(x1, y0, z1, u2, v2);
            t.color(this.c2r, this.c2g, this.c2b);
            t.vertexUV(x1, y0, z0, u1, v1);
            t.color(this.c3r, this.c3g, this.c3b);
            t.vertexUV(x1, y1, z0, u, v);
            t.color(this.c4r, this.c4g, this.c4b);
            t.vertexUV(x1, y1, z1, u0, v0);
        } else {
            t.vertexUV(x1, y0, z1, u2, v2);
            t.vertexUV(x1, y0, z0, u1, v1);
            t.vertexUV(x1, y1, z0, u, v);
            t.vertexUV(x1, y1, z1, u0, v0);
        }
    }

    public void renderTile(Tile tile, int data, float br) {
        Tesselator t = Tesselator.instance;
        if (this.useColor) {
            int col = tile.getColor(data);
            float r = (col >> 16 & 0xFF) / 255.0F;
            float g = (col >> 8 & 0xFF) / 255.0F;
            float b = (col & 0xFF) / 255.0F;
            GL11.glColor4f(r * br, g * br, b * br, 1.0F);
        }

        int shape = tile.getRenderShape();
        if (shape != 0 && shape != 16) {
            if (shape == 1) {
                t.begin();
                t.normal(0.0F, -1.0F, 0.0F);
                this.tesselateCrossTexture(tile, data, -0.5, -0.5, -0.5);
                t.end();
            } else if (shape == 13) {
                tile.updateDefaultShape();
                GL11.glTranslatef(-0.5F, -0.5F, -0.5F);
                float s = 0.0625F;
                t.begin();
                t.normal(0.0F, -1.0F, 0.0F);
                this.renderFaceUp(tile, 0.0, 0.0, 0.0, tile.getTexture(0));
                t.end();
                t.begin();
                t.normal(0.0F, 1.0F, 0.0F);
                this.renderFaceDown(tile, 0.0, 0.0, 0.0, tile.getTexture(1));
                t.end();
                t.begin();
                t.normal(0.0F, 0.0F, -1.0F);
                t.addOffset(0.0F, 0.0F, s);
                this.renderNorth(tile, 0.0, 0.0, 0.0, tile.getTexture(2));
                t.addOffset(0.0F, 0.0F, -s);
                t.end();
                t.begin();
                t.normal(0.0F, 0.0F, 1.0F);
                t.addOffset(0.0F, 0.0F, -s);
                this.renderSouth(tile, 0.0, 0.0, 0.0, tile.getTexture(3));
                t.addOffset(0.0F, 0.0F, s);
                t.end();
                t.begin();
                t.normal(-1.0F, 0.0F, 0.0F);
                t.addOffset(s, 0.0F, 0.0F);
                this.renderWest(tile, 0.0, 0.0, 0.0, tile.getTexture(4));
                t.addOffset(-s, 0.0F, 0.0F);
                t.end();
                t.begin();
                t.normal(1.0F, 0.0F, 0.0F);
                t.addOffset(-s, 0.0F, 0.0F);
                this.renderEast(tile, 0.0, 0.0, 0.0, tile.getTexture(5));
                t.addOffset(s, 0.0F, 0.0F);
                t.end();
                GL11.glTranslatef(0.5F, 0.5F, 0.5F);
            } else if (shape == 6) {
                t.begin();
                t.normal(0.0F, -1.0F, 0.0F);
                this.tesselateRowTexture(tile, data, -0.5, -0.5, -0.5);
                t.end();
            } else if (shape == 2) {
                t.begin();
                t.normal(0.0F, -1.0F, 0.0F);
                this.tesselateTorch(tile, -0.5, -0.5, -0.5, 0.0, 0.0);
                t.end();
            } else if (shape == 10) {
                for (int i = 0; i < 2; i++) {
                    if (i == 0) {
                        tile.setShape(0.0F, 0.0F, 0.0F, 1.0F, 1.0F, 0.5F);
                    }

                    if (i == 1) {
                        tile.setShape(0.0F, 0.0F, 0.5F, 1.0F, 0.5F, 1.0F);
                    }

                    GL11.glTranslatef(-0.5F, -0.5F, -0.5F);
                    t.begin();
                    t.normal(0.0F, -1.0F, 0.0F);
                    this.renderFaceUp(tile, 0.0, 0.0, 0.0, tile.getTexture(0));
                    t.end();
                    t.begin();
                    t.normal(0.0F, 1.0F, 0.0F);
                    this.renderFaceDown(tile, 0.0, 0.0, 0.0, tile.getTexture(1));
                    t.end();
                    t.begin();
                    t.normal(0.0F, 0.0F, -1.0F);
                    this.renderNorth(tile, 0.0, 0.0, 0.0, tile.getTexture(2));
                    t.end();
                    t.begin();
                    t.normal(0.0F, 0.0F, 1.0F);
                    this.renderSouth(tile, 0.0, 0.0, 0.0, tile.getTexture(3));
                    t.end();
                    t.begin();
                    t.normal(-1.0F, 0.0F, 0.0F);
                    this.renderWest(tile, 0.0, 0.0, 0.0, tile.getTexture(4));
                    t.end();
                    t.begin();
                    t.normal(1.0F, 0.0F, 0.0F);
                    this.renderEast(tile, 0.0, 0.0, 0.0, tile.getTexture(5));
                    t.end();
                    GL11.glTranslatef(0.5F, 0.5F, 0.5F);
                }
            } else if (shape == 11) {
                for (int i = 0; i < 4; i++) {
                    float w = 0.125F;
                    if (i == 0) {
                        tile.setShape(0.5F - w, 0.0F, 0.0F, 0.5F + w, 1.0F, w * 2.0F);
                    }

                    if (i == 1) {
                        tile.setShape(0.5F - w, 0.0F, 1.0F - w * 2.0F, 0.5F + w, 1.0F, 1.0F);
                    }

                    w = 0.0625F;
                    if (i == 2) {
                        tile.setShape(0.5F - w, 1.0F - w * 3.0F, -w * 2.0F, 0.5F + w, 1.0F - w, 1.0F + w * 2.0F);
                    }

                    if (i == 3) {
                        tile.setShape(0.5F - w, 0.5F - w * 3.0F, -w * 2.0F, 0.5F + w, 0.5F - w, 1.0F + w * 2.0F);
                    }

                    GL11.glTranslatef(-0.5F, -0.5F, -0.5F);
                    t.begin();
                    t.normal(0.0F, -1.0F, 0.0F);
                    this.renderFaceUp(tile, 0.0, 0.0, 0.0, tile.getTexture(0));
                    t.end();
                    t.begin();
                    t.normal(0.0F, 1.0F, 0.0F);
                    this.renderFaceDown(tile, 0.0, 0.0, 0.0, tile.getTexture(1));
                    t.end();
                    t.begin();
                    t.normal(0.0F, 0.0F, -1.0F);
                    this.renderNorth(tile, 0.0, 0.0, 0.0, tile.getTexture(2));
                    t.end();
                    t.begin();
                    t.normal(0.0F, 0.0F, 1.0F);
                    this.renderSouth(tile, 0.0, 0.0, 0.0, tile.getTexture(3));
                    t.end();
                    t.begin();
                    t.normal(-1.0F, 0.0F, 0.0F);
                    this.renderWest(tile, 0.0, 0.0, 0.0, tile.getTexture(4));
                    t.end();
                    t.begin();
                    t.normal(1.0F, 0.0F, 0.0F);
                    this.renderEast(tile, 0.0, 0.0, 0.0, tile.getTexture(5));
                    t.end();
                    GL11.glTranslatef(0.5F, 0.5F, 0.5F);
                }

                tile.setShape(0.0F, 0.0F, 0.0F, 1.0F, 1.0F, 1.0F);
            }
        } else {
            if (shape == 16) {
                data = 1;
            }

            tile.updateDefaultShape();
            GL11.glTranslatef(-0.5F, -0.5F, -0.5F);
            t.begin();
            t.normal(0.0F, -1.0F, 0.0F);
            this.renderFaceUp(tile, 0.0, 0.0, 0.0, tile.getTexture(0, data));
            t.end();
            t.begin();
            t.normal(0.0F, 1.0F, 0.0F);
            this.renderFaceDown(tile, 0.0, 0.0, 0.0, tile.getTexture(1, data));
            t.end();
            t.begin();
            t.normal(0.0F, 0.0F, -1.0F);
            this.renderNorth(tile, 0.0, 0.0, 0.0, tile.getTexture(2, data));
            t.end();
            t.begin();
            t.normal(0.0F, 0.0F, 1.0F);
            this.renderSouth(tile, 0.0, 0.0, 0.0, tile.getTexture(3, data));
            t.end();
            t.begin();
            t.normal(-1.0F, 0.0F, 0.0F);
            this.renderWest(tile, 0.0, 0.0, 0.0, tile.getTexture(4, data));
            t.end();
            t.begin();
            t.normal(1.0F, 0.0F, 0.0F);
            this.renderEast(tile, 0.0, 0.0, 0.0, tile.getTexture(5, data));
            t.end();
            GL11.glTranslatef(0.5F, 0.5F, 0.5F);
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
