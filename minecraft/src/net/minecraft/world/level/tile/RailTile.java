package net.minecraft.world.level.tile;

import net.minecraft.client.renderer.texture.IconRegister;
import net.minecraft.client.renderer.texture.Icon;
import java.util.ArrayList;
import java.util.List;
import java.util.Random;
import net.minecraft.world.level.Level;
import net.minecraft.world.level.LevelSource;
import net.minecraft.world.level.TilePos;
import net.minecraft.world.level.material.Material;
import net.minecraft.world.phys.AABB;
import net.minecraft.world.phys.HitResult;
import net.minecraft.world.phys.Vec3;

public class RailTile extends Tile {
    private final boolean straightOnly;

    public static final boolean isRailTile(Level level, int x, int y, int z) {
        int tile = level.getTile(x, y, z);
        return tile == Tile.rail.id || tile == Tile.goldenRail.id || tile == Tile.detectorRail.id;
    }

    public static final boolean isRailTile(int tile) {
        return tile == Tile.rail.id || tile == Tile.goldenRail.id || tile == Tile.detectorRail.id;
    }

    private Icon iconAlt;

    protected RailTile(int id, boolean straightOnly) {
        super(id, Material.decoration);
        this.straightOnly = straightOnly;
        this.setShape(0.0F, 0.0F, 0.0F, 1.0F, 0.125F, 1.0F);
    }

    public boolean isStraightOnly() {
        return this.straightOnly;
    }

    public AABB getAABB(Level level, int x, int y, int z) {
        return null;
    }

    public boolean isSolidRender() {
        return false;
    }

    public HitResult clip(Level level, int xt, int yt, int zt, Vec3 a, Vec3 b) {
        this.updateShape(level, xt, yt, zt);
        return super.clip(level, xt, yt, zt, a, b);
    }

    public void updateShape(LevelSource level, int x, int y, int z) {
        int data = level.getData(x, y, z);
        if (data >= 2 && data <= 5) {
            this.setShape(0.0F, 0.0F, 0.0F, 1.0F, 0.625F, 1.0F);
        } else {
            this.setShape(0.0F, 0.0F, 0.0F, 1.0F, 0.125F, 1.0F);
        }
    }

    /**
     * Rails that can curve have a second texture for curves ({@code <name>_turned}); powered rails have one for
     * when they are powered ({@code <name>_powered}).
     */
    public void registerIcons(IconRegister register) {
        super.registerIcons(register);
        if (!this.straightOnly) {
            this.iconAlt = register.registerIcon(this.getTextureName() + "_turned");
        } else if (this.id == Tile.goldenRail.id) {
            this.iconAlt = register.registerIcon(this.getTextureName() + "_powered");
        } else {
            this.iconAlt = this.icon;
        }
    }

    public Icon getTexture(int face, int data) {
        if (this.straightOnly) {
            if (this.id == Tile.goldenRail.id && (data & 8) != 0) {
                return this.iconAlt;
            }
        } else if (data >= 6) {
            return this.iconAlt;
        }

        return this.icon;
    }

    public boolean isCubeShaped() {
        return false;
    }

    public int getRenderShape() {
        return 9;
    }

    public int getResourceCount(Random random) {
        return 1;
    }

    public boolean mayPlace(Level level, int x, int y, int z) {
        return level.isSolidTile(x, y - 1, z);
    }

    public void onPlace(Level level, int x, int y, int z) {
        if (!level.isOnline) {
            this.updateDir(level, x, y, z, true);
        }
    }

    public void neighborChanged(Level level, int x, int y, int z, int type) {
        if (!level.isOnline) {
            int data = level.getData(x, y, z);
            int dir = data;
            if (this.straightOnly) {
                dir &= 7;
            }

            boolean remove = false;
            if (!level.isSolidTile(x, y - 1, z)) {
                remove = true;
            }

            if (dir == 2 && !level.isSolidTile(x + 1, y, z)) {
                remove = true;
            }

            if (dir == 3 && !level.isSolidTile(x - 1, y, z)) {
                remove = true;
            }

            if (dir == 4 && !level.isSolidTile(x, y, z - 1)) {
                remove = true;
            }

            if (dir == 5 && !level.isSolidTile(x, y, z + 1)) {
                remove = true;
            }

            if (remove) {
                this.spawnResources(level, x, y, z, level.getData(x, y, z));
                level.setTile(x, y, z, 0);
            } else if (this.id == Tile.goldenRail.id) {
                boolean signal = level.hasNeighborSignal(x, y, z) || level.hasNeighborSignal(x, y + 1, z);
                signal = signal || this.findPower(level, x, y, z, data, true, 0) || this.findPower(level, x, y, z, data, false, 0);
                boolean changed = false;
                if (signal && (data & 8) == 0) {
                    level.setData(x, y, z, dir | 8);
                    changed = true;
                } else if (!signal && (data & 8) != 0) {
                    level.setData(x, y, z, dir);
                    changed = true;
                }

                if (changed) {
                    level.updateNeighborsAt(x, y - 1, z, this.id);
                    if (dir == 2 || dir == 3 || dir == 4 || dir == 5) {
                        level.updateNeighborsAt(x, y + 1, z, this.id);
                    }
                }
            } else if (type > 0
                && Tile.tiles[type].isSignalSource()
                && !this.straightOnly
                && new RailTile.Rail(level, x, y, z).countPotentialConnections() == 3) {
                this.updateDir(level, x, y, z, false);
            }
        }
    }

