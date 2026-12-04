package net.minecraft.world.level.levelgen.feature;

import java.util.Random;
import net.minecraft.world.level.Level;

public abstract class Feature {
    public abstract boolean place(Level level, Random random, int x, int y, int z);

    public void init(double v1, double v2, double v3) {
    }
}
