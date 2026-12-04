package net.minecraft.world.inventory;

import net.minecraft.world.Container;
import net.minecraft.world.entity.player.Player;
import net.minecraft.world.item.ItemInstance;

public class ContainerMenu extends AbstractContainerMenu {
    private Container container;
    private int containerRows;

    public ContainerMenu(Container inventory, Container container) {
        this.container = container;
        this.containerRows = container.getContainerSize() / 9;
        int yo = (this.containerRows - 4) * 18;

        for (int i = 0; i < this.containerRows; i++) {
            for (int j = 0; j < 9; j++) {
                this.addSlot(new Slot(container, j + i * 9, 8 + j * 18, 18 + i * 18));
            }
        }

        for (int i = 0; i < 3; i++) {
            for (int j = 0; j < 9; j++) {
                this.addSlot(new Slot(inventory, j + i * 9 + 9, 8 + j * 18, 103 + i * 18 + yo));
            }
        }

        for (int slot = 0; slot < 9; slot++) {
            this.addSlot(new Slot(inventory, slot, 8 + slot * 18, 161 + yo));
        }
    }

    public boolean stillValid(Player player) {
        return this.container.stillValid(player);
    }

    public ItemInstance shiftClicked(int slotIndex) {
        ItemInstance copy = null;
        Slot slot = this.slots.get(slotIndex);
        if (slot != null && slot.hasItem()) {
            ItemInstance item = slot.getItem();
            copy = item.copy();
            if (slotIndex < this.containerRows * 9) {
                this.moveItemTo(item, this.containerRows * 9, this.slots.size(), true);
            } else {
                this.moveItemTo(item, 0, this.containerRows * 9, false);
            }

            if (item.count == 0) {
                slot.set(null);
            } else {
                slot.setChanged();
            }
        }

        return copy;
    }
}