    private void updateDir(Level level, int x, int y, int z, boolean first) {
        if (!level.isOnline) {
            new RailTile.Rail(level, x, y, z).place(level.hasNeighborSignal(x, y, z), first);
        }
    }

    private boolean findPower(Level level, int x, int y, int z, int data, boolean forward, int searchDepth) {
        if (searchDepth >= 8) {
            return false;
        }

        int dir = data & 7;
        boolean checkBelow = true;
        switch (dir) {
            case 0:
                if (forward) {
                    z++;
                } else {
                    z--;
                }
                break;
            case 1:
                if (forward) {
                    x--;
                } else {
                    x++;
                }
                break;
            case 2:
                if (forward) {
                    x--;
                } else {
                    x++;
                    y++;
                    checkBelow = false;
                }

                dir = 1;
                break;
            case 3:
                if (forward) {
                    x--;
                    y++;
                    checkBelow = false;
                } else {
                    x++;
                }

                dir = 1;
                break;
            case 4:
                if (forward) {
                    z++;
                } else {
                    z--;
                    y++;
                    checkBelow = false;
                }

                dir = 0;
                break;
            case 5:
                if (forward) {
                    z++;
                    y++;
                    checkBelow = false;
                } else {
                    z--;
                }

                dir = 0;
        }

        return this.isPoweredRail(level, x, y, z, forward, searchDepth, dir)
            ? true
            : checkBelow && this.isPoweredRail(level, x, y - 1, z, forward, searchDepth, dir);
    }

    private boolean isPoweredRail(Level level, int x, int y, int z, boolean forward, int searchDepth, int dir) {
        int tile = level.getTile(x, y, z);
        if (tile == Tile.goldenRail.id) {
            int data = level.getData(x, y, z);
            int myDir = data & 7;
            if (dir == 1 && (myDir == 0 || myDir == 4 || myDir == 5)) {
                return false;
            }

            if (dir == 0 && (myDir == 1 || myDir == 2 || myDir == 3)) {
                return false;
            }

            if ((data & 8) != 0) {
                if (!level.hasNeighborSignal(x, y, z) && !level.hasNeighborSignal(x, y + 1, z)) {
                    return this.findPower(level, x, y, z, data, forward, searchDepth + 1);
                }

                return true;
            }
        }

        return false;
    }

    public int getPistonReaction() {
        return 0;
    }

    private class Rail {
        private Level level;
        private int x;
        private int y;
        private int z;
        private final boolean straightOnly;
        private List<TilePos> connections = new ArrayList<>();

        public Rail(Level level, int x, int y, int z) {
            this.level = level;
            this.x = x;
            this.y = y;
            this.z = z;
            int tile = level.getTile(x, y, z);
            int direction = level.getData(x, y, z);
            if (((RailTile)Tile.tiles[tile]).straightOnly) {
                this.straightOnly = true;
                direction &= -9;
            } else {
                this.straightOnly = false;
            }

            this.updateConnections(direction);
        }

