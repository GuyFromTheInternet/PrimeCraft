package net.minecraft.world.item;

import net.minecraft.world.entity.player.Player;
import net.minecraft.world.level.Level;
import net.minecraft.world.level.tile.BedTile;
import net.minecraft.world.level.tile.Tile;
import util.Mth;

public class BedItem extends Item {
    public BedItem(int id) {
        super(id);
    }

    public boolean useOn(ItemInstance itemInstance, Player player, Level level, int x, int y, int z, int face) {
        if (face != 1) {
            return false;
        }

        y++;
        BedTile tile = (BedTile)Tile.bed;
        int dir = Mth.floor(player.yRot * 4.0F / 360.0F + 0.5) & 3;
        byte xra = 0;
        byte zra = 0;
        if (dir == 0) {
            zra = 1;
        }

        if (dir == 1) {
            xra = -1;
        }

        if (dir == 2) {
            zra = -1;
        }

        if (dir == 3) {
            xra = 1;
        }

        if (level.isEmptyTile(x, y, z)
            && level.isEmptyTile(x + xra, y, z + zra)
            && level.isSolidTile(x, y - 1, z)
            && level.isSolidTile(x + xra, y - 1, z + zra)) {
            level.setTileAndData(x, y, z, tile.id, dir);
            level.setTileAndData(x + xra, y, z + zra, tile.id, dir + 8);
            itemInstance.count--;
            return true;
        } else {
            return false;
        }
    }
}
