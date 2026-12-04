package net.minecraft.world.item;

import net.minecraft.world.entity.player.Player;
import net.minecraft.world.level.Level;
import net.minecraft.world.level.tile.Tile;

public class RedStoneItem extends Item {
    public RedStoneItem(int id) {
        super(id);
    }

    public boolean useOn(ItemInstance instance, Player player, Level level, int x, int y, int z, int face) {
        if (level.getTile(x, y, z) != Tile.topSnow.id) {
            if (face == 0) {
                y--;
            }

            if (face == 1) {
                y++;
            }

            if (face == 2) {
                z--;
            }

            if (face == 3) {
                z++;
            }

            if (face == 4) {
                x--;
            }

            if (face == 5) {
                x++;
            }

            if (!level.isEmptyTile(x, y, z)) {
                return false;
            }
        }

        if (Tile.redStoneDust.mayPlace(level, x, y, z)) {
            instance.count--;
            level.setTile(x, y, z, Tile.redStoneDust.id);
        }

        return true;
    }
}
