package net.minecraft.world.level.tile;

import net.minecraft.client.renderer.texture.IconRegister;
import net.minecraft.client.renderer.texture.Icon;
import java.util.ArrayList;
import net.minecraft.Facing;
import net.minecraft.world.entity.Mob;
import net.minecraft.world.entity.player.Player;
import net.minecraft.world.level.Level;
import net.minecraft.world.level.LevelSource;
import net.minecraft.world.level.material.Material;
import net.minecraft.world.level.tile.entity.PistonPieceEntity;
import net.minecraft.world.level.tile.entity.TileEntity;
import net.minecraft.world.phys.AABB;
import util.Mth;

public class PistonBaseTile extends Tile {
    private boolean sticky;
    private boolean moving;

    private Icon iconInner;
    private Icon iconBottom;
    private Icon iconSide;

    public PistonBaseTile(int id, boolean sticky) {
        super(id, Material.piston);
        this.sticky = sticky;
        this.setSoundType(SOUND_STONE);
        this.setDestroyTime(0.5F);
    }

    public void registerIcons(IconRegister register) {
        this.icon = register.registerIcon(this.getTextureName() + (this.sticky ? "_top_sticky" : "_top_normal"));
        this.iconInner = register.registerIcon(this.getTextureName() + "_inner");
        this.iconBottom = register.registerIcon(this.getTextureName() + "_bottom");
        this.iconSide = register.registerIcon(this.getTextureName() + "_side");
    }

    /** The texture of the front of this piston's head. */
    public Icon getHeadTexture() {
        return this.icon;
    }

    public Icon getTexture(int face, int data) {
        int facing = getFacingFromData(data);
        if (facing > 5) {
            return this.icon;
        } else if (face == facing) {
            return !isArmOut(data)
                    && !(this.xx0 > 0.0)
                    && !(this.yy0 > 0.0)
                    && !(this.zz0 > 0.0)
                    && !(this.xx1 < 1.0)
                    && !(this.yy1 < 1.0)
                    && !(this.zz1 < 1.0)
                ? this.icon
                : this.iconInner;
        } else {
            return face == Facing.OPPOSITE_FACING[facing] ? this.iconBottom : this.iconSide;
        }
    }

    public int getRenderShape() {
        return 16;
    }

    public boolean isSolidRender() {
        return false;
    }

    public boolean use(Level level, int x, int y, int z, Player player) {
        return false;
    }

    public void setPlacedBy(Level level, int x, int y, int z, Mob by) {
        int data = getFacingFor(level, x, y, z, (Player)by);
        level.setData(x, y, z, data);
        if (!level.isOnline) {
            this.checkSignal(level, x, y, z);
        }
    }

    public void neighborChanged(Level level, int x, int y, int z, int type) {
        if (!level.isOnline && !this.moving) {
            this.checkSignal(level, x, y, z);
        }
    }

    public void onPlace(Level level, int x, int y, int z) {
        if (!level.isOnline && level.getTileEntity(x, y, z) == null) {
            this.checkSignal(level, x, y, z);
        }
    }

    private void checkSignal(Level level, int x, int y, int z) {
        int data = level.getData(x, y, z);
        int facing = getFacingFromData(data);
        boolean signal = this.hasSignal(level, x, y, z, facing);
        if (data != 7) {
            if (signal && !isArmOut(data)) {
                if (canPushLine(level, x, y, z, facing)) {
                    level.setDataNoUpdate(x, y, z, facing | 8);
                    level.tileEvent(x, y, z, 0, facing);
                }
            } else if (!signal && isArmOut(data)) {
                level.setDataNoUpdate(x, y, z, facing);
                level.tileEvent(x, y, z, 1, facing);
            }
        }
    }

    private boolean hasSignal(Level level, int x, int y, int z, int facing) {
        if (facing != 0 && level.getSignal(x, y - 1, z, 0)) {
            return true;
        } else if (facing != 1 && level.getSignal(x, y + 1, z, 1)) {
            return true;
        } else if (facing != 2 && level.getSignal(x, y, z - 1, 2)) {
            return true;
        } else if (facing != 3 && level.getSignal(x, y, z + 1, 3)) {
            return true;
        } else if (facing != 5 && level.getSignal(x + 1, y, z, 5)) {
            return true;
        } else if (facing != 4 && level.getSignal(x - 1, y, z, 4)) {
            return true;
        } else if (level.getSignal(x, y, z, 0)) {
            return true;
        } else if (level.getSignal(x, y + 2, z, 1)) {
            return true;
        } else if (level.getSignal(x, y + 1, z - 1, 2)) {
            return true;
        } else if (level.getSignal(x, y + 1, z + 1, 3)) {
            return true;
        } else {
            return level.getSignal(x - 1, y + 1, z, 4) ? true : level.getSignal(x + 1, y + 1, z, 5);
        }
    }

