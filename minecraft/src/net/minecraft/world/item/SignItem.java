package net.minecraft.world.item;

import net.minecraft.world.entity.player.Player;
import net.minecraft.world.level.Level;
import net.minecraft.world.level.tile.Tile;
import net.minecraft.world.level.tile.entity.SignTileEntity;
import util.Mth;

public class SignItem extends Item {
    public SignItem(int id) {
        super(id);
        this.maxStackSize = 1;
    }

    public boolean useOn(ItemInstance instance, Player player, Level level, int x, int y, int z, int face) {
        if (face == 0) {
            return false;
        }

        if (!level.getMaterial(x, y, z).isSolid()) {
            return false;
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

        if (!Tile.sign.mayPlace(level, x, y, z)) {
            return false;
        }

        if (face == 1) {
            level.setTileAndData(x, y, z, Tile.sign.id, Mth.floor((player.yRot + 180.0F) * 16.0F / 360.0F + 0.5) & 15);
        } else {
            level.setTileAndData(x, y, z, Tile.wallSign.id, face);
        }

        instance.count--;
        SignTileEntity ste = (SignTileEntity)level.getTileEntity(x, y, z);
        if (ste != null) {
            player.openTextEdit(ste);
        }

        return true;
    }
}
