package net.minecraft.world.level.tile.entity;

import com.mojang.nbt.CompoundTag;

public class RecordPlayerTileEntity extends TileEntity {
    public int record;

    public void load(CompoundTag tag) {
        super.load(tag);
        this.record = tag.getInt("Record");
    }

    public void save(CompoundTag tag) {
        super.save(tag);
        if (this.record > 0) {
            tag.putInt("Record", this.record);
        }
    }
}
