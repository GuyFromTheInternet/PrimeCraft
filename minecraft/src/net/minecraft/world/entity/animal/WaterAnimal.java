package net.minecraft.world.entity.animal;

import com.mojang.nbt.CompoundTag;
import net.minecraft.world.entity.PathfinderMob;
import net.minecraft.world.level.Level;

public class WaterAnimal extends PathfinderMob {
    public WaterAnimal(Level level) {
        super(level);
    }

    public boolean isWaterMob() {
        return true;
    }

    public void addAdditonalSaveData(CompoundTag entityTag) {
        super.addAdditonalSaveData(entityTag);
    }

    public void readAdditionalSaveData(CompoundTag tag) {
        super.readAdditionalSaveData(tag);
    }

    public boolean canSpawn() {
        return this.level.isUnobstructed(this.bb);
    }

    public int getAmbientSoundInterval() {
        return 120;
    }
}
