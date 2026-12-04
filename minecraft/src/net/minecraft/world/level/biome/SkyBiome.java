package net.minecraft.world.level.biome;

import net.minecraft.world.entity.animal.Chicken;

public class SkyBiome extends Biome {
    public SkyBiome() {
        this.enemies.clear();
        this.friendlies.clear();
        this.waterFriendlies.clear();
        this.friendlies.add(new Biome.MobSpawnerData(Chicken.class, 10));
    }

    public int getSkyColor(float temp) {
        return 12632319;
    }
}
