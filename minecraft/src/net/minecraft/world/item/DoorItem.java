package net.minecraft.world.item;

import net.minecraft.world.entity.player.Player;
import net.minecraft.world.level.Level;
import net.minecraft.world.level.material.Material;
import net.minecraft.world.level.tile.Tile;
import util.Mth;

public class DoorItem extends Item {
    private Material material;

    public DoorItem(int id, Material material) {
        super(id);
        this.material = material;
        this.maxStackSize = 1;
    }

    public boolean useOn(ItemInstance instance, Player player, Level level, int x, int y, int z, int face) {
        if (face != 1) {
            return false;
        }

        y++;
        Tile tile;
        if (this.material == Material.wood) {
            tile = Tile.door_wood;
        } else {
            tile = Tile.door_iron;
        }

        if (!tile.mayPlace(level, x, y, z)) {
            return false;
        }

        int dir = Mth.floor((player.yRot + 180.0F) * 4.0F / 360.0F - 0.5) & 3;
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

        int solidLeft = (level.isSolidTile(x - xra, y, z - zra) ? 1 : 0) + (level.isSolidTile(x - xra, y + 1, z - zra) ? 1 : 0);
        int solidRight = (level.isSolidTile(x + xra, y, z + zra) ? 1 : 0) + (level.isSolidTile(x + xra, y + 1, z + zra) ? 1 : 0);
        boolean doorLeft = level.getTile(x - xra, y, z - zra) == tile.id || level.getTile(x - xra, y + 1, z - zra) == tile.id;
        boolean doorRight = level.getTile(x + xra, y, z + zra) == tile.id || level.getTile(x + xra, y + 1, z + zra) == tile.id;
        boolean flip = false;
        if (doorLeft && !doorRight) {
            flip = true;
        } else if (solidRight > solidLeft) {
            flip = true;
        }

        if (flip) {
            dir = dir - 1 & 3;
            dir += 4;
        }

        level.noNeighborUpdate = true;
        level.setTileAndData(x, y, z, tile.id, dir);
        level.setTileAndData(x, y + 1, z, tile.id, dir + 8);
        level.noNeighborUpdate = false;
        level.updateNeighborsAt(x, y, z, tile.id);
        level.updateNeighborsAt(x, y + 1, z, tile.id);
        instance.count--;
        return true;
    }
}
