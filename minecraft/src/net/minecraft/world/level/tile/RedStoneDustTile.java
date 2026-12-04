package net.minecraft.world.level.tile;

import net.minecraft.client.renderer.texture.IconRegister;
import net.minecraft.client.renderer.texture.Icon;
import java.util.ArrayList;
import java.util.HashSet;
import java.util.Random;
import java.util.Set;
import net.minecraft.Direction;
import net.minecraft.world.item.Item;
import net.minecraft.world.level.Level;
import net.minecraft.world.level.LevelSource;
import net.minecraft.world.level.TilePos;
import net.minecraft.world.level.material.Material;
import net.minecraft.world.phys.AABB;

public class RedStoneDustTile extends Tile {
    private boolean shouldSignal = true;
    private Set<TilePos> toUpdate = new HashSet<>();

    private Icon iconLine;
    private Icon iconCrossOverlay;
    private Icon iconLineOverlay;

    public RedStoneDustTile(int id) {
        super(id, Material.decoration);
        this.setShape(0.0F, 0.0F, 0.0F, 1.0F, 0.0625F, 1.0F);
    }

    public void registerIcons(IconRegister register) {
        this.icon = register.registerIcon(this.getTextureName() + "_cross");
        this.iconLine = register.registerIcon(this.getTextureName() + "_line");
        this.iconCrossOverlay = register.registerIcon(this.getTextureName() + "_cross_overlay");
        this.iconLineOverlay = register.registerIcon(this.getTextureName() + "_line_overlay");
    }

    public Icon getTexture(int face, int data) {
        return this.icon;
    }

    /** Dust that runs straight through the block (as opposed to {@link #getTexture(int, int)}, the crossing). */
    public Icon getLineIcon() {
        return this.iconLine;
    }

    /** Untinted detail drawn on top of the tinted crossing. */
    public Icon getCrossOverlayIcon() {
        return this.iconCrossOverlay;
    }

    /** Untinted detail drawn on top of the tinted straight line. */
    public Icon getLineOverlayIcon() {
        return this.iconLineOverlay;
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
        return 5;
    }

    public int getColor(LevelSource level, int x, int y, int z) {
        return 8388608;
    }

    public boolean mayPlace(Level level, int x, int y, int z) {
        return level.isSolidTile(x, y - 1, z);
    }

    private void updatePowerStrength(Level level, int x, int y, int z) {
        this.updatePowerStrength(level, x, y, z, x, y, z);
        ArrayList nearChunks = new ArrayList<>(this.toUpdate);
        this.toUpdate.clear();

        for (int i = 0; i < nearChunks.size(); i++) {
            TilePos tilePos = (TilePos)nearChunks.get(i);
            level.updateNeighborsAt(tilePos.x, tilePos.y, tilePos.z, this.id);
        }
    }

    private void updatePowerStrength(Level level, int x, int y, int z, int xFrom, int yFrom, int zFrom) {
        int data = level.getData(x, y, z);
        int target = 0;
        this.shouldSignal = false;
        boolean signal = level.hasNeighborSignal(x, y, z);
        this.shouldSignal = true;
        if (signal) {
            target = 15;
        } else {
            for (int i = 0; i < 4; i++) {
                int xt = x;
                int zt = z;
                if (i == 0) {
                    xt--;
                }

                if (i == 1) {
                    xt++;
                }

                if (i == 2) {
                    zt--;
                }

                if (i == 3) {
                    zt++;
                }

                if (xt != xFrom || y != yFrom || zt != zFrom) {
                    target = this.checkTarget(level, xt, y, zt, target);
                }

                if (level.isSolidTile(xt, y, zt) && !level.isSolidTile(x, y + 1, z)) {
                    if (xt != xFrom || y + 1 != yFrom || zt != zFrom) {
                        target = this.checkTarget(level, xt, y + 1, zt, target);
                    }
                } else if (!level.isSolidTile(xt, y, zt) && (xt != xFrom || y - 1 != yFrom || zt != zFrom)) {
                    target = this.checkTarget(level, xt, y - 1, zt, target);
                }
            }

            if (target > 0) {
                target--;
            } else {
                target = 0;
            }
        }

        if (data != target) {
            level.noNeighborUpdate = true;
            level.setData(x, y, z, target);
            level.setTilesDirty(x, y, z, x, y, z);
            level.noNeighborUpdate = false;

            for (int i = 0; i < 4; i++) {
                int x2 = x;
                int z2 = z;
                int y2 = y - 1;
                if (i == 0) {
                    x2--;
                }

                if (i == 1) {
                    x2++;
                }

                if (i == 2) {
                    z2--;
                }

                if (i == 3) {
                    z2++;
                }

                if (level.isSolidTile(x2, y, z2)) {
                    y2 += 2;
                }

                int old = 0;
                old = this.checkTarget(level, x2, y, z2, -1);
                target = level.getData(x, y, z);
                if (target > 0) {
                    target--;
                }

                if (old >= 0 && old != target) {
                    this.updatePowerStrength(level, x2, y, z2, x, y, z);
                }

                old = this.checkTarget(level, x2, y2, z2, -1);
                target = level.getData(x, y, z);
                if (target > 0) {
                    target--;
                }

                if (old >= 0 && old != target) {
                    this.updatePowerStrength(level, x2, y2, z2, x, y, z);
                }
            }

            if (data == 0 || target == 0) {
                this.toUpdate.add(new TilePos(x, y, z));
                this.toUpdate.add(new TilePos(x - 1, y, z));
                this.toUpdate.add(new TilePos(x + 1, y, z));
                this.toUpdate.add(new TilePos(x, y - 1, z));
                this.toUpdate.add(new TilePos(x, y + 1, z));
                this.toUpdate.add(new TilePos(x, y, z - 1));
                this.toUpdate.add(new TilePos(x, y, z + 1));
            }
        }
    }

