package net.minecraft.world.item;

import net.minecraft.world.entity.Mob;
import net.minecraft.world.entity.animal.Pig;

public class SaddleItem extends Item {
    public SaddleItem(int id) {
        super(id);
        this.maxStackSize = 1;
    }

    public void interactEnemy(ItemInstance itemInstance, Mob mob) {
        if (mob instanceof Pig) {
            Pig sheep = (Pig)mob;
            if (!sheep.hasSaddle()) {
                sheep.setSaddle(true);
                itemInstance.count--;
            }
        }
    }

    public boolean hurtEnemy(ItemInstance itemInstance, Mob mob, Mob attacker) {
        this.interactEnemy(itemInstance, mob);
        return true;
    }
}
