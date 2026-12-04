package net.minecraft.world.item;

import net.minecraft.client.renderer.texture.Icon;
import net.minecraft.world.level.tile.ClothTile;
import net.minecraft.world.level.tile.Tile;

public class ClothTileItem extends TileItem {
    public ClothTileItem(int id) {
        super(id);
        this.setMaxDamage(0);
        this.setStackedByData(true);
    }

    public Icon getIcon(int itemAuxValue) {
        return Tile.cloth.getTexture(2, ClothTile.getTileDataForItemAuxValue(itemAuxValue));
    }

    public int getLevelDataForAuxValue(int auxValue) {
        return auxValue;
    }

    public String getDescriptionId(ItemInstance instance) {
        return super.getDescriptionId() + "." + DyePowderItem.COLOR_DESCS[ClothTile.getTileDataForItemAuxValue(instance.getAuxValue())];
    }
}
