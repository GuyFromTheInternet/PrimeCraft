package net.minecraft.world.item;

import net.minecraft.world.entity.player.Player;
import net.minecraft.world.level.Level;

public class FoodItem extends Item {
    private int nutrition;
    private boolean isMeat;

    public FoodItem(int id, int nutrition, boolean isMeat) {
        super(id);
        this.nutrition = nutrition;
        this.isMeat = isMeat;
        this.maxStackSize = 1;
    }

    public ItemInstance use(ItemInstance instance, Level level, Player player) {
        instance.count--;
        player.heal(this.nutrition);
        return instance;
    }

    public int getNutrition() {
        return this.nutrition;
    }

    public boolean isMeat() {
        return this.isMeat;
    }
}
