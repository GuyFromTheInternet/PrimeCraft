package net.minecraft.world.item;

import net.minecraft.client.renderer.texture.IconRegister;
import net.minecraft.client.renderer.texture.Icon;
import net.minecraft.world.entity.player.Player;
import net.minecraft.world.level.Level;
import net.minecraft.world.level.tile.Tile;

public class TileItem extends Item {
    private int tileId;

    public TileItem(int id) {
        super(id);
        this.tileId = id + 256;
    }

    /** The block texture this item is drawn with when it is shown flat (as a sprite rather than as a small block). */
    public Icon getIcon(int auxValue) {
        return Tile.tiles[this.tileId].getTexture(2);
    }

    public boolean hasBlockIcon() {
        return true;
    }

    /** Block items have no item textures of their own. */
    public void registerIcons(IconRegister register) {
    }

    public int getTileId() {
        return this.tileId;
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

        if (y == 127 && Tile.tiles[this.tileId].material.isSolid()) {
            return false;
        }

        if (level.mayPlace(this.tileId, x, y, z, false, face)) {
            Tile tile = Tile.tiles[this.tileId];
            if (level.setTileAndData(x, y, z, this.tileId, this.getLevelDataForAuxValue(instance.getAuxValue()))) {
                Tile.tiles[this.tileId].setPlacedOnFace(level, x, y, z, face);
                Tile.tiles[this.tileId].setPlacedBy(level, x, y, z, player);
                level.playSound(
                    x + 0.5F, y + 0.5F, z + 0.5F, tile.soundType.getStepSound(), (tile.soundType.getVolume() + 1.0F) / 2.0F, tile.soundType.getPitch() * 0.8F
                );
                instance.count--;
            }

            return true;
        } else {
            return false;
        }
    }

    public String getDescriptionId(ItemInstance instance) {
        return Tile.tiles[this.tileId].getDescriptionId();
    }

    public String getDescriptionId() {
        return Tile.tiles[this.tileId].getDescriptionId();
    }
}
