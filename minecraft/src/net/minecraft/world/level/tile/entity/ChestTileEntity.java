package net.minecraft.world.level.tile.entity;

import com.mojang.nbt.CompoundTag;
import com.mojang.nbt.ListTag;
import net.minecraft.world.Container;
import net.minecraft.world.entity.player.Player;
import net.minecraft.world.item.ItemInstance;

public class ChestTileEntity extends TileEntity implements Container {
    private ItemInstance[] items = new ItemInstance[36];

    public int getContainerSize() {
        return 27;
    }

    public ItemInstance getItem(int slot) {
        return this.items[slot];
    }

    public ItemInstance removeItem(int slot, int count) {
        if (this.items[slot] != null) {
            if (this.items[slot].count <= count) {
                ItemInstance item = this.items[slot];
                this.items[slot] = null;
                this.setChanged();
                return item;
            }

            ItemInstance i = this.items[slot].remove(count);
            if (this.items[slot].count == 0) {
                this.items[slot] = null;
            }

            this.setChanged();
            return i;
        } else {
            return null;
        }
    }

    public void setItem(int slot, ItemInstance item) {
        this.items[slot] = item;
        if (item != null && item.count > this.getMaxStackSize()) {
            item.count = this.getMaxStackSize();
        }

        this.setChanged();
    }

    public String getName() {
        return "Chest";
    }

    public void load(CompoundTag base) {
        super.load(base);
        ListTag inventoryList = base.getList("Items");
        this.items = new ItemInstance[this.getContainerSize()];

        for (int i = 0; i < inventoryList.size(); i++) {
            CompoundTag tag = (CompoundTag)inventoryList.get(i);
            int slot = tag.getByte("Slot") & 255;
            if (slot >= 0 && slot < this.items.length) {
                this.items[slot] = new ItemInstance(tag);
            }
        }
    }

    public void save(CompoundTag base) {
        super.save(base);
        ListTag listTag = new ListTag();

        for (int i = 0; i < this.items.length; i++) {
            if (this.items[i] != null) {
                CompoundTag tag = new CompoundTag();
                tag.putByte("Slot", (byte)i);
                this.items[i].save(tag);
                listTag.add(tag);
            }
        }

        base.put("Items", listTag);
    }

    public int getMaxStackSize() {
        return 64;
    }

    public boolean stillValid(Player player) {
        return this.level.getTileEntity(this.x, this.y, this.z) != this ? false : !(player.distanceToSqr(this.x + 0.5, this.y + 0.5, this.z + 0.5) > 64.0);
    }
}