    public void triggerEvent(Level level, int x, int y, int z, int b0, int b1) {
        this.moving = true;
        int facing = b1;
        if (b0 == 0) {
            if (this.pushLine(level, x, y, z, facing)) {
                level.setData(x, y, z, facing | 8);
                level.playSound(x + 0.5, y + 0.5, z + 0.5, "tile.piston.out", 0.5F, level.random.nextFloat() * 0.25F + 0.6F);
            }
        } else if (b0 == 1) {
            TileEntity te = level.getTileEntity(x + Facing.STEP_X[facing], y + Facing.STEP_Y[facing], z + Facing.STEP_Z[facing]);
            if (te != null && te instanceof PistonPieceEntity) {
                ((PistonPieceEntity)te).finishMove();
            }

            level.setTileAndDataNoUpdate(x, y, z, Tile.pistonPiece.id, facing);
            level.setTileEntity(x, y, z, PistonPieceTile.newTileEntity(this.id, facing, facing, false, true));
            if (this.sticky) {
                int xx = x + Facing.STEP_X[facing] * 2;
                int yy = y + Facing.STEP_Y[facing] * 2;
                int zz = z + Facing.STEP_Z[facing] * 2;
                int tile = level.getTile(xx, yy, zz);
                int data = level.getData(xx, yy, zz);
                boolean pulled = false;
                if (tile == Tile.pistonPiece.id) {
                    TileEntity te2 = level.getTileEntity(xx, yy, zz);
                    if (te2 != null && te2 instanceof PistonPieceEntity) {
                        PistonPieceEntity pistonPieceEntity = (PistonPieceEntity)te2;
                        if (pistonPieceEntity.getFacing() == facing && pistonPieceEntity.isExtending()) {
                            pistonPieceEntity.finishMove();
                            tile = pistonPieceEntity.getBlockId();
                            data = pistonPieceEntity.getData();
                            pulled = true;
                        }
                    }
                }

                if (pulled
                    || tile <= 0
                    || !isPushableTile(tile, level, xx, yy, zz, false)
                    || Tile.tiles[tile].getPistonReaction() != 0 && tile != Tile.pistonBase.id && tile != Tile.pistonStickyBase.id) {
                    if (!pulled) {
                        this.moving = false;
                        level.setTile(x + Facing.STEP_X[facing], y + Facing.STEP_Y[facing], z + Facing.STEP_Z[facing], 0);
                        this.moving = true;
                    }
                } else {
                    this.moving = false;
                    level.setTile(xx, yy, zz, 0);
                    this.moving = true;
                    x += Facing.STEP_X[facing];
                    y += Facing.STEP_Y[facing];
                    z += Facing.STEP_Z[facing];
                    level.setTileAndDataNoUpdate(x, y, z, Tile.pistonPiece.id, data);
                    level.setTileEntity(x, y, z, PistonPieceTile.newTileEntity(tile, data, facing, false, false));
                }
            } else {
                this.moving = false;
                level.setTile(x + Facing.STEP_X[facing], y + Facing.STEP_Y[facing], z + Facing.STEP_Z[facing], 0);
                this.moving = true;
            }

            level.playSound(x + 0.5, y + 0.5, z + 0.5, "tile.piston.in", 0.5F, level.random.nextFloat() * 0.15F + 0.6F);
        }

        this.moving = false;
    }

    public void updateShape(LevelSource level, int x, int y, int z) {
        int data = level.getData(x, y, z);
        if (isArmOut(data)) {
            switch (getFacingFromData(data)) {
                case 0:
                    this.setShape(0.0F, 0.25F, 0.0F, 1.0F, 1.0F, 1.0F);
                    break;
                case 1:
                    this.setShape(0.0F, 0.0F, 0.0F, 1.0F, 0.75F, 1.0F);
                    break;
                case 2:
                    this.setShape(0.0F, 0.0F, 0.25F, 1.0F, 1.0F, 1.0F);
                    break;
                case 3:
                    this.setShape(0.0F, 0.0F, 0.0F, 1.0F, 1.0F, 0.75F);
                    break;
                case 4:
                    this.setShape(0.25F, 0.0F, 0.0F, 1.0F, 1.0F, 1.0F);
                    break;
                case 5:
                    this.setShape(0.0F, 0.0F, 0.0F, 0.75F, 1.0F, 1.0F);
            }
        } else {
            this.setShape(0.0F, 0.0F, 0.0F, 1.0F, 1.0F, 1.0F);
        }
    }

    public void updateDefaultShape() {
        this.setShape(0.0F, 0.0F, 0.0F, 1.0F, 1.0F, 1.0F);
    }

