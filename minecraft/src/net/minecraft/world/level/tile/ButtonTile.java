package net.minecraft.world.level.tile;

import java.util.Random;
import net.minecraft.world.entity.player.Player;
import net.minecraft.world.level.Level;
import net.minecraft.world.level.LevelSource;
import net.minecraft.world.level.material.Material;
import net.minecraft.world.phys.AABB;

public class ButtonTile extends Tile {
    protected ButtonTile(int id) {
        super(id, Material.decoration);
        this.setTicking(true);
    }

    public AABB getAABB(Level level, int x, int y, int z) {
        return null;
    }

    public int getTickDelay() {
        return 20;
    }

    public boolean isSolidRender() {
        return false;
    }

    public boolean isCubeShaped() {
        return false;
    }

    public boolean mayPlace(Level level, int x, int y, int z, int face) {
        if (face == 2 && level.isSolidTile(x, y, z + 1)) {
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
        } else {
            return level.isSolidTile(x, y, z - 1) ? true : level.isSolidTile(x, y, z + 1);
        }
    }

    public void setPlacedOnFace(Level level, int x, int y, int z, int face) {
        int dir = level.getData(x, y, z);
        int pressed = dir & 8;
        dir &= 7;
        if (face == 2 && level.isSolidTile(x, y, z + 1)) {
            dir = 4;
        } else if (face == 3 && level.isSolidTile(x, y, z - 1)) {
            dir = 3;
        } else if (face == 4 && level.isSolidTile(x + 1, y, z)) {
            dir = 2;
        } else if (face == 5 && level.isSolidTile(x - 1, y, z)) {
            dir = 1;
        } else {
            dir = this.findFace(level, x, y, z);
        }

        level.setData(x, y, z, dir + pressed);
    }

    private int findFace(Level level, int x, int y, int z) {
        if (level.isSolidTile(x - 1, y, z)) {
            return 1;
        } else if (level.isSolidTile(x + 1, y, z)) {
            return 2;
        } else if (level.isSolidTile(x, y, z - 1)) {
            return 3;
        } else {
            return level.isSolidTile(x, y, z + 1) ? 4 : 1;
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
        int data = level.getData(x, y, z);
        int dir = data & 7;
        boolean pressed = (data & 8) > 0;
        float y0 = 0.375F;
        float y1 = 0.625F;
        float r = 0.1875F;
        float d = 0.125F;
        if (pressed) {
            d = 0.0625F;
        }

        if (dir == 1) {
            this.setShape(0.0F, y0, 0.5F - r, d, y1, 0.5F + r);
        } else if (dir == 2) {
            this.setShape(1.0F - d, y0, 0.5F - r, 1.0F, y1, 0.5F + r);
        } else if (dir == 3) {
            this.setShape(0.5F - r, y0, 0.0F, 0.5F + r, y1, d);
        } else if (dir == 4) {
            this.setShape(0.5F - r, y0, 1.0F - d, 0.5F + r, y1, 1.0F);
        }
    }

    public void attack(Level level, int x, int y, int z, Player player) {
        this.use(level, x, y, z, player);
    }

    public boolean use(Level level, int x, int y, int z, Player player) {
        int data = level.getData(x, y, z);
        int dir = data & 7;
        int open = 8 - (data & 8);
        if (open == 0) {
            return true;
        }

        level.setData(x, y, z, dir + open);
        level.setTilesDirty(x, y, z, x, y, z);
        level.playSound(x + 0.5, y + 0.5, z + 0.5, "random.click", 0.3F, 0.6F);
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

        level.addToTickNextTick(x, y, z, this.id, this.getTickDelay());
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
            if (data2 == 5 && dir == 1) {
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

    public void tick(Level level, int x, int y, int z, Random random) {
        if (!level.isOnline) {
            int data = level.getData(x, y, z);
            if ((data & 8) != 0) {
                level.setData(x, y, z, data & 7);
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

                level.playSound(x + 0.5, y + 0.5, z + 0.5, "random.click", 0.3F, 0.5F);
                level.setTilesDirty(x, y, z, x, y, z);
            }
        }
    }

    public void updateDefaultShape() {
        float x = 0.1875F;
        float y = 0.125F;
        float z = 0.125F;
        this.setShape(0.5F - x, 0.5F - y, 0.5F - z, 0.5F + x, 0.5F + y, 0.5F + z);
    }
}
