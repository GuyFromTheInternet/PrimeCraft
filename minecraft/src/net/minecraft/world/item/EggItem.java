package net.minecraft.world.item;

import net.minecraft.world.entity.player.Player;
import net.minecraft.world.entity.projectile.ThrownEgg;
import net.minecraft.world.level.Level;

public class EggItem extends Item {
    public EggItem(int id) {
        super(id);
        this.maxStackSize = 16;
    }

    public ItemInstance use(ItemInstance instance, Level level, Player player) {
        instance.count--;
        level.playSound(player, "random.bow", 0.5F, 0.4F / (random.nextFloat() * 0.4F + 0.8F));
        if (!level.isOnline) {
            level.addEntity(new ThrownEgg(level, player));
        }

        return instance;
    }
}