    public void addAABBs(Level level, int x, int y, int z, AABB box, ArrayList<AABB> boxes) {
        this.setShape(0.0F, 0.0F, 0.0F, 1.0F, 1.0F, 1.0F);
        super.addAABBs(level, x, y, z, box, boxes);
    }

    public boolean isCubeShaped() {
        return false;
    }

    public static int getFacingFromData(int data) {
        return data & 7;
    }

    public static boolean isArmOut(int data) {
        return (data & 8) != 0;
    }

    private static int getFacingFor(Level level, int x, int y, int z, Player player) {
        if (Mth.abs((float)player.x - x) < 2.0F && Mth.abs((float)player.z - z) < 2.0F) {
            double yHead = player.y + 1.82 - player.heightOffset;
            if (yHead - y > 2.0) {
                return 1;
            }

            if (y - yHead > 0.0) {
                return 0;
            }
        }

        int dir = Mth.floor(player.yRot * 4.0F / 360.0F + 0.5) & 3;
        if (dir == 0) {
            return 2;
        } else if (dir == 1) {
            return 5;
        } else if (dir == 2) {
            return 3;
        } else {
            return dir == 3 ? 4 : 0;
        }
    }

    private static boolean isPushableTile(int t, Level level, int x, int y, int z, boolean mayBreak) {
        if (t == Tile.obsidian.id) {
            return false;
        }

        if (t != Tile.pistonBase.id && t != Tile.pistonStickyBase.id) {
            if (Tile.tiles[t].getDestroySpeed() == -1.0F) {
                return false;
            }

            if (Tile.tiles[t].getPistonReaction() == 2) {
                return false;
            }

            if (!mayBreak && Tile.tiles[t].getPistonReaction() == 1) {
                return false;
            }
        } else if (isArmOut(level.getData(x, y, z))) {
            return false;
        }

        TileEntity te = level.getTileEntity(x, y, z);
        return te == null;
    }

    private static boolean canPushLine(Level level, int x, int y, int z, int facing) {
        int xx = x + Facing.STEP_X[facing];
        int yy = y + Facing.STEP_Y[facing];
        int zz = z + Facing.STEP_Z[facing];

        for (int i = 0; i < 13; i++) {
            if (yy <= 0 || yy >= 127) {
                return false;
            }

            int t = level.getTile(xx, yy, zz);
            if (t != 0) {
                if (!isPushableTile(t, level, xx, yy, zz, true)) {
                    return false;
                }

                if (Tile.tiles[t].getPistonReaction() != 1) {
                    if (i == 12) {
                        return false;
                    }

                    xx += Facing.STEP_X[facing];
                    yy += Facing.STEP_Y[facing];
                    zz += Facing.STEP_Z[facing];
                    continue;
                }
            }
            break;
        }

        return true;
    }

    private boolean pushLine(Level level, int x, int y, int z, int facing) {
        int xx = x + Facing.STEP_X[facing];
        int yy = y + Facing.STEP_Y[facing];
        int zz = z + Facing.STEP_Z[facing];
        int count = 0;

        while (count < 13) {
            if (yy <= 0 || yy >= 127) {
                return false;
            }

            int t = level.getTile(xx, yy, zz);
            if (t == 0) {
                break;
            }

            if (!isPushableTile(t, level, xx, yy, zz, true)) {
                return false;
            }

            if (Tile.tiles[t].getPistonReaction() != 1) {
                if (count == 12) {
                    return false;
                }

                xx += Facing.STEP_X[facing];
                yy += Facing.STEP_Y[facing];
                zz += Facing.STEP_Z[facing];
                count++;
            } else {
                Tile.tiles[t].spawnResources(level, xx, yy, zz, level.getData(xx, yy, zz));
                level.setTile(xx, yy, zz, 0);
                break;
            }
        }

        while (xx != x || yy != y || zz != z) {
            count = xx - Facing.STEP_X[facing];
            int yo = yy - Facing.STEP_Y[facing];
            int zo = zz - Facing.STEP_Z[facing];
            int blockId = level.getTile(count, yo, zo);
            int data = level.getData(count, yo, zo);
            if (blockId == this.id && count == x && yo == y && zo == z) {
                level.setTileAndDataNoUpdate(xx, yy, zz, Tile.pistonPiece.id, facing | (this.sticky ? 8 : 0));
                level.setTileEntity(xx, yy, zz, PistonPieceTile.newTileEntity(Tile.pistonArm.id, facing | (this.sticky ? 8 : 0), facing, true, false));
            } else {
                level.setTileAndDataNoUpdate(xx, yy, zz, Tile.pistonPiece.id, data);
                level.setTileEntity(xx, yy, zz, PistonPieceTile.newTileEntity(blockId, data, facing, true, false));
            }

            xx = count;
            yy = yo;
            zz = zo;
        }

        return true;
    }
}
