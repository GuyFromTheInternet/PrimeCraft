package net.minecraft.world.level.tile;

import java.util.Random;
import net.minecraft.world.level.Level;
import net.minecraft.world.level.material.Material;
import net.minecraft.world.phys.AABB;
import net.minecraft.world.phys.HitResult;
import net.minecraft.world.phys.Vec3;

public class TorchTile extends Tile {
    protected TorchTile(int id) {
        super(id, Material.decoration);
        this.setTicking(true);
    }

    public AABB getAABB(Level level, int x, int y, int z) {
        return null;
    }

    public boolean isSolidRender() {
        return false;
    }

    public boolean isCubeShaped() {
        return false;
    }

    public int getRenderShape() {
        return 2;
    }

    private boolean isConnection(Level level, int x, int y, int z) {
        return level.isSolidTile(x, y, z) || level.getTile(x, y, z) == Tile.fence.id;
    }

    public boolean mayPlace(Level level, int x, int y, int z) {
        if (level.isSolidTile(x - 1, y, z)) {
            return true;
        } else if (level.isSolidTile(x + 1, y, z)) {
            return true;
        } else if (level.isSolidTile(x, y, z - 1)) {
            return true;
        } else {
            return level.isSolidTile(x, y, z + 1) ? true : this.isConnection(level, x, y - 1, z);
        }
    }

    public void setPlacedOnFace(Level level, int x, int y, int z, int face) {
        int dir = level.getData(x, y, z);
        if (face == 1 && this.isConnection(level, x, y - 1, z)) {
            dir = 5;
        }

        if (face == 2 && level.isSolidTile(x, y, z + 1)) {
            dir = 4;
        }

        if (face == 3 && level.isSolidTile(x, y, z - 1)) {
            dir = 3;
        }

        if (face == 4 && level.isSolidTile(x + 1, y, z)) {
            dir = 2;
        }

        if (face == 5 && level.isSolidTile(x - 1, y, z)) {
            dir = 1;
        }

        level.setData(x, y, z, dir);
    }

    public void tick(Level level, int x, int y, int z, Random random) {
        super.tick(level, x, y, z, random);
        if (level.getData(x, y, z) == 0) {
            this.onPlace(level, x, y, z);
        }
    }

    public void onPlace(Level level, int x, int y, int z) {
        if (level.isSolidTile(x - 1, y, z)) {
            level.setData(x, y, z, 1);
        } else if (level.isSolidTile(x + 1, y, z)) {
            level.setData(x, y, z, 2);
        } else if (level.isSolidTile(x, y, z - 1)) {
            level.setData(x, y, z, 3);
        } else if (level.isSolidTile(x, y, z + 1)) {
            level.setData(x, y, z, 4);
        } else if (this.isConnection(level, x, y - 1, z)) {
            level.setData(x, y, z, 5);
        }

        this.checkCanSurvive(level, x, y, z);
    }

    public void neighborChanged(Level level, int x, int y, int z, int type) {
        if (this.checkCanSurvive(level, x, y, z)) {
            int dir = level.getData(x, y, z);
            boolean replace = false;
            if (!level.isSolidTile(x - 1, y, z) && dir == 1) {
                replace = true;
            }

            if (!level.isSolidTile(x + 1, y, z) && dir == 2) {
                replace = true;
            }

            if (!level.isSolidTile(x, y, z - 1) && dir == 3) {
                replace = true;
            }

            if (!level.isSolidTile(x, y, z + 1) && dir == 4) {
                replace = true;
            }

            if (!this.isConnection(level, x, y - 1, z) && dir == 5) {
                replace = true;
            }

            if (replace) {
                this.spawnResources(level, x, y, z, level.getData(x, y, z));
                level.setTile(x, y, z, 0);
            }
        }
    }

    private boolean checkCanSurvive(Level level, int x, int y, int z) {
        if (!this.mayPlace(level, x, y, z)) {
            this.spawnResources(level, x, y, z, level.getData(x, y, z));
            level.setTile(x, y, z, 0);
            return false;
        } else {
            return true;
        }
    }

    public HitResult clip(Level level, int x, int y, int z, Vec3 a, Vec3 b) {
        int dir = level.getData(x, y, z) & 7;
        float r = 0.15F;
        if (dir == 1) {
            this.setShape(0.0F, 0.2F, 0.5F - r, r * 2.0F, 0.8F, 0.5F + r);
        } else if (dir == 2) {
            this.setShape(1.0F - r * 2.0F, 0.2F, 0.5F - r, 1.0F, 0.8F, 0.5F + r);
        } else if (dir == 3) {
            this.setShape(0.5F - r, 0.2F, 0.0F, 0.5F + r, 0.8F, r * 2.0F);
        } else if (dir == 4) {
            this.setShape(0.5F - r, 0.2F, 1.0F - r * 2.0F, 0.5F + r, 0.8F, 1.0F);
        } else {
            r = 0.1F;
            this.setShape(0.5F - r, 0.0F, 0.5F - r, 0.5F + r, 0.6F, 0.5F + r);
        }

        return super.clip(level, x, y, z, a, b);
    }

    public void animateTick(Level level, int xt, int yt, int zt, Random random) {
        int dir = level.getData(xt, yt, zt);
        double x = xt + 0.5F;
        double y = yt + 0.7F;
        double z = zt + 0.5F;
        double h = 0.22F;
        double r = 0.27F;
        if (dir == 1) {
            level.addParticle("smoke", x - r, y + h, z, 0.0, 0.0, 0.0);
            level.addParticle("flame", x - r, y + h, z, 0.0, 0.0, 0.0);
        } else if (dir == 2) {
            level.addParticle("smoke", x + r, y + h, z, 0.0, 0.0, 0.0);
            level.addParticle("flame", x + r, y + h, z, 0.0, 0.0, 0.0);
        } else if (dir == 3) {
            level.addParticle("smoke", x, y + h, z - r, 0.0, 0.0, 0.0);
            level.addParticle("flame", x, y + h, z - r, 0.0, 0.0, 0.0);
        } else if (dir == 4) {
            level.addParticle("smoke", x, y + h, z + r, 0.0, 0.0, 0.0);
            level.addParticle("flame", x, y + h, z + r, 0.0, 0.0, 0.0);
        } else {
            level.addParticle("smoke", x, y, z, 0.0, 0.0, 0.0);
            level.addParticle("flame", x, y, z, 0.0, 0.0, 0.0);
        }
    }
}
