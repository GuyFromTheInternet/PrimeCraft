package net.minecraft.world.level.tile;

import net.minecraft.world.level.material.Material;

/**
 * Scaffold boards: weathered planks laid flat at the height of a scaffold ledger, so that where they meet the tubes they
 * rest on them. Thin enough to let light through; they can be walked on.
 */
public class DeckTile extends Tile {
    /** The underside of the boards: the top of a ledger tube. */
    public static final float BOTTOM = 0.5625F;
    public static final float TOP = 0.6875F;

    public DeckTile(int id) {
        super(id, Material.wood);
        this.setShape(0.0F, BOTTOM, 0.0F, 1.0F, TOP, 1.0F);
    }

    public boolean isSolidRender() {
        return false;
    }

    public boolean isCubeShaped() {
        return false;
    }
}
