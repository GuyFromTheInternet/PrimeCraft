package net.minecraft.world.level.tile.entity;

import com.mojang.nbt.CompoundTag;
import net.minecraft.world.level.Level;
import net.minecraft.world.level.material.Material;

public class MusicTileEntity extends TileEntity {
    public byte note = 0;
    public boolean on = false;

    public void save(CompoundTag tag) {
        super.save(tag);
        tag.putByte("note", this.note);
    }

    public void load(CompoundTag tag) {
        super.load(tag);
        this.note = tag.getByte("note");
        if (this.note < 0) {
            this.note = 0;
        }

        if (this.note > 24) {
            this.note = 24;
        }
    }

    public void tune() {
        this.note = (byte)((this.note + 1) % 25);
        this.setChanged();
    }

    public void playNote(Level level, int x, int y, int z) {
        if (level.getMaterial(x, y + 1, z) == Material.air) {
            Material m = level.getMaterial(x, y - 1, z);
            byte b0 = 0;
            if (m == Material.stone) {
                b0 = 1;
            }

            if (m == Material.sand) {
                b0 = 2;
            }

            if (m == Material.glass) {
                b0 = 3;
            }

            if (m == Material.wood) {
                b0 = 4;
            }

            level.tileEvent(x, y, z, b0, this.note);
        }
    }
}
