package net.minecraft.world.level.tile;

import java.util.Random;
import net.minecraft.world.level.material.Material;

/** A PVC window light: a dark frame round tinted glass, drawn in the translucent pass. Breaks like glass. */
public class WindowTile extends HalfTransparentTile {
    public WindowTile(int id) {
        super(id, Material.glass, false);
    }

    public int getResourceCount(Random random) {
        return 0;
    }

    public int getRenderLayer() {
        return 1;
    }
}
