package net.minecraft.world;

import java.util.List;
import net.minecraft.world.entity.player.Player;
import net.minecraft.world.item.ItemInstance;

public class SimpleContainer implements Container {
    private String name;
    private int size;
    private ItemInstance[] items;
    private List<ContainerListener> listeners;

    public SimpleContainer(String name, int size) {
        this.name = name;
        this.size = size;
        this.items = new ItemInstance[size];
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

    public int getContainerSize() {
        return this.size;
    }

    public String getName() {
        return this.name;
    }

    public int getMaxStackSize() {
        return 64;
    }

    public void setChanged() {
        if (this.listeners != null) {
            for (int i = 0; i < this.listeners.size(); i++) {
                this.listeners.get(i).containerChanged(this);
            }
        }
    }

    public boolean stillValid(Player player) {
        return true;
    }
}
