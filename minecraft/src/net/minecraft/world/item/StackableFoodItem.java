package net.minecraft.world.item;

public class StackableFoodItem extends FoodItem {
    public StackableFoodItem(int id, int nutrition, boolean isMeat, int maxStackSize) {
        super(id, nutrition, isMeat);
        this.maxStackSize = maxStackSize;
    }
}
