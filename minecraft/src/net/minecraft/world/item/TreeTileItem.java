package net.minecraft.world.item;

import net.minecraft.client.renderer.texture.Icon;
import net.minecraft.world.level.tile.Tile;

public class TreeTileItem extends TileItem {
    public TreeTileItem(int id) {
        super(id);
        this.setMaxDamage(0);
        this.setStackedByData(true);
    }

    public Icon getIcon(int itemAuxValue) {
        return Tile.treeTrunk.getTexture(2, itemAuxValue);
    }

    public int getLevelDataForAuxValue(int auxValue) {
        return auxValue;
    }
}
