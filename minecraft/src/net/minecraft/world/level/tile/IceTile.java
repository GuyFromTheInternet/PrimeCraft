package net.minecraft.world.level.tile;

import java.util.Random;
import net.minecraft.world.entity.player.Player;
import net.minecraft.world.level.Level;
import net.minecraft.world.level.LevelSource;
import net.minecraft.world.level.LightLayer;
import net.minecraft.world.level.material.Material;

public class IceTile extends HalfTransparentTile {
    public IceTile(int id) {
        super(id, Material.ice, false);
        this.friction = 0.98F;
        this.setTicking(true);
    }

    public int getRenderLayer() {
        return 1;
    }

    public boolean shouldRenderFace(LevelSource level, int x, int y, int z, int face) {
        return super.shouldRenderFace(level, x, y, z, 1 - face);
    }

    public void playerDestroy(Level level, Player player, int x, int y, int z, int data) {
        super.playerDestroy(level, player, x, y, z, data);
        Material below = level.getMaterial(x, y - 1, z);
        if (below.blocksMotion() || below.isLiquid()) {
            level.setTile(x, y, z, Tile.water.id);
        }
    }

    public int getResourceCount(Random random) {
        return 0;
    }

    public void tick(Level level, int x, int y, int z, Random random) {
        if (level.getBrightness(LightLayer.Block, x, y, z) > 11 - Tile.lightBlock[this.id]) {
            this.spawnResources(level, x, y, z, level.getData(x, y, z));
            level.setTile(x, y, z, Tile.calmWater.id);
        }
    }

    public int getPistonReaction() {
        return 0;
    }
}
