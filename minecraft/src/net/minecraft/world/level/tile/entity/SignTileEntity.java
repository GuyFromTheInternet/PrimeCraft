package net.minecraft.world.level.tile.entity;

import com.mojang.nbt.CompoundTag;

public class SignTileEntity extends TileEntity {
    public String[] messages = new String[]{"", "", "", ""};
    public int selectedLine = -1;
    private boolean editable = true;

    public void save(CompoundTag tag) {
        super.save(tag);
        tag.putString("Text1", this.messages[0]);
        tag.putString("Text2", this.messages[1]);
        tag.putString("Text3", this.messages[2]);
        tag.putString("Text4", this.messages[3]);
    }

    public void load(CompoundTag tag) {
        this.editable = false;
        super.load(tag);

        for (int i = 0; i < 4; i++) {
            this.messages[i] = tag.getString("Text" + (i + 1));
            if (this.messages[i].length() > 15) {
                this.messages[i] = this.messages[i].substring(0, 15);
            }
        }
    }
}
