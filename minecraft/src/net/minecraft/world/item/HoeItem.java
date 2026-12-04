package net.minecraft.world.item;

import net.minecraft.world.entity.player.Player;
import net.minecraft.world.level.Level;
import net.minecraft.world.level.tile.Tile;

public class HoeItem extends Item {
    public HoeItem(int id, Item.Tier tier) {
        super(id);
        this.maxStackSize = 1;
        this.setMaxDamage(tier.getUses());
    }

    public boolean useOn(ItemInstance itemInstance, Player player, Level level, int x, int y, int z, int face) {
        int targetType = level.getTile(x, y, z);
        int above = level.getTile(x, y + 1, z);
        if ((face == 0 || above != 0 || targetType != Tile.grass.id) && targetType != Tile.dirt.id) {
            return false;
        }

        Tile tile = Tile.farmland;
        level.playSound(
            x + 0.5F, y + 0.5F, z + 0.5F, tile.soundType.getStepSound(), (tile.soundType.getVolume() + 1.0F) / 2.0F, tile.soundType.getPitch() * 0.8F
        );
        if (level.isOnline) {
            return true;
        }

        level.setTile(x, y, z, tile.id);
        itemInstance.hurt(1, player);
        return true;
    }

    public boolean isHandEquipped() {
        return true;
    }
}
