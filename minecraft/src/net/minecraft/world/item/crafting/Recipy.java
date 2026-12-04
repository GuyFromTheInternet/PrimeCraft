package net.minecraft.world.item.crafting;

import net.minecraft.world.inventory.CraftingContainer;
import net.minecraft.world.item.ItemInstance;

public interface Recipy {
    boolean matches(CraftingContainer craftSlots);

    ItemInstance assemble(CraftingContainer craftingContainer);

    int size();

    ItemInstance getResult();
}