    private void checkCornerChangeAt(Level level, int x, int y, int z) {
        if (level.getTile(x, y, z) == this.id) {
            level.updateNeighborsAt(x, y, z, this.id);
            level.updateNeighborsAt(x - 1, y, z, this.id);
            level.updateNeighborsAt(x + 1, y, z, this.id);
            level.updateNeighborsAt(x, y, z - 1, this.id);
            level.updateNeighborsAt(x, y, z + 1, this.id);
            level.updateNeighborsAt(x, y - 1, z, this.id);
            level.updateNeighborsAt(x, y + 1, z, this.id);
        }
    }

    public void onPlace(Level level, int x, int y, int z) {
        super.onPlace(level, x, y, z);
        if (!level.isOnline) {
            this.updatePowerStrength(level, x, y, z);
            level.updateNeighborsAt(x, y + 1, z, this.id);
            level.updateNeighborsAt(x, y - 1, z, this.id);
            this.checkCornerChangeAt(level, x - 1, y, z);
            this.checkCornerChangeAt(level, x + 1, y, z);
            this.checkCornerChangeAt(level, x, y, z - 1);
            this.checkCornerChangeAt(level, x, y, z + 1);
            if (level.isSolidTile(x - 1, y, z)) {
                this.checkCornerChangeAt(level, x - 1, y + 1, z);
            } else {
                this.checkCornerChangeAt(level, x - 1, y - 1, z);
            }

            if (level.isSolidTile(x + 1, y, z)) {
                this.checkCornerChangeAt(level, x + 1, y + 1, z);
            } else {
                this.checkCornerChangeAt(level, x + 1, y - 1, z);
            }

            if (level.isSolidTile(x, y, z - 1)) {
                this.checkCornerChangeAt(level, x, y + 1, z - 1);
            } else {
                this.checkCornerChangeAt(level, x, y - 1, z - 1);
            }

            if (level.isSolidTile(x, y, z + 1)) {
                this.checkCornerChangeAt(level, x, y + 1, z + 1);
            } else {
                this.checkCornerChangeAt(level, x, y - 1, z + 1);
            }
        }
    }

    public void onRemove(Level level, int x, int y, int z) {
        super.onRemove(level, x, y, z);
        if (!level.isOnline) {
            level.updateNeighborsAt(x, y + 1, z, this.id);
            level.updateNeighborsAt(x, y - 1, z, this.id);
            this.updatePowerStrength(level, x, y, z);
            this.checkCornerChangeAt(level, x - 1, y, z);
            this.checkCornerChangeAt(level, x + 1, y, z);
            this.checkCornerChangeAt(level, x, y, z - 1);
            this.checkCornerChangeAt(level, x, y, z + 1);
            if (level.isSolidTile(x - 1, y, z)) {
                this.checkCornerChangeAt(level, x - 1, y + 1, z);
            } else {
                this.checkCornerChangeAt(level, x - 1, y - 1, z);
            }

            if (level.isSolidTile(x + 1, y, z)) {
                this.checkCornerChangeAt(level, x + 1, y + 1, z);
            } else {
                this.checkCornerChangeAt(level, x + 1, y - 1, z);
            }

            if (level.isSolidTile(x, y, z - 1)) {
                this.checkCornerChangeAt(level, x, y + 1, z - 1);
            } else {
                this.checkCornerChangeAt(level, x, y - 1, z - 1);
            }

            if (level.isSolidTile(x, y, z + 1)) {
                this.checkCornerChangeAt(level, x, y + 1, z + 1);
            } else {
                this.checkCornerChangeAt(level, x, y - 1, z + 1);
            }
        }
    }

