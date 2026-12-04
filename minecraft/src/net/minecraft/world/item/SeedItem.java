package net.minecraft.world.item;

import net.minecraft.world.entity.player.Player;
import net.minecraft.world.level.Level;
import net.minecraft.world.level.tile.Tile;

public class SeedItem extends Item {
    private int resultId;

    public SeedItem(int id, int resultId) {
        super(id);
        this.resultId = resultId;
    }

    public boolean useOn(ItemInstance itemInstance, Player player, Level level, int x, int y, int z, int face) {
        if (face != 1) {
            return false;
        } else {
            int targetType = level.getTile(x, y, z);
            if (targetType == Tile.farmland.id && level.isEmptyTile(x, y + 1, z)) {
                level.setTile(x, y + 1, z, this.resultId);
                itemInstance.count--;
                return true;
            } else {
                return false;
            }
        }
    }
}
