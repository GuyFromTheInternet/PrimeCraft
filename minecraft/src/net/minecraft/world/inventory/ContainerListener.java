package net.minecraft.world.inventory;

import net.minecraft.world.item.ItemInstance;

public interface ContainerListener {
    void slotChanged(AbstractContainerMenu menu, int slotIndex, ItemInstance item);

    void setContainerData(AbstractContainerMenu menu, int id, int value);
}