    private int checkTarget(Level level, int x, int y, int z, int odds) {
        if (level.getTile(x, y, z) != this.id) {
            return odds;
        }

        int f = level.getData(x, y, z);
        return f > odds ? f : odds;
    }

    public void neighborChanged(Level level, int x, int y, int z, int type) {
        if (!level.isOnline) {
            int face = level.getData(x, y, z);
            boolean ok = this.mayPlace(level, x, y, z);
            if (!ok) {
                this.spawnResources(level, x, y, z, face);
                level.setTile(x, y, z, 0);
            } else {
                this.updatePowerStrength(level, x, y, z);
            }

            super.neighborChanged(level, x, y, z, type);
        }
    }

    public int getResource(int data, Random random) {
        return Item.redStone.id;
    }

    public boolean getDirectSignal(Level level, int x, int y, int z, int dir) {
        return !this.shouldSignal ? false : this.getSignal(level, x, y, z, dir);
    }

    public boolean getSignal(LevelSource level, int x, int y, int z, int dir) {
        if (!this.shouldSignal) {
            return false;
        }

        if (level.getData(x, y, z) == 0) {
            return false;
        }

        if (dir == 1) {
            return true;
        }

        boolean w = shouldConnectTo(level, x - 1, y, z, 1) || !level.isSolidTile(x - 1, y, z) && shouldConnectTo(level, x - 1, y - 1, z, -1);
        boolean e = shouldConnectTo(level, x + 1, y, z, 3) || !level.isSolidTile(x + 1, y, z) && shouldConnectTo(level, x + 1, y - 1, z, -1);
        boolean n = shouldConnectTo(level, x, y, z - 1, 2) || !level.isSolidTile(x, y, z - 1) && shouldConnectTo(level, x, y - 1, z - 1, -1);
        boolean s = shouldConnectTo(level, x, y, z + 1, 0) || !level.isSolidTile(x, y, z + 1) && shouldConnectTo(level, x, y - 1, z + 1, -1);
        if (!level.isSolidTile(x, y + 1, z)) {
            if (level.isSolidTile(x - 1, y, z) && shouldConnectTo(level, x - 1, y + 1, z, -1)) {
                w = true;
            }

            if (level.isSolidTile(x + 1, y, z) && shouldConnectTo(level, x + 1, y + 1, z, -1)) {
                e = true;
            }

            if (level.isSolidTile(x, y, z - 1) && shouldConnectTo(level, x, y + 1, z - 1, -1)) {
                n = true;
            }

            if (level.isSolidTile(x, y, z + 1) && shouldConnectTo(level, x, y + 1, z + 1, -1)) {
                s = true;
            }
        }

        if (!n && !e && !w && !s && dir >= 2 && dir <= 5) {
            return true;
        } else if (dir == 2 && n && !w && !e) {
            return true;
        } else if (dir == 3 && s && !w && !e) {
            return true;
        } else {
            return dir == 4 && w && !n && !s ? true : dir == 5 && e && !n && !s;
        }
    }

    public boolean isSignalSource() {
        return this.shouldSignal;
    }

    public void animateTick(Level level, int x, int y, int z, Random random) {
        int data = level.getData(x, y, z);
        if (data > 0) {
            double xp = x + 0.5 + (random.nextFloat() - 0.5) * 0.2;
            double yp = y + 0.0625F;
            double zp = z + 0.5 + (random.nextFloat() - 0.5) * 0.2;
            float pow = data / 15.0F;
            float xd = pow * 0.6F + 0.4F;
            if (data == 0) {
                xd = 0.0F;
            }

            float yd = pow * pow * 0.7F - 0.5F;
            float zd = pow * pow * 0.6F - 0.7F;
            if (yd < 0.0F) {
                yd = 0.0F;
            }

            if (zd < 0.0F) {
                zd = 0.0F;
            }

            level.addParticle("reddust", xp, yp, zp, xd, yd, zd);
        }
    }

    public static boolean shouldConnectTo(LevelSource level, int x, int y, int z, int direction) {
        int tile = level.getTile(x, y, z);
        if (tile == Tile.redStoneDust.id) {
            return true;
        }

        if (tile == 0) {
            return false;
        }

        if (Tile.tiles[tile].isSignalSource()) {
            return true;
        }

        if (tile != Tile.diode_off.id && tile != Tile.diode_on.id) {
            return false;
        }

        int data = level.getData(x, y, z);
        return direction == Direction.DIRECTION_OPPOSITE[data & 3];
    }
}
