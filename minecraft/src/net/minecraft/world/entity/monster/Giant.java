package net.minecraft.world.entity.monster;

import net.minecraft.world.level.Level;

public class Giant extends Monster {
    public Giant(Level level) {
        super(level);
        this.textureName = "/mob/zombie.png";
        this.runSpeed = 0.5F;
        this.attackDamage = 50;
        this.health *= 10;
        this.heightOffset *= 6.0F;
        this.setSize(this.bbWidth * 6.0F, this.bbHeight * 6.0F);
    }

    protected float getWalkTargetValue(int x, int y, int z) {
        return this.level.getBrightness(x, y, z) - 0.5F;
    }
}
