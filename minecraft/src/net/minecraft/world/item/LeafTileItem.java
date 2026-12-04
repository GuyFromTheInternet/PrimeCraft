package net.minecraft.world.item;

import net.minecraft.client.renderer.texture.Icon;
import net.minecraft.world.level.FoliageColor;
import net.minecraft.world.level.tile.Tile;

public class LeafTileItem extends TileItem {
    public LeafTileItem(int id) {
        super(id);
        this.setMaxDamage(0);
        this.setStackedByData(true);
    }

    public int getLevelDataForAuxValue(int auxValue) {
        return auxValue | 8;
    }

    public Icon getIcon(int itemAuxValue) {
        return Tile.leaves.getTexture(0, itemAuxValue);
    }

    public int getColor(int data) {
        if ((data & 1) == 1) {
            return FoliageColor.getEvergreenColor();
        } else {
            return (data & 2) == 2 ? FoliageColor.getBirchColor() : FoliageColor.getDefaultColor();
        }
    }
}
