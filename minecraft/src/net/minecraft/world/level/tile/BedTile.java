package net.minecraft.world.level.tile;

import net.minecraft.client.renderer.texture.IconRegister;
import net.minecraft.client.renderer.texture.Icon;
import java.util.Random;
import net.minecraft.Direction;
import net.minecraft.Pos;
import net.minecraft.world.entity.player.BedSleepingResult;
import net.minecraft.world.entity.player.Player;
import net.minecraft.world.item.Item;
import net.minecraft.world.level.Level;
import net.minecraft.world.level.LevelSource;
import net.minecraft.world.level.material.Material;

public class BedTile extends Tile {
    public static final int[][] HEAD_DIRECTION_OFFSETS = new int[][]{{0, 1}, {-1, 0}, {0, -1}, {1, 0}};

    public BedTile(int id) {
        super(id, Material.cloth);
        this.setShape();
    }

    public boolean use(Level level, int x, int y, int z, Player player) {
        if (level.isOnline) {
            return true;
        }

        int data = level.getData(x, y, z);
        if (!isHeadPiece(data)) {
            int direction = getDirection(data);
            x += HEAD_DIRECTION_OFFSETS[direction][0];
            z += HEAD_DIRECTION_OFFSETS[direction][1];
            if (level.getTile(x, y, z) != this.id) {
                return true;
            }

            data = level.getData(x, y, z);
        }

        if (!level.dimension.mayRespawn()) {
            double xc = x + 0.5;
            double yc = y + 0.5;
            double zc = z + 0.5;
            level.setTile(x, y, z, 0);
            int direction = getDirection(data);
            x += HEAD_DIRECTION_OFFSETS[direction][0];
            z += HEAD_DIRECTION_OFFSETS[direction][1];
            if (level.getTile(x, y, z) == this.id) {
                level.setTile(x, y, z, 0);
                xc = (xc + x + 0.5) / 2.0;
                yc = (yc + y + 0.5) / 2.0;
                zc = (zc + z + 0.5) / 2.0;
            }

            level.explode(null, x + 0.5F, y + 0.5F, z + 0.5F, 5.0F, true);
            return true;
        } else {
            if (isOccupied(data)) {
                Player sleepingPlayer = null;

                for (Player i : level.players) {
                    if (i.isSleeping()) {
                        Pos pos = i.bedPosition;
                        if (pos.x == x && pos.y == y && pos.z == z) {
                            sleepingPlayer = i;
                        }
                    }
                }

                if (sleepingPlayer != null) {
                    player.displayClientMessage("tile.bed.occupied");
                    return true;
                }

                setOccupied(level, x, y, z, false);
            }

            BedSleepingResult result = player.startSleepInBed(x, y, z);
            if (result == BedSleepingResult.OK) {
                setOccupied(level, x, y, z, true);
                return true;
            }

            if (result == BedSleepingResult.NOT_POSSIBLE_NOW) {
                player.displayClientMessage("tile.bed.noSleep");
            }

            return true;
        }
    }

    private Icon iconFeetTop;
    private Icon iconFeetSide;
    private Icon iconFeetEnd;
    private Icon iconHeadTop;
    private Icon iconHeadSide;
    private Icon iconHeadEnd;

    public void registerIcons(IconRegister register) {
        this.iconFeetTop = register.registerIcon(this.getTextureName() + "_feet_top");
        this.iconFeetSide = register.registerIcon(this.getTextureName() + "_feet_side");
        this.iconFeetEnd = register.registerIcon(this.getTextureName() + "_feet_end");
        this.iconHeadTop = register.registerIcon(this.getTextureName() + "_head_top");
        this.iconHeadSide = register.registerIcon(this.getTextureName() + "_head_side");
        this.iconHeadEnd = register.registerIcon(this.getTextureName() + "_head_end");
        this.icon = this.iconFeetTop;
    }

    public Icon getTexture(int face, int data) {
        if (face == 0) {
            return Tile.wood.getTexture(face);
        }

        int direction = getDirection(data);
        int tileFacing = Direction.RELATIVE_DIRECTION_FACING[direction][face];
        if (isHeadPiece(data)) {
            if (tileFacing == 2) {
                return this.iconHeadEnd;
            } else {
                return tileFacing != 5 && tileFacing != 4 ? this.iconHeadTop : this.iconHeadSide;
            }
        } else if (tileFacing == 3) {
            return this.iconFeetEnd;
        } else {
            return tileFacing != 5 && tileFacing != 4 ? this.iconFeetTop : this.iconFeetSide;
        }
    }

    public int getRenderShape() {
        return 14;
    }

    public boolean isCubeShaped() {
        return false;
    }

    public boolean isSolidRender() {
        return false;
    }

    public void updateShape(LevelSource level, int x, int y, int z) {
        this.setShape();
    }

    public void neighborChanged(Level level, int x, int y, int z, int type) {
        int data = level.getData(x, y, z);
        int direction = getDirection(data);
        if (isHeadPiece(data)) {
            if (level.getTile(x - HEAD_DIRECTION_OFFSETS[direction][0], y, z - HEAD_DIRECTION_OFFSETS[direction][1]) != this.id) {
                level.setTile(x, y, z, 0);
            }
        } else if (level.getTile(x + HEAD_DIRECTION_OFFSETS[direction][0], y, z + HEAD_DIRECTION_OFFSETS[direction][1]) != this.id) {
            level.setTile(x, y, z, 0);
            if (!level.isOnline) {
                this.spawnResources(level, x, y, z, data);
            }
        }
    }

    public int getResource(int data, Random random) {
        return isHeadPiece(data) ? 0 : Item.bed.id;
    }

    private void setShape() {
        this.setShape(0.0F, 0.0F, 0.0F, 1.0F, 0.5625F, 1.0F);
    }

    public static int getDirection(int data) {
        return data & 3;
    }

    public static boolean isHeadPiece(int data) {
        return (data & 8) != 0;
    }

    public static boolean isOccupied(int data) {
        return (data & 4) != 0;
    }

    public static void setOccupied(Level level, int x, int y, int z, boolean occupied) {
        int data = level.getData(x, y, z);
        if (occupied) {
            data |= 4;
        } else {
            data &= -5;
        }

        level.setData(x, y, z, data);
    }

    public static Pos findStandUpPosition(Level level, int x, int y, int z, int skipCount) {
        int data = level.getData(x, y, z);
        int direction = getDirection(data);

        for (int step = 0; step <= 1; step++) {
            int startX = x - HEAD_DIRECTION_OFFSETS[direction][0] * step - 1;
            int startZ = z - HEAD_DIRECTION_OFFSETS[direction][1] * step - 1;
            int endX = startX + 2;
            int endZ = startZ + 2;

            for (int standX = startX; standX <= endX; standX++) {
                for (int standZ = startZ; standZ <= endZ; standZ++) {
                    if (level.isSolidTile(standX, y - 1, standZ) && level.isEmptyTile(standX, y, standZ) && level.isEmptyTile(standX, y + 1, standZ)) {
                        if (skipCount <= 0) {
                            return new Pos(standX, y, standZ);
                        }

                        skipCount--;
                    }
                }
            }
        }

        return null;
    }

    public void spawnResources(Level level, int x, int y, int z, int data, float odds) {
        if (!isHeadPiece(data)) {
            super.spawnResources(level, x, y, z, data, odds);
        }
    }

    public int getPistonReaction() {
        return 1;
    }
}
