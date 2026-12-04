package net.minecraft.world.level.tile;

import java.util.Random;
import net.minecraft.Facing;
import net.minecraft.world.entity.player.Player;
import net.minecraft.world.level.Level;
import net.minecraft.world.level.LevelSource;
import net.minecraft.world.level.material.Material;
import net.minecraft.world.level.tile.entity.PistonPieceEntity;
import net.minecraft.world.level.tile.entity.TileEntity;
import net.minecraft.world.phys.AABB;

public class PistonPieceTile extends EntityTile {
    public PistonPieceTile(int id) {
        super(id, Material.piston);
        this.setDestroyTime(-1.0F);
    }

    protected TileEntity newTileEntity() {
        return null;
    }

    public void onPlace(Level level, int x, int y, int z) {
    }

    public void onRemove(Level level, int x, int y, int z) {
        TileEntity te = level.getTileEntity(x, y, z);
        if (te != null && te instanceof PistonPieceEntity) {
            ((PistonPieceEntity)te).finishMove();
        } else {
            super.onRemove(level, x, y, z);
        }
    }

    public boolean mayPlace(Level level, int x, int y, int z) {
        return false;
    }

    public boolean mayPlace(Level level, int x, int y, int z, int face) {
        return false;
    }

    public int getRenderShape() {
        return -1;
    }

    public boolean isSolidRender() {
        return false;
    }

    public boolean isCubeShaped() {
        return false;
    }

    public boolean use(Level level, int x, int y, int z, Player player) {
        if (!level.isOnline && level.getTileEntity(x, y, z) == null) {
            level.setTile(x, y, z, 0);
            return true;
        } else {
            return false;
        }
    }

    public int getResource(int data, Random random) {
        return 0;
    }

    public void spawnResources(Level level, int x, int y, int z, int data, float odds) {
        if (!level.isOnline) {
            PistonPieceEntity piece = this.getPieceEntity(level, x, y, z);
            if (piece != null) {
                Tile.tiles[piece.getBlockId()].spawnResources(level, x, y, z, piece.getData());
            }
        }
    }

    public void neighborChanged(Level level, int x, int y, int z, int type) {
        if (!level.isOnline && level.getTileEntity(x, y, z) == null) {
        }
    }

    public static TileEntity newTileEntity(int blockId, int blockData, int facing, boolean extending, boolean isBase) {
        return new PistonPieceEntity(blockId, blockData, facing, extending, isBase);
    }

    public AABB getAABB(Level level, int x, int y, int z) {
        PistonPieceEntity piece = this.getPieceEntity(level, x, y, z);
        if (piece == null) {
            return null;
        }

        float progress = piece.getProgress(0.0F);
        if (piece.isExtending()) {
            progress = 1.0F - progress;
        }

        return this.getAABB(level, x, y, z, piece.getBlockId(), progress, piece.getFacing());
    }

    public void updateShape(LevelSource level, int x, int y, int z) {
        PistonPieceEntity piece = this.getPieceEntity(level, x, y, z);
        if (piece != null) {
            Tile tile = Tile.tiles[piece.getBlockId()];
            if (tile == null || tile == this) {
                return;
            }

            tile.updateShape(level, x, y, z);
            float progress = piece.getProgress(0.0F);
            if (piece.isExtending()) {
                progress = 1.0F - progress;
            }

            int facing = piece.getFacing();
            this.xx0 = tile.xx0 - Facing.STEP_X[facing] * progress;
            this.yy0 = tile.yy0 - Facing.STEP_Y[facing] * progress;
            this.zz0 = tile.zz0 - Facing.STEP_Z[facing] * progress;
            this.xx1 = tile.xx1 - Facing.STEP_X[facing] * progress;
            this.yy1 = tile.yy1 - Facing.STEP_Y[facing] * progress;
            this.zz1 = tile.zz1 - Facing.STEP_Z[facing] * progress;
        }
    }

    public AABB getAABB(Level level, int x, int y, int z, int t, float progress, int facing) {
        if (t != 0 && t != this.id) {
            AABB aabb = Tile.tiles[t].getAABB(level, x, y, z);
            if (aabb == null) {
                return null;
            }

            aabb.x0 = aabb.x0 - Facing.STEP_X[facing] * progress;
            aabb.x1 = aabb.x1 - Facing.STEP_X[facing] * progress;
            aabb.y0 = aabb.y0 - Facing.STEP_Y[facing] * progress;
            aabb.y1 = aabb.y1 - Facing.STEP_Y[facing] * progress;
            aabb.z0 = aabb.z0 - Facing.STEP_Z[facing] * progress;
            aabb.z1 = aabb.z1 - Facing.STEP_Z[facing] * progress;
            return aabb;
        } else {
            return null;
        }
    }

    private PistonPieceEntity getPieceEntity(LevelSource level, int x, int y, int z) {
        TileEntity te = level.getTileEntity(x, y, z);
        return te != null && te instanceof PistonPieceEntity ? (PistonPieceEntity)te : null;
    }
}
