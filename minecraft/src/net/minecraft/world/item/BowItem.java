package net.minecraft.world.item;

import net.minecraft.world.entity.player.Player;
import net.minecraft.world.entity.projectile.Arrow;
import net.minecraft.world.level.Level;

public class BowItem extends Item {
    public BowItem(int id) {
        super(id);
        this.maxStackSize = 1;
    }

    public ItemInstance use(ItemInstance instance, Level level, Player player) {
        if (player.inventory.removeResource(Item.arrow.id)) {
            level.playSound(player, "random.bow", 1.0F, 1.0F / (random.nextFloat() * 0.4F + 0.8F));
            if (!level.isOnline) {
                level.addEntity(new Arrow(level, player));
            }
        }

        return instance;
    }
}
