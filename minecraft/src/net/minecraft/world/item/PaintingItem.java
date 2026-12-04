package net.minecraft.world.item;

import net.minecraft.world.entity.Painting;
import net.minecraft.world.entity.player.Player;
import net.minecraft.world.level.Level;

public class PaintingItem extends Item {
    public PaintingItem(int id) {
        super(id);
    }

    public boolean useOn(ItemInstance instance, Player player, Level level, int x, int y, int z, int face) {
        if (face == 0) {
            return false;
        }

        if (face == 1) {
            return false;
        }

        byte dir = 0;
        if (face == 4) {
            dir = 1;
        }

        if (face == 3) {
            dir = 2;
        }

        if (face == 5) {
            dir = 3;
        }

        Painting painting = new Painting(level, x, y, z, dir);
        if (painting.survives()) {
            if (!level.isOnline) {
                level.addEntity(painting);
            }

            instance.count--;
        }

        return true;
    }
}
