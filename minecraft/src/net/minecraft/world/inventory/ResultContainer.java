package net.minecraft.world.inventory;

import net.minecraft.world.Container;
import net.minecraft.world.entity.player.Player;
import net.minecraft.world.item.ItemInstance;

public class ResultContainer implements Container {
    private ItemInstance[] items = new ItemInstance[1];

    public int getContainerSize() {
        return 1;
    }

    public ItemInstance getItem(int slot) {
        return this.items[slot];
    }

    public String getName() {
        return "Result";
    }

    public ItemInstance removeItem(int slot, int count) {
        if (this.items[slot] != null) {
            ItemInstance item = this.items[slot];
            this.items[slot] = null;
            return item;
        } else {
            return null;
        }
    }

    public void setItem(int slot, ItemInstance item) {
        this.items[slot] = item;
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
