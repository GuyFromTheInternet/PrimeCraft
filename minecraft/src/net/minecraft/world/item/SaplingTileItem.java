package net.minecraft.world.item;

import net.minecraft.client.renderer.texture.Icon;
import net.minecraft.world.level.tile.Tile;

public class SaplingTileItem extends TileItem {
    public SaplingTileItem(int id) {
        super(id);
        this.setMaxDamage(0);
        this.setStackedByData(true);
    }

    public int getLevelDataForAuxValue(int auxValue) {
        return auxValue;
    }

    public Icon getIcon(int itemAuxValue) {
        return Tile.sapling.getTexture(0, itemAuxValue);
    }
}
