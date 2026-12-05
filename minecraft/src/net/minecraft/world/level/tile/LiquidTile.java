package net.minecraft.world.level.tile;

import net.minecraft.client.renderer.texture.IconRegister;
import net.minecraft.client.renderer.texture.Icon;
import java.util.Random;
import net.minecraft.world.entity.Entity;
import net.minecraft.world.level.Level;
import net.minecraft.world.level.LevelSource;
import net.minecraft.world.level.LightColor;
import net.minecraft.world.level.material.Material;
import net.minecraft.world.phys.AABB;
import net.minecraft.world.phys.Vec3;
import util.Mth;

public abstract class LiquidTile extends Tile {
    protected LiquidTile(int id, Material material) {
        super(id, material);
        float yo = 0.0F;
        float e = 0.0F;
        this.setShape(0.0F + e, 0.0F + yo, 0.0F + e, 1.0F + e, 1.0F + yo, 1.0F + e);
        this.setTicking(true);
    }

    public int getColor(LevelSource level, int x, int y, int z) {
        return 16777215;
    }

    public static float getHeight(int d) {
        if (d >= 8) {
            d = 0;
        }

        return (d + 1) / 9.0F;
    }

    private Icon iconFlow;

    /** A still ({@code <name>_still}) and a flowing ({@code <name>_flow}) texture, both animated. */
    public void registerIcons(IconRegister register) {
        this.icon = register.registerIcon(this.getTextureName() + "_still");
        this.iconFlow = register.registerIcon(this.getTextureName() + "_flow");
    }

    public Icon getTexture(int face) {
        return face != 0 && face != 1 ? this.iconFlow : this.icon;
    }

    public Icon getStillIcon() {
        return this.icon;
    }

    /**
     * The flowing texture. It covers twice the area of the still one; a flowing surface is drawn with a rotated
     * window of half its size, centred on it.
     */
    public Icon getFlowIcon() {
        return this.iconFlow;
    }

    protected int getDepth(Level level, int x, int y, int z) {
        return level.getMaterial(x, y, z) != this.material ? -1 : level.getData(x, y, z);
    }

    protected int getRenderedDepth(LevelSource level, int x, int y, int z) {
        if (level.getMaterial(x, y, z) != this.material) {
            return -1;
        }

        int d = level.getData(x, y, z);
        if (d >= 8) {
            d = 0;
        }

        return d;
    }

    public boolean isCubeShaped() {
        return false;
    }

    public boolean isSolidRender() {
        return false;
    }

    public boolean mayPick(int data, boolean liquid) {
        return liquid && data == 0;
    }

    public boolean hasSolidSide(LevelSource level, int x, int y, int z, int face) {
        Material m = level.getMaterial(x, y, z);
        if (m == this.material) {
            return false;
        } else if (m == Material.ice) {
            return false;
        } else {
            return face == 1 ? true : super.hasSolidSide(level, x, y, z, face);
        }
    }

    public boolean shouldRenderFace(LevelSource level, int x, int y, int z, int face) {
        Material m = level.getMaterial(x, y, z);
        if (m == this.material) {
            return false;
        } else if (m == Material.ice) {
            return false;
        } else {
            return face == 1 ? true : super.shouldRenderFace(level, x, y, z, face);
        }
    }

    public AABB getAABB(Level level, int x, int y, int z) {
        return null;
    }

    public int getRenderShape() {
        return 4;
    }

    public int getResource(int data, Random random) {
        return 0;
    }

    public int getResourceCount(Random random) {
        return 0;
    }

    private Vec3 getFlow(LevelSource level, int x, int y, int z) {
        double[] flow = new double[3];
        this.flow(level, x, y, z, flow);
        return Vec3.newTemp(flow[0], flow[1], flow[2]);
    }

    /**
     * The way the liquid at x, y, z flows, a unit vector (or none) into out: the pull of the levels of the liquid round
     * it, and down where it falls. Worked out in plain numbers rather than the shared pool of temporary vectors, which
     * only the game thread may use, so that chunks can be built on other threads; the arithmetic is the vectors' own,
     * step for step, so the answer is the same to the last bit.
     */
    private void flow(LevelSource level, int x, int y, int z, double[] out) {
        double fx = 0.0;
        double fy = 0.0;
        double fz = 0.0;
        int mid = this.getRenderedDepth(level, x, y, z);

        for (int d = 0; d < 4; d++) {
            int xt = x;
            int yt = y;
            int zt = z;
            if (d == 0) {
                xt--;
            }

            if (d == 1) {
                zt--;
            }

            if (d == 2) {
                xt++;
            }

            if (d == 3) {
                zt++;
            }

            int t = this.getRenderedDepth(level, xt, yt, zt);
            if (t < 0) {
                if (!level.getMaterial(xt, yt, zt).blocksMotion()) {
                    t = this.getRenderedDepth(level, xt, yt - 1, zt);
                    if (t >= 0) {
                        int dir = t - (mid - 8);
                        fx += (xt - x) * dir;
                        fy += (yt - y) * dir;
                        fz += (zt - z) * dir;
                    }
                }
            } else if (t >= 0) {
                int dir = t - mid;
                fx += (xt - x) * dir;
                fy += (yt - y) * dir;
                fz += (zt - z) * dir;
            }
        }

        if (level.getData(x, y, z) >= 8) {
            boolean ok = false;
            if (ok || this.hasSolidSide(level, x, y, z - 1, 2)) {
                ok = true;
            }

            if (ok || this.hasSolidSide(level, x, y, z + 1, 3)) {
                ok = true;
            }

            if (ok || this.hasSolidSide(level, x - 1, y, z, 4)) {
                ok = true;
            }

            if (ok || this.hasSolidSide(level, x + 1, y, z, 5)) {
                ok = true;
            }

            if (ok || this.hasSolidSide(level, x, y + 1, z - 1, 2)) {
                ok = true;
            }

            if (ok || this.hasSolidSide(level, x, y + 1, z + 1, 3)) {
                ok = true;
            }

            if (ok || this.hasSolidSide(level, x - 1, y + 1, z, 4)) {
                ok = true;
            }

            if (ok || this.hasSolidSide(level, x + 1, y + 1, z, 5)) {
                ok = true;
            }

            if (ok) {
                // As Vec3.normalize().add(0, -6, 0): a float length, and no length below 1.0E-4.
                double dist = Mth.sqrt(fx * fx + fy * fy + fz * fz);
                if (dist < 1.0E-4) {
                    fx = 0.0;
                    fy = 0.0;
                    fz = 0.0;
                } else {
                    fx /= dist;
                    fy /= dist;
                    fz /= dist;
                }

                fx += 0.0;
                fy += -6.0;
                fz += 0.0;
            }
        }

        double dist = Mth.sqrt(fx * fx + fy * fy + fz * fz);
        if (dist < 1.0E-4) {
            out[0] = 0.0;
            out[1] = 0.0;
            out[2] = 0.0;
        } else {
            out[0] = fx / dist;
            out[1] = fy / dist;
            out[2] = fz / dist;
        }
    }