        private void updateConnections(int direction) {
            this.connections.clear();
            if (direction == 0) {
                this.connections.add(new TilePos(this.x, this.y, this.z - 1));
                this.connections.add(new TilePos(this.x, this.y, this.z + 1));
            } else if (direction == 1) {
                this.connections.add(new TilePos(this.x - 1, this.y, this.z));
                this.connections.add(new TilePos(this.x + 1, this.y, this.z));
            } else if (direction == 2) {
                this.connections.add(new TilePos(this.x - 1, this.y, this.z));
                this.connections.add(new TilePos(this.x + 1, this.y + 1, this.z));
            } else if (direction == 3) {
                this.connections.add(new TilePos(this.x - 1, this.y + 1, this.z));
                this.connections.add(new TilePos(this.x + 1, this.y, this.z));
            } else if (direction == 4) {
                this.connections.add(new TilePos(this.x, this.y + 1, this.z - 1));
                this.connections.add(new TilePos(this.x, this.y, this.z + 1));
            } else if (direction == 5) {
                this.connections.add(new TilePos(this.x, this.y, this.z - 1));
                this.connections.add(new TilePos(this.x, this.y + 1, this.z + 1));
            } else if (direction == 6) {
                this.connections.add(new TilePos(this.x + 1, this.y, this.z));
                this.connections.add(new TilePos(this.x, this.y, this.z + 1));
            } else if (direction == 7) {
                this.connections.add(new TilePos(this.x - 1, this.y, this.z));
                this.connections.add(new TilePos(this.x, this.y, this.z + 1));
            } else if (direction == 8) {
                this.connections.add(new TilePos(this.x - 1, this.y, this.z));
                this.connections.add(new TilePos(this.x, this.y, this.z - 1));
            } else if (direction == 9) {
                this.connections.add(new TilePos(this.x + 1, this.y, this.z));
                this.connections.add(new TilePos(this.x, this.y, this.z - 1));
            }
        }

        private void removeSoftConnections() {
            for (int i = 0; i < this.connections.size(); i++) {
                RailTile.Rail rail = this.getRail(this.connections.get(i));
                if (rail != null && rail.connectsTo(this)) {
                    this.connections.set(i, new TilePos(rail.x, rail.y, rail.z));
                } else {
                    this.connections.remove(i--);
                }
            }
        }

        private boolean hasRail(int x, int y, int z) {
            if (RailTile.isRailTile(this.level, x, y, z)) {
                return true;
            } else {
                return RailTile.isRailTile(this.level, x, y + 1, z) ? true : RailTile.isRailTile(this.level, x, y - 1, z);
            }
        }

        private RailTile.Rail getRail(TilePos tilePos) {
            if (RailTile.isRailTile(this.level, tilePos.x, tilePos.y, tilePos.z)) {
                return RailTile.this.new Rail(this.level, tilePos.x, tilePos.y, tilePos.z);
            } else if (RailTile.isRailTile(this.level, tilePos.x, tilePos.y + 1, tilePos.z)) {
                return RailTile.this.new Rail(this.level, tilePos.x, tilePos.y + 1, tilePos.z);
            } else {
                return RailTile.isRailTile(this.level, tilePos.x, tilePos.y - 1, tilePos.z)
                    ? RailTile.this.new Rail(this.level, tilePos.x, tilePos.y - 1, tilePos.z)
                    : null;
            }
        }

        private boolean connectsTo(RailTile.Rail rail) {
            for (int i = 0; i < this.connections.size(); i++) {
                TilePos tilePos = this.connections.get(i);
                if (tilePos.x == rail.x && tilePos.z == rail.z) {
                    return true;
                }
            }

            return false;
        }

        private boolean hasConnection(int x, int y, int z) {
            for (int i = 0; i < this.connections.size(); i++) {
                TilePos tilePos = this.connections.get(i);
                if (tilePos.x == x && tilePos.z == z) {
                    return true;
                }
            }

            return false;
        }

        private int countPotentialConnections() {
            int count = 0;
            if (this.hasRail(this.x, this.y, this.z - 1)) {
                count++;
            }

            if (this.hasRail(this.x, this.y, this.z + 1)) {
                count++;
            }

            if (this.hasRail(this.x - 1, this.y, this.z)) {
                count++;
            }

            if (this.hasRail(this.x + 1, this.y, this.z)) {
                count++;
            }

            return count;
        }

        private boolean canConnectTo(RailTile.Rail rail) {
            if (this.connectsTo(rail)) {
                return true;
            }

            if (this.connections.size() == 2) {
                return false;
            }

            if (this.connections.size() == 0) {
                return true;
            }

            TilePos tilePos = this.connections.get(0);
            return rail.y == this.y && tilePos.y == this.y ? true : true;
        }

