package net.minecraft.world.level.tile;

import net.minecraft.client.renderer.texture.Icon;
import java.util.ArrayList;
import java.util.List;
import java.util.Random;
import net.minecraft.world.level.Level;
import net.minecraft.world.level.LevelSource;

public class NotGateTile extends TorchTile {
    private boolean on = false;
    private static List<NotGateTile.Toggle> recentToggles = new ArrayList<>();

    public Icon getTexture(int face, int data) {
        return face == 1 ? Tile.redStoneDust.getTexture(face, data) : super.getTexture(face, data);
    }

    private boolean isToggledTooFrequently(Level level, int x, int y, int z, boolean add) {
        if (add) {
            recentToggles.add(new NotGateTile.Toggle(x, y, z, level.getTickTime()));
        }

        int count = 0;

        for (int i = 0; i < recentToggles.size(); i++) {
            NotGateTile.Toggle toggle = recentToggles.get(i);
            if (toggle.x == x && toggle.y == y && toggle.z == z) {
                if (++count >= 8) {
                    return true;
                }
            }
        }

        return false;
    }

    protected NotGateTile(int id, boolean on) {
        super(id);
        this.on = on;
        this.setTicking(true);
    }

    public int getTickDelay() {
        return 2;
    }

    public void onPlace(Level level, int x, int y, int z) {
        if (level.getData(x, y, z) == 0) {
            super.onPlace(level, x, y, z);
        }

        if (this.on) {
            level.updateNeighborsAt(x, y - 1, z, this.id);
            level.updateNeighborsAt(x, y + 1, z, this.id);
            level.updateNeighborsAt(x - 1, y, z, this.id);
            level.updateNeighborsAt(x + 1, y, z, this.id);
            level.updateNeighborsAt(x, y, z - 1, this.id);
            level.updateNeighborsAt(x, y, z + 1, this.id);
        }
    }

    public void onRemove(Level level, int x, int y, int z) {
        if (this.on) {
            level.updateNeighborsAt(x, y - 1, z, this.id);
            level.updateNeighborsAt(x, y + 1, z, this.id);
            level.updateNeighborsAt(x - 1, y, z, this.id);
            level.updateNeighborsAt(x + 1, y, z, this.id);
            level.updateNeighborsAt(x, y, z - 1, this.id);
            level.updateNeighborsAt(x, y, z + 1, this.id);
        }
    }

    public boolean getSignal(LevelSource level, int x, int y, int z, int dir) {
        if (!this.on) {
            return false;
        } else {
            int data = level.getData(x, y, z);
            if (data == 5 && dir == 1) {
                return false;
            } else if (data == 3 && dir == 3) {
                return false;
            } else if (data == 4 && dir == 2) {
                return false;
            } else {
                return data == 1 && dir == 5 ? false : data != 2 || dir != 4;
            }
        }
    }

    private boolean hasNeighborSignal(Level level, int x, int y, int z) {
        int data = level.getData(x, y, z);
        if (data == 5 && level.getSignal(x, y - 1, z, 0)) {
            return true;
        } else if (data == 3 && level.getSignal(x, y, z - 1, 2)) {
            return true;
        } else if (data == 4 && level.getSignal(x, y, z + 1, 3)) {
            return true;
        } else {
            return data == 1 && level.getSignal(x - 1, y, z, 4) ? true : data == 2 && level.getSignal(x + 1, y, z, 5);
        }
    }

    public void tick(Level level, int x, int y, int z, Random random) {
        boolean signal = this.hasNeighborSignal(level, x, y, z);

        while (recentToggles.size() > 0 && level.getTickTime() - recentToggles.get(0).when > 100L) {
            recentToggles.remove(0);
        }

        if (this.on) {
            if (signal) {
                level.setTileAndData(x, y, z, Tile.notGate_off.id, level.getData(x, y, z));
                if (this.isToggledTooFrequently(level, x, y, z, true)) {
                    level.playSound(x + 0.5F, y + 0.5F, z + 0.5F, "random.fizz", 0.5F, 2.6F + (level.random.nextFloat() - level.random.nextFloat()) * 0.8F);

                    for (int i = 0; i < 5; i++) {
                        double xx = x + random.nextDouble() * 0.6 + 0.2;
                        double yy = y + random.nextDouble() * 0.6 + 0.2;
                        double zz = z + random.nextDouble() * 0.6 + 0.2;
                        level.addParticle("smoke", xx, yy, zz, 0.0, 0.0, 0.0);
                    }
                }
            }
        } else if (!signal && !this.isToggledTooFrequently(level, x, y, z, false)) {
            level.setTileAndData(x, y, z, Tile.notGate_on.id, level.getData(x, y, z));
        }
    }

    public void neighborChanged(Level level, int x, int y, int z, int type) {
        super.neighborChanged(level, x, y, z, type);
        level.addToTickNextTick(x, y, z, this.id, this.getTickDelay());
    }

    public boolean getDirectSignal(Level level, int x, int y, int z, int dir) {
        return dir == 0 ? this.getSignal(level, x, y, z, dir) : false;
    }

    public int getResource(int data, Random random) {
        return Tile.notGate_on.id;
    }

    public boolean isSignalSource() {
        return true;
    }

    public void animateTick(Level level, int x, int y, int z, Random random) {
        if (this.on) {
            int dir = level.getData(x, y, z);
            double xp = x + 0.5F + (random.nextFloat() - 0.5F) * 0.2;
            double yp = y + 0.7F + (random.nextFloat() - 0.5F) * 0.2;
            double zp = z + 0.5F + (random.nextFloat() - 0.5F) * 0.2;
            double h = 0.22F;
            double r = 0.27F;
            if (dir == 1) {
                level.addParticle("reddust", xp - r, yp + h, zp, 0.0, 0.0, 0.0);
            } else if (dir == 2) {
                level.addParticle("reddust", xp + r, yp + h, zp, 0.0, 0.0, 0.0);
            } else if (dir == 3) {
                level.addParticle("reddust", xp, yp + h, zp - r, 0.0, 0.0, 0.0);
            } else if (dir == 4) {
                level.addParticle("reddust", xp, yp + h, zp + r, 0.0, 0.0, 0.0);
            } else {
                level.addParticle("reddust", xp, yp, zp, 0.0, 0.0, 0.0);
            }
        }
    }

    private static class Toggle {
        int x;
        int y;
        int z;
        long when;

        public Toggle(int x, int y, int z, long when) {
            this.x = x;
            this.y = y;
            this.z = z;
            this.when = when;
        }
    }
}
