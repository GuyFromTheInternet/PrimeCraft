package net.minecraft.world.item;

import net.minecraft.world.entity.player.Player;
import net.minecraft.world.level.Level;
import net.minecraft.world.level.tile.Tile;

public class FlintAndSteelItem extends Item {
    public FlintAndSteelItem(int id) {
        super(id);
        this.maxStackSize = 1;
        this.setMaxDamage(64);
    }

    public boolean useOn(ItemInstance instance, Player player, Level level, int x, int y, int z, int face) {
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

        int tile = level.getTile(x, y, z);
        if (tile == 0) {
            level.playSound(x + 0.5, y + 0.5, z + 0.5, "fire.ignite", 1.0F, random.nextFloat() * 0.4F + 0.8F);
            level.setTile(x, y, z, Tile.fire.id);
        }

        instance.hurt(1, player);
        return true;
    }
}
