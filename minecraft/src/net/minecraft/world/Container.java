package net.minecraft.world;

import net.minecraft.world.entity.player.Player;
import net.minecraft.world.item.ItemInstance;

public interface Container {
    int getContainerSize();

    ItemInstance getItem(int slot);

    ItemInstance removeItem(int slot, int i);

    void setItem(int slot, ItemInstance item);

    String getName();

    int getMaxStackSize();

    void setChanged();

    boolean stillValid(Player player);
}