        private void connectTo(RailTile.Rail rail) {
            this.connections.add(new TilePos(rail.x, rail.y, rail.z));
            boolean n = this.hasConnection(this.x, this.y, this.z - 1);
            boolean s = this.hasConnection(this.x, this.y, this.z + 1);
            boolean w = this.hasConnection(this.x - 1, this.y, this.z);
            boolean e = this.hasConnection(this.x + 1, this.y, this.z);
            byte dir = -1;
            if (n || s) {
                dir = 0;
            }

            if (w || e) {
                dir = 1;
            }

            if (!this.straightOnly) {
                if (s && e && !n && !w) {
                    dir = 6;
                }

                if (s && w && !n && !e) {
                    dir = 7;
                }

                if (n && w && !s && !e) {
                    dir = 8;
                }

                if (n && e && !s && !w) {
                    dir = 9;
                }
            }

            if (dir == 0) {
                if (RailTile.isRailTile(this.level, this.x, this.y + 1, this.z - 1)) {
                    dir = 4;
                }

                if (RailTile.isRailTile(this.level, this.x, this.y + 1, this.z + 1)) {
                    dir = 5;
                }
            }

            if (dir == 1) {
                if (RailTile.isRailTile(this.level, this.x + 1, this.y + 1, this.z)) {
                    dir = 2;
                }

                if (RailTile.isRailTile(this.level, this.x - 1, this.y + 1, this.z)) {
                    dir = 3;
                }
            }

            if (dir < 0) {
                dir = 0;
            }

            int data = dir;
            if (this.straightOnly) {
                data = this.level.getData(this.x, this.y, this.z) & 8 | dir;
            }

            this.level.setData(this.x, this.y, this.z, data);
        }

        private boolean hasNeighborRail(int x, int y, int z) {
            RailTile.Rail rail = this.getRail(new TilePos(x, y, z));
            if (rail == null) {
                return false;
            }

            rail.removeSoftConnections();
            return rail.canConnectTo(this);
        }

        public void place(boolean hasSignal, boolean first) {
            boolean n = this.hasNeighborRail(this.x, this.y, this.z - 1);
            boolean s = this.hasNeighborRail(this.x, this.y, this.z + 1);
            boolean w = this.hasNeighborRail(this.x - 1, this.y, this.z);
            boolean e = this.hasNeighborRail(this.x + 1, this.y, this.z);
            byte dir = -1;
            if ((n || s) && !w && !e) {
                dir = 0;
            }

            if ((w || e) && !n && !s) {
                dir = 1;
            }

            if (!this.straightOnly) {
                if (s && e && !n && !w) {
                    dir = 6;
                }

                if (s && w && !n && !e) {
                    dir = 7;
                }

                if (n && w && !s && !e) {
                    dir = 8;
                }

                if (n && e && !s && !w) {
                    dir = 9;
                }
            }

            if (dir == -1) {
                if (n || s) {
                    dir = 0;
                }

                if (w || e) {
                    dir = 1;
                }

                if (!this.straightOnly) {
                    if (hasSignal) {
                        if (s && e) {
                            dir = 6;
                        }

                        if (w && s) {
                            dir = 7;
                        }

                        if (e && n) {
                            dir = 9;
                        }

                        if (n && w) {
                            dir = 8;
                        }
                    } else {
                        if (n && w) {
                            dir = 8;
                        }

                        if (e && n) {
                            dir = 9;
                        }

                        if (w && s) {
                            dir = 7;
                        }

                        if (s && e) {
                            dir = 6;
                        }
                    }
                }
            }

            if (dir == 0) {
                if (RailTile.isRailTile(this.level, this.x, this.y + 1, this.z - 1)) {
                    dir = 4;
                }

                if (RailTile.isRailTile(this.level, this.x, this.y + 1, this.z + 1)) {
                    dir = 5;
                }
            }

            if (dir == 1) {
                if (RailTile.isRailTile(this.level, this.x + 1, this.y + 1, this.z)) {
                    dir = 2;
                }

                if (RailTile.isRailTile(this.level, this.x - 1, this.y + 1, this.z)) {
                    dir = 3;
                }
            }

            if (dir < 0) {
                dir = 0;
            }

            this.updateConnections(dir);
            int data = dir;
            if (this.straightOnly) {
                data = this.level.getData(this.x, this.y, this.z) & 8 | dir;
            }

            if (first || this.level.getData(this.x, this.y, this.z) != data) {
                this.level.setData(this.x, this.y, this.z, data);

                for (int i = 0; i < this.connections.size(); i++) {
                    RailTile.Rail rail = this.getRail(this.connections.get(i));
                    if (rail != null) {
                        rail.removeSoftConnections();
                        if (rail.canConnectTo(this)) {
                            rail.connectTo(this);
                        }
                    }
                }
            }
        }
    }
}
