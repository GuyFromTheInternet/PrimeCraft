package net.minecraft.world.item;

import net.minecraft.world.entity.Mob;
import net.minecraft.world.level.tile.Tile;

public class ShearsItem extends Item {
    public ShearsItem(int itemId) {
        super(itemId);
        this.setMaxStackSize(1);
        this.setMaxDamage(238);
    }

    public boolean mineBlock(ItemInstance itemInstance, int tile, int x, int y, int z, Mob attacker) {
        if (tile == Tile.leaves.id || tile == Tile.web.id) {
            itemInstance.hurt(1, attacker);
        }

        return super.mineBlock(itemInstance, tile, x, y, z, attacker);
    }

    public boolean canDestroySpecial(Tile tile) {
        return tile.id == Tile.web.id;
    }

    public float getDestroySpeed(ItemInstance itemInstance, Tile tile) {
        if (tile.id == Tile.web.id || tile.id == Tile.leaves.id) {
            return 15.0F;
        } else {
            return tile.id == Tile.cloth.id ? 5.0F : super.getDestroySpeed(itemInstance, tile);
        }
    }
}
