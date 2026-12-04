package net.minecraft.world.item;

import net.minecraft.world.entity.player.Player;
import net.minecraft.world.level.Level;
import net.minecraft.world.level.tile.Tile;

public class TilePlanterItem extends Item {
    private int tileId;

    public TilePlanterItem(int id, Tile tile) {
        super(id);
        this.tileId = tile.id;
    }

    public boolean useOn(ItemInstance instance, Player player, Level level, int x, int y, int z, int face) {
        if (level.getTile(x, y, z) == Tile.topSnow.id) {
            face = 0;
        } else {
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
        }

        if (instance.count == 0) {
            return false;
        }

        if (level.mayPlace(this.tileId, x, y, z, false, face)) {
            Tile tile = Tile.tiles[this.tileId];
            if (level.setTile(x, y, z, this.tileId)) {
                Tile.tiles[this.tileId].setPlacedOnFace(level, x, y, z, face);
                Tile.tiles[this.tileId].setPlacedBy(level, x, y, z, player);
                level.playSound(
                    x + 0.5F, y + 0.5F, z + 0.5F, tile.soundType.getStepSound(), (tile.soundType.getVolume() + 1.0F) / 2.0F, tile.soundType.getPitch() * 0.8F
                );
                instance.count--;
            }
        }

        return true;
    }
}
