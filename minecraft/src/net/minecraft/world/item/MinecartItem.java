package net.minecraft.world.item;

import net.minecraft.world.entity.item.Minecart;
import net.minecraft.world.entity.player.Player;
import net.minecraft.world.level.Level;
import net.minecraft.world.level.tile.RailTile;

public class MinecartItem extends Item {
    public int type;

    public MinecartItem(int id, int type) {
        super(id);
        this.maxStackSize = 1;
        this.type = type;
    }

    public boolean useOn(ItemInstance instance, Player player, Level level, int x, int y, int z, int face) {
        int targetType = level.getTile(x, y, z);
        if (RailTile.isRailTile(targetType)) {
            if (!level.isOnline) {
                level.addEntity(new Minecart(level, x + 0.5F, y + 0.5F, z + 0.5F, this.type));
            }

            instance.count--;
            return true;
        } else {
            return false;
        }
    }
}
