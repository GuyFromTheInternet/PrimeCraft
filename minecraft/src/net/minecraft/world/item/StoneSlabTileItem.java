package net.minecraft.world.item;

import net.minecraft.client.renderer.texture.Icon;
import net.minecraft.world.level.tile.StoneSlabTile;
import net.minecraft.world.level.tile.Tile;

public class StoneSlabTileItem extends TileItem {
    public StoneSlabTileItem(int id) {
        super(id);
        this.setMaxDamage(0);
        this.setStackedByData(true);
    }

    public Icon getIcon(int itemAuxValue) {
        return Tile.stoneSlabHalf.getTexture(2, itemAuxValue);
    }

    public int getLevelDataForAuxValue(int auxValue) {
        return auxValue;
    }

    public String getDescriptionId(ItemInstance instance) {
        return super.getDescriptionId() + "." + StoneSlabTile.SLAB_NAMES[instance.getAuxValue()];
    }
}
