package net.minecraft.world.level.tile;

import net.minecraft.world.entity.player.Player;
import net.minecraft.world.level.Level;
import net.minecraft.world.level.LevelSource;
import net.minecraft.world.level.material.Material;
import net.minecraft.world.phys.AABB;
import net.minecraft.world.phys.HitResult;
import net.minecraft.world.phys.Vec3;

public class TrapDoorTile extends Tile {
    protected TrapDoorTile(int id, Material material) {
        super(id, material);
        float r = 0.5F;
        float h = 1.0F;
        this.setShape(0.5F - r, 0.0F, 0.5F - r, 0.5F + r, h, 0.5F + r);
    }

    public boolean isSolidRender() {
        return false;
    }

    public boolean isCubeShaped() {
        return false;
    }

    public int getRenderShape() {
        return 0;
    }

    public AABB getTileAABB(Level level, int x, int y, int z) {
        this.updateShape(level, x, y, z);
        return super.getTileAABB(level, x, y, z);
    }

    public AABB getAABB(Level level, int x, int y, int z) {
        this.updateShape(level, x, y, z);
        return super.getAABB(level, x, y, z);
    }

    public void updateShape(LevelSource level, int x, int y, int z) {
        this.setShape(level.getData(x, y, z));
    }

    public void updateDefaultShape() {
        float r = 0.1875F;
        this.setShape(0.0F, 0.5F - r / 2.0F, 0.0F, 1.0F, 0.5F + r / 2.0F, 1.0F);
    }

    public void setShape(int data) {
        float r = 0.1875F;
        this.setShape(0.0F, 0.0F, 0.0F, 1.0F, r, 1.0F);
        if (isOpen(data)) {
            if ((data & 3) == 0) {
                this.setShape(0.0F, 0.0F, 1.0F - r, 1.0F, 1.0F, 1.0F);
            }

            if ((data & 3) == 1) {
                this.setShape(0.0F, 0.0F, 0.0F, 1.0F, 1.0F, r);
            }

            if ((data & 3) == 2) {
                this.setShape(1.0F - r, 0.0F, 0.0F, 1.0F, 1.0F, 1.0F);
            }

            if ((data & 3) == 3) {
                this.setShape(0.0F, 0.0F, 0.0F, r, 1.0F, 1.0F);
            }
        }
    }

    public void attack(Level level, int x, int y, int z, Player player) {
        this.use(level, x, y, z, player);
    }

    public boolean use(Level level, int x, int y, int z, Player player) {
        if (this.material == Material.metal) {
            return true;
        }

        int dir = level.getData(x, y, z);
        level.setData(x, y, z, dir ^ 4);
        level.levelEvent(player, 1003, x, y, z, 0);
        return true;
    }

    public void setOpen(Level level, int x, int y, int z, boolean shouldOpen) {
        int dir = level.getData(x, y, z);
        boolean wasOpen = (dir & 4) > 0;
        if (wasOpen != shouldOpen) {
            level.setData(x, y, z, dir ^ 4);
            level.levelEvent(null, 1003, x, y, z, 0);
        }
    }

    public void neighborChanged(Level level, int x, int y, int z, int type) {
        if (!level.isOnline) {
            int data = level.getData(x, y, z);
            int xt = x;
            int zt = z;
            if ((data & 3) == 0) {
                zt++;
            }

            if ((data & 3) == 1) {
                zt--;
            }

            if ((data & 3) == 2) {
                xt++;
            }

            if ((data & 3) == 3) {
                xt--;
            }

            if (!level.isSolidTile(xt, y, zt)) {
                level.setTile(x, y, z, 0);
                this.spawnResources(level, x, y, z, data);
            }

            if (type > 0 && Tile.tiles[type].isSignalSource()) {
                boolean signal = level.hasNeighborSignal(x, y, z);
                this.setOpen(level, x, y, z, signal);
            }
        }
    }

    public HitResult clip(Level level, int xt, int yt, int zt, Vec3 a, Vec3 b) {
        this.updateShape(level, xt, yt, zt);
        return super.clip(level, xt, yt, zt, a, b);
    }

    public void setPlacedOnFace(Level level, int x, int y, int z, int face) {
        byte dir = 0;
        if (face == 2) {
            dir = 0;
        }

        if (face == 3) {
            dir = 1;
        }

        if (face == 4) {
            dir = 2;
        }

        if (face == 5) {
            dir = 3;
        }

        level.setData(x, y, z, dir);
    }

    public boolean mayPlace(Level level, int x, int y, int z, int face) {
        if (face == 0) {
            return false;
        }

        if (face == 1) {
            return false;
        }

        if (face == 2) {
            z++;
        }

        if (face == 3) {
            z--;
        }

        if (face == 4) {
            x++;
        }

        if (face == 5) {
            x--;
        }

        return level.isSolidTile(x, y, z);
    }

    public static boolean isOpen(int data) {
        return (data & 4) != 0;
    }
}
