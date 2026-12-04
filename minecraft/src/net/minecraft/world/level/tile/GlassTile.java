package net.minecraft.world.level.tile;

import java.util.Random;
import net.minecraft.world.level.material.Material;

public class GlassTile extends HalfTransparentTile {
    public GlassTile(int id, Material material, boolean allowSame) {
        super(id, material, allowSame);
    }

    public int getResourceCount(Random random) {
        return 0;
    }

    public int getRenderLayer() {
        return 0;
    }
}