    public void handleEntityInside(Level level, int x, int y, int z, Entity e, Vec3 current) {
        Vec3 flow = this.getFlow(level, x, y, z);
        current.x = current.x + flow.x;
        current.y = current.y + flow.y;
        current.z = current.z + flow.z;
    }

    public int getTickDelay() {
        if (this.material == Material.water) {
            return 5;
        } else {
            return this.material == Material.lava ? 30 : 0;
        }
    }

    public float getBrightness(LevelSource level, int x, int y, int z) {
        float a = level.getBrightness(x, y, z);
        float b = level.getBrightness(x, y + 1, z);
        return a > b ? a : b;
    }

    public int getLightColor(LevelSource level, int x, int y, int z) {
        return LightColor.max(level.getLightColor(x, y, z, 0), level.getLightColor(x, y + 1, z, 0));
    }

    public void tick(Level level, int x, int y, int z, Random random) {
        super.tick(level, x, y, z, random);
    }

    public int getRenderLayer() {
        return this.material == Material.water ? 1 : 0;
    }

    public void animateTick(Level level, int x, int y, int z, Random random) {
        if (this.material == Material.water && random.nextInt(64) == 0) {
            int d = level.getData(x, y, z);
            if (d > 0 && d < 8) {
                level.playSound(x + 0.5F, y + 0.5F, z + 0.5F, "liquid.water", random.nextFloat() * 0.25F + 0.75F, random.nextFloat() * 1.0F + 0.5F);
            }
        }

        if (this.material == Material.lava
            && level.getMaterial(x, y + 1, z) == Material.air
            && !level.isSolidRenderTile(x, y + 1, z)
            && random.nextInt(100) == 0) {
            double xx = x + random.nextFloat();
            double yy = y + this.yy1;
            double zz = z + random.nextFloat();
            level.addParticle("lava", xx, yy, zz, 0.0, 0.0, 0.0);
        }
    }

    /**
     * The angle the liquid's surface texture flows at x, y, z, or -1000 where it lies still. Safe on any thread: it reads
     * only what it is given (see {@link #flow}).
     */
    public static double getSlopeAngle(LevelSource level, int x, int y, int z, Material m) {
        LiquidTile liquid = null;
        if (m == Material.water) {
            liquid = (LiquidTile)Tile.water;
        }

        if (m == Material.lava) {
            liquid = (LiquidTile)Tile.lava;
        }

        double[] flow = new double[3];
        liquid.flow(level, x, y, z, flow);
        return flow[0] == 0.0 && flow[2] == 0.0 ? -1000.0 : Math.atan2(flow[2], flow[0]) - (Math.PI / 2);
    }

    public void onPlace(Level level, int x, int y, int z) {
        this.updateLiquid(level, x, y, z);
    }

    public void neighborChanged(Level level, int x, int y, int z, int type) {
        this.updateLiquid(level, x, y, z);
    }

    private void updateLiquid(Level level, int x, int y, int z) {
        if (level.getTile(x, y, z) == this.id) {
            if (this.material == Material.lava) {
                boolean water = false;
                if (water || level.getMaterial(x, y, z - 1) == Material.water) {
                    water = true;
                }

                if (water || level.getMaterial(x, y, z + 1) == Material.water) {
                    water = true;
                }

                if (water || level.getMaterial(x - 1, y, z) == Material.water) {
                    water = true;
                }

                if (water || level.getMaterial(x + 1, y, z) == Material.water) {
                    water = true;
                }

                if (water || level.getMaterial(x, y + 1, z) == Material.water) {
                    water = true;
                }

                if (water) {
                    int data = level.getData(x, y, z);
                    if (data == 0) {
                        level.setTile(x, y, z, Tile.obsidian.id);
                    } else if (data <= 4) {
                        level.setTile(x, y, z, Tile.stoneBrick.id);
                    }

                    this.fizz(level, x, y, z);
                }
            }
        }
    }

    protected void fizz(Level level, int x, int y, int z) {
        level.playSound(x + 0.5F, y + 0.5F, z + 0.5F, "random.fizz", 0.5F, 2.6F + (level.random.nextFloat() - level.random.nextFloat()) * 0.8F);

        for (int i = 0; i < 8; i++) {
            level.addParticle("largesmoke", x + Math.random(), y + 1.2, z + Math.random(), 0.0, 0.0, 0.0);
        }
    }
}
