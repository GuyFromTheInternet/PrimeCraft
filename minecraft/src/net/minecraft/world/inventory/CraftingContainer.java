package net.minecraft.world.inventory;

import net.minecraft.world.Container;
import net.minecraft.world.entity.player.Player;
import net.minecraft.world.item.ItemInstance;

public class CraftingContainer implements Container {
    private ItemInstance[] items;
    private int width;
    private AbstractContainerMenu menu;

    public CraftingContainer(AbstractContainerMenu menu, int w, int h) {
        int size = w * h;
        this.items = new ItemInstance[size];
        this.menu = menu;
        this.width = w;
    }

    public int getContainerSize() {
        return this.items.length;
    }

    public ItemInstance getItem(int slot) {
        return slot >= this.getContainerSize() ? null : this.items[slot];
    }

    public ItemInstance getItem(int x, int y) {
        if (x >= 0 && x < this.width) {
            int pos = x + y * this.width;
            return this.getItem(pos);
        } else {
            return null;
        }
    }

    public String getName() {
        return "Crafting";
    }

    public ItemInstance removeItem(int slot, int count) {
        if (this.items[slot] != null) {
            if (this.items[slot].count <= count) {
                ItemInstance item = this.items[slot];
                this.items[slot] = null;
                this.menu.slotsChanged(this);
                return item;
            }

            ItemInstance i = this.items[slot].remove(count);
            if (this.items[slot].count == 0) {
                this.items[slot] = null;
            }

            this.menu.slotsChanged(this);
            return i;
        } else {
            return null;
        }
    }

    public void setItem(int slot, ItemInstance item) {
        this.items[slot] = item;
        this.menu.slotsChanged(this);
    }

    public int getMaxStackSize() {
        return 64;
    }

    public void setChanged() {
    }

    public boolean stillValid(Player player) {
        return true;
    }
}
