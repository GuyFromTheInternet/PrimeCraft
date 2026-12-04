package net.minecraft.world.item;

import net.minecraft.world.entity.player.Player;
import net.minecraft.world.level.Level;

public class BowlFoodItem extends FoodItem {
    public BowlFoodItem(int id, int nutrition) {
        super(id, nutrition, false);
    }

    public ItemInstance use(ItemInstance instance, Level level, Player player) {
        super.use(instance, level, player);
        return new ItemInstance(Item.bowl);
    }
}
