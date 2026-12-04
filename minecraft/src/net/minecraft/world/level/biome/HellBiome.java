package net.minecraft.world.level.biome;

import net.minecraft.world.entity.monster.Ghast;
import net.minecraft.world.entity.monster.PigZombie;

public class HellBiome extends Biome {
    public HellBiome() {
        this.enemies.clear();
        this.friendlies.clear();
        this.waterFriendlies.clear();
        this.enemies.add(new Biome.MobSpawnerData(Ghast.class, 10));
        this.enemies.add(new Biome.MobSpawnerData(PigZombie.class, 10));
    }
}
