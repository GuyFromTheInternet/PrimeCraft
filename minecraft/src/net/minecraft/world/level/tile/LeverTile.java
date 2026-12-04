package net.minecraft.world.level.tile;

import net.minecraft.world.entity.player.Player;
import net.minecraft.world.level.Level;
import net.minecraft.world.level.LevelSource;
import net.minecraft.world.level.material.Material;
import net.minecraft.world.phys.AABB;

public class LeverTile extends Tile {
    protected LeverTile(int id) {
        super(id, Material.decoration);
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
        return 12;
    }

    public boolean mayPlace(Level level, int x, int y, int z, int face) {
        if (face == 1 && level.isSolidTile(x, y - 1, z)) {
            return true;
        } else if (face == 2 && level.isSolidTile(x, y, z + 1)) {
            return true;
        } else if (face == 3 && level.isSolidTile(x, y, z - 1)) {
            return true;
        } else {
            return face == 4 && level.isSolidTile(x + 1, y, z) ? true : face == 5 && level.isSolidTile(x - 1, y, z);
        }
    }

    public boolean mayPlace(Level level, int x, int y, int z) {
        if (level.isSolidTile(x - 1, y, z)) {
            return true;
        } else if (level.isSolidTile(x + 1, y, z)) {
            return true;
        } else if (level.isSolidTile(x, y, z - 1)) {
            return true;
        } else {
            return level.isSolidTile(x, y, z + 1) ? true : level.isSolidTile(x, y - 1, z);
        }
    }

    public void setPlacedOnFace(Level level, int x, int y, int z, int face) {
        int dir = level.getData(x, y, z);
        int pressed = dir & 8;
        dir &= 7;
        dir = -1;
        if (face == 1 && level.isSolidTile(x, y - 1, z)) {
            dir = 5 + level.random.nextInt(2);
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

        if (dir == -1) {
            this.spawnResources(level, x, y, z, level.getData(x, y, z));
            level.setTile(x, y, z, 0);
        } else {
            level.setData(x, y, z, dir + pressed);
        }
    }

    public void neighborChanged(Level level, int x, int y, int z, int type) {
        if (this.checkCanSurvive(level, x, y, z)) {
            int dir = level.getData(x, y, z) & 7;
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

            if (!level.isSolidTile(x, y - 1, z) && dir == 5) {
                replace = true;
            }

            if (!level.isSolidTile(x, y - 1, z) && dir == 6) {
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

    public void updateShape(LevelSource level, int x, int y, int z) {
        int dir = level.getData(x, y, z) & 7;
        float r = 0.1875F;
        if (dir == 1) {
            this.setShape(0.0F, 0.2F, 0.5F - r, r * 2.0F, 0.8F, 0.5F + r);
        } else if (dir == 2) {
            this.setShape(1.0F - r * 2.0F, 0.2F, 0.5F - r, 1.0F, 0.8F, 0.5F + r);
        } else if (dir == 3) {
            this.setShape(0.5F - r, 0.2F, 0.0F, 0.5F + r, 0.8F, r * 2.0F);
        } else if (dir == 4) {
            this.setShape(0.5F - r, 0.2F, 1.0F - r * 2.0F, 0.5F + r, 0.8F, 1.0F);
        } else {
            r = 0.25F;
            this.setShape(0.5F - r, 0.0F, 0.5F - r, 0.5F + r, 0.6F, 0.5F + r);
        }
    }

    public void attack(Level level, int x, int y, int z, Player player) {
        this.use(level, x, y, z, player);
    }

    public boolean use(Level level, int x, int y, int z, Player player) {
        if (level.isOnline) {
            return true;
        }

        int data = level.getData(x, y, z);
        int dir = data & 7;
        int open = 8 - (data & 8);
        level.setData(x, y, z, dir + open);
        level.setTilesDirty(x, y, z, x, y, z);
        level.playSound(x + 0.5, y + 0.5, z + 0.5, "random.click", 0.3F, open > 0 ? 0.6F : 0.5F);
        level.updateNeighborsAt(x, y, z, this.id);
        if (dir == 1) {
            level.updateNeighborsAt(x - 1, y, z, this.id);
        } else if (dir == 2) {
            level.updateNeighborsAt(x + 1, y, z, this.id);
        } else if (dir == 3) {
            level.updateNeighborsAt(x, y, z - 1, this.id);
        } else if (dir == 4) {
            level.updateNeighborsAt(x, y, z + 1, this.id);
        } else {
            level.updateNeighborsAt(x, y - 1, z, this.id);
        }

        return true;
    }

    public void onRemove(Level level, int x, int y, int z) {
        int data = level.getData(x, y, z);
        if ((data & 8) > 0) {
            level.updateNeighborsAt(x, y, z, this.id);
            int dir = data & 7;
            if (dir == 1) {
                level.updateNeighborsAt(x - 1, y, z, this.id);
            } else if (dir == 2) {
                level.updateNeighborsAt(x + 1, y, z, this.id);
            } else if (dir == 3) {
                level.updateNeighborsAt(x, y, z - 1, this.id);
            } else if (dir == 4) {
                level.updateNeighborsAt(x, y, z + 1, this.id);
            } else {
                level.updateNeighborsAt(x, y - 1, z, this.id);
            }
        }

        super.onRemove(level, x, y, z);
    }

    public boolean getSignal(LevelSource level, int x, int y, int z, int dir) {
        return (level.getData(x, y, z) & 8) > 0;
    }

    public boolean getDirectSignal(Level level, int x, int y, int z, int dir) {
        int data = level.getData(x, y, z);
        if ((data & 8) == 0) {
            return false;
        } else {
            int data2 = data & 7;
            if (data2 == 6 && dir == 1) {
                return true;
            } else if (data2 == 5 && dir == 1) {
                return true;
            } else if (data2 == 4 && dir == 2) {
                return true;
            } else if (data2 == 3 && dir == 3) {
                return true;
            } else {
                return data2 == 2 && dir == 4 ? true : data2 == 1 && dir == 5;
            }
        }
    }

    public boolean isSignalSource() {
        return true;
    }
}
