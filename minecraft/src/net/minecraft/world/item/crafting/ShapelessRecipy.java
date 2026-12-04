package net.minecraft.world.item.crafting;

import java.util.ArrayList;
import java.util.List;
import net.minecraft.world.inventory.CraftingContainer;
import net.minecraft.world.item.ItemInstance;

public class ShapelessRecipy implements Recipy {
    private final ItemInstance result;
    private final List<ItemInstance> ingredients;

    public ShapelessRecipy(ItemInstance result, List<ItemInstance> ingredients) {
        this.result = result;
        this.ingredients = ingredients;
    }

    public ItemInstance getResult() {
        return this.result;
    }

    public boolean matches(CraftingContainer craftSlots) {
        ArrayList<ItemInstance> tempList = new ArrayList<>(this.ingredients);

        for (int y = 0; y < 3; y++) {
            for (int x = 0; x < 3; x++) {
                ItemInstance item = craftSlots.getItem(x, y);
                if (item != null) {
                    boolean found = false;

                    for (ItemInstance ingredient : tempList) {
                        if (item.id == ingredient.id && (ingredient.getAuxValue() == -1 || item.getAuxValue() == ingredient.getAuxValue())) {
                            found = true;
                            tempList.remove(ingredient);
                            break;
                        }
                    }

                    if (!found) {
                        return false;
                    }
                }
            }
        }

        return tempList.isEmpty();
    }

    public ItemInstance assemble(CraftingContainer craftingContainer) {
        return this.result.copy();
    }

    public int size() {
        return this.ingredients.size();
    }
}
