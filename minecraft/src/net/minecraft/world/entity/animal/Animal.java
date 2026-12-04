package net.minecraft.world.entity.animal;

import com.mojang.nbt.CompoundTag;
import net.minecraft.world.entity.PathfinderMob;
import net.minecraft.world.level.Level;
import net.minecraft.world.level.tile.Tile;
import util.Mth;

public abstract class Animal extends PathfinderMob {
    public Animal(Level level) {
        super(level);
    }

    protected float getWalkTargetValue(int x, int y, int z) {
        return this.level.getTile(x, y - 1, z) == Tile.grass.id ? 10.0F : this.level.getBrightness(x, y, z) - 0.5F;
    }

    public void addAdditonalSaveData(CompoundTag entityTag) {
        super.addAdditonalSaveData(entityTag);
    }

    public void readAdditionalSaveData(CompoundTag tag) {
        super.readAdditionalSaveData(tag);
    }

    public boolean canSpawn() {
        int xt = Mth.floor(this.x);
        int yt = Mth.floor(this.bb.y0);
        int zt = Mth.floor(this.z);
        return this.level.getTile(xt, yt - 1, zt) == Tile.grass.id && this.level.getUndarkenedRawBrightness(xt, yt, zt) > 8 && super.canSpawn();
    }

    public int getAmbientSoundInterval() {
        return 120;
    }
}
