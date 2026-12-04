package net.minecraft.world.level.biome;

import java.util.Random;
import net.minecraft.world.entity.animal.Wolf;
import net.minecraft.world.level.levelgen.feature.Feature;
import net.minecraft.world.level.levelgen.feature.PineFeature;
import net.minecraft.world.level.levelgen.feature.SpruceFeature;

public class TaigaBiome extends Biome {
    public TaigaBiome() {
        this.friendlies.add(new Biome.MobSpawnerData(Wolf.class, 2));
    }

    public Feature getTreeFeature(Random random) {
        return random.nextInt(3) == 0 ? new PineFeature() : new SpruceFeature();
    }
}
