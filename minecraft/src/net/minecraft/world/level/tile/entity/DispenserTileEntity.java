package net.minecraft.world.level.tile.entity;

import com.mojang.nbt.CompoundTag;
import com.mojang.nbt.ListTag;
import java.util.Random;
import net.minecraft.world.Container;
import net.minecraft.world.entity.player.Player;
import net.minecraft.world.item.ItemInstance;

public class DispenserTileEntity extends TileEntity implements Container {
    private ItemInstance[] items = new ItemInstance[9];
    private Random random = new Random();

    public int getContainerSize() {
        return 9;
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

    public ItemInstance removeRandomItem() {
        int slot = -1;
        int odds = 1;

        for (int i = 0; i < this.items.length; i++) {
            if (this.items[i] != null && this.random.nextInt(odds++) == 0) {
                slot = i;
            }
        }

        return slot >= 0 ? this.removeItem(slot, 1) : null;
    }

    public void setItem(int slot, ItemInstance item) {
        this.items[slot] = item;
        if (item != null && item.count > this.getMaxStackSize()) {
            item.count = this.getMaxStackSize();
        }

        this.setChanged();
    }

    public String getName() {
        return "Trap";
    }

    public void load(CompoundTag tag) {
        super.load(tag);
        ListTag inventoryList = tag.getList("Items");
        this.items = new ItemInstance[this.getContainerSize()];

        for (int i = 0; i < inventoryList.size(); i++) {
            CompoundTag tag2 = (CompoundTag)inventoryList.get(i);
            int slot = tag2.getByte("Slot") & 255;
            if (slot >= 0 && slot < this.items.length) {
                this.items[slot] = new ItemInstance(tag2);
            }
        }
    }

    public void save(CompoundTag tag) {
        super.save(tag);
        ListTag listTag = new ListTag();

        for (int i = 0; i < this.items.length; i++) {
            if (this.items[i] != null) {
                CompoundTag tag2 = new CompoundTag();
                tag2.putByte("Slot", (byte)i);
                this.items[i].save(tag2);
                listTag.add(tag2);
            }
        }

        tag.put("Items", listTag);
    }

    public int getMaxStackSize() {
        return 64;
    }

    public boolean stillValid(Player player) {
        return this.level.getTileEntity(this.x, this.y, this.z) != this ? false : !(player.distanceToSqr(this.x + 0.5, this.y + 0.5, this.z + 0.5) > 64.0);
    }
}
