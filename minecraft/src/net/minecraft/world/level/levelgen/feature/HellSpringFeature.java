package net.minecraft.world.level.levelgen.feature;

import java.util.Random;
import net.minecraft.world.level.Level;
import net.minecraft.world.level.tile.Tile;

public class HellSpringFeature extends Feature {
    private int tile;

    public HellSpringFeature(int tile) {
        this.tile = tile;
    }

    public boolean place(Level level, Random random, int x, int y, int z) {
        if (level.getTile(x, y + 1, z) != Tile.hellRock.id) {
            return false;
        }

        if (level.getTile(x, y, z) != 0 && level.getTile(x, y, z) != Tile.hellRock.id) {
            return false;
        }

        int rockCount = 0;
        if (level.getTile(x - 1, y, z) == Tile.hellRock.id) {
            rockCount++;
        }

        if (level.getTile(x + 1, y, z) == Tile.hellRock.id) {
            rockCount++;
        }

        if (level.getTile(x, y, z - 1) == Tile.hellRock.id) {
            rockCount++;
        }

        if (level.getTile(x, y, z + 1) == Tile.hellRock.id) {
            rockCount++;
        }

        if (level.getTile(x, y - 1, z) == Tile.hellRock.id) {
            rockCount++;
        }

        int holeCount = 0;
        if (level.isEmptyTile(x - 1, y, z)) {
            holeCount++;
        }

        if (level.isEmptyTile(x + 1, y, z)) {
            holeCount++;
        }

        if (level.isEmptyTile(x, y, z - 1)) {
            holeCount++;
        }

        if (level.isEmptyTile(x, y, z + 1)) {
            holeCount++;
        }

        if (level.isEmptyTile(x, y - 1, z)) {
            holeCount++;
        }

        if (rockCount == 4 && holeCount == 1) {
            level.setTile(x, y, z, this.tile);
            level.instaTick = true;
            Tile.tiles[this.tile].tick(level, x, y, z, random);
            level.instaTick = false;
        }

        return true;
    }
}
