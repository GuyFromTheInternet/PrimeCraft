package net.minecraft.world.level.tile.entity;

import com.mojang.nbt.CompoundTag;
import java.util.ArrayList;
import java.util.List;
import net.minecraft.Facing;
import net.minecraft.world.entity.Entity;
import net.minecraft.world.level.tile.Tile;
import net.minecraft.world.phys.AABB;

public class PistonPieceEntity extends TileEntity {
    private int blockId;
    private int blockData;
    private int facing;
    private boolean extending;
    private boolean isBase;
    private float nextProgress;
    private float progress;
    private static List<Entity> movedEntities = new ArrayList<>();

    public PistonPieceEntity() {
    }

    public PistonPieceEntity(int blockId, int blockData, int facing, boolean extending, boolean isBase) {
        this.blockId = blockId;
        this.blockData = blockData;
        this.facing = facing;
        this.extending = extending;
        this.isBase = isBase;
    }

    public int getBlockId() {
        return this.blockId;
    }

    public int getData() {
        return this.blockData;
    }

    public boolean isExtending() {
        return this.extending;
    }

    public int getFacing() {
        return this.facing;
    }

    public boolean isBase() {
        return this.isBase;
    }

    public float getProgress(float a) {
        if (a > 1.0F) {
            a = 1.0F;
        }

        return this.progress + (this.nextProgress - this.progress) * a;
    }

    public float getXOffset(float a) {
        return this.extending ? (this.getProgress(a) - 1.0F) * Facing.STEP_X[this.facing] : (1.0F - this.getProgress(a)) * Facing.STEP_X[this.facing];
    }

    public float getYOffset(float a) {
        return this.extending ? (this.getProgress(a) - 1.0F) * Facing.STEP_Y[this.facing] : (1.0F - this.getProgress(a)) * Facing.STEP_Y[this.facing];
    }

    public float getZOffset(float a) {
        return this.extending ? (this.getProgress(a) - 1.0F) * Facing.STEP_Z[this.facing] : (1.0F - this.getProgress(a)) * Facing.STEP_Z[this.facing];
    }

    private void moveEntities(float progress, float amount) {
        if (!this.extending) {
            progress--;
        } else {
            progress = 1.0F - progress;
        }

        AABB bb = Tile.pistonPiece.getAABB(this.level, this.x, this.y, this.z, this.blockId, progress, this.facing);
        if (bb != null) {
            List entities = this.level.getEntities(null, bb);
            if (!entities.isEmpty()) {
                movedEntities.addAll(entities);

                for (Entity e : movedEntities) {
                    e.move(amount * Facing.STEP_X[this.facing], amount * Facing.STEP_Y[this.facing], amount * Facing.STEP_Z[this.facing]);
                }

                movedEntities.clear();
            }
        }
    }

    public void finishMove() {
        if (this.progress < 1.0F) {
            this.progress = this.nextProgress = 1.0F;
            this.level.removeTileEntity(this.x, this.y, this.z);
            this.setRemoved();
            if (this.level.getTile(this.x, this.y, this.z) == Tile.pistonPiece.id) {
                this.level.setTileAndData(this.x, this.y, this.z, this.blockId, this.blockData);
            }
        }
    }

    public void tick() {
        this.progress = this.nextProgress;
        if (this.progress >= 1.0F) {
            this.moveEntities(1.0F, 0.25F);
            this.level.removeTileEntity(this.x, this.y, this.z);
            this.setRemoved();
            if (this.level.getTile(this.x, this.y, this.z) == Tile.pistonPiece.id) {
                this.level.setTileAndData(this.x, this.y, this.z, this.blockId, this.blockData);
            }
        } else {
            this.nextProgress += 0.5F;
            if (this.nextProgress >= 1.0F) {
                this.nextProgress = 1.0F;
            }

            if (this.extending) {
                this.moveEntities(this.nextProgress, this.nextProgress - this.progress + 0.0625F);
            }
        }
    }

    public void load(CompoundTag tag) {
        super.load(tag);
        this.blockId = tag.getInt("blockId");
        this.blockData = tag.getInt("blockData");
        this.facing = tag.getInt("facing");
        this.progress = this.nextProgress = tag.getFloat("progress");
        this.extending = tag.getBoolean("extending");
    }

    public void save(CompoundTag tag) {
        super.save(tag);
        tag.putInt("blockId", this.blockId);
        tag.putInt("blockData", this.blockData);
        tag.putInt("facing", this.facing);
        tag.putFloat("progress", this.progress);
        tag.putBoolean("extending", this.extending);
    }
}
