package net.minecraft.world.inventory;

import net.minecraft.client.renderer.texture.Icon;
import net.minecraft.world.Container;
import net.minecraft.world.item.ItemInstance;

public class Slot {
    private final int slot;
    private final Container container;
    public int index;
    public int x;
    public int y;

    public Slot(Container container, int slot, int x, int y) {
        this.container = container;
        this.slot = slot;
        this.x = x;
        this.y = y;
    }

    public void onTake(ItemInstance carried) {
        this.setChanged();
    }

    public boolean mayPlace(ItemInstance item) {
        return true;
    }

    public ItemInstance getItem() {
        return this.container.getItem(this.slot);
    }

    public boolean hasItem() {
        return this.getItem() != null;
    }

    public void set(ItemInstance item) {
        this.container.setItem(this.slot, item);
        this.setChanged();
    }

    public void setChanged() {
        this.container.setChanged();
    }

    public int getMaxStackSize() {
        return this.container.getMaxStackSize();
    }

    /** An item-atlas icon drawn in the slot while it is empty, or null for none. */
    public Icon getNoItemIcon() {
        return null;
    }

    public ItemInstance remove(int i) {
        return this.container.removeItem(this.slot, i);
    }
}
