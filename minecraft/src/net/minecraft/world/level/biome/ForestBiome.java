package net.minecraft.world.level.biome;

import java.util.Random;
import net.minecraft.world.entity.animal.Wolf;
import net.minecraft.world.level.levelgen.feature.BasicTree;
import net.minecraft.world.level.levelgen.feature.BirchFeature;
import net.minecraft.world.level.levelgen.feature.Feature;
import net.minecraft.world.level.levelgen.feature.TreeFeature;

public class ForestBiome extends Biome {
    public ForestBiome() {
        this.friendlies.add(new Biome.MobSpawnerData(Wolf.class, 2));
    }

    public Feature getTreeFeature(Random random) {
        if (random.nextInt(5) == 0) {
            return new BirchFeature();
        } else {
            return random.nextInt(3) == 0 ? new BasicTree() : new TreeFeature();
        }
    }
}
