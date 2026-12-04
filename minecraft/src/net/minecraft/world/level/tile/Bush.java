package net.minecraft.world.level.tile;

import java.util.Random;
import net.minecraft.world.level.Level;
import net.minecraft.world.level.material.Material;
import net.minecraft.world.phys.AABB;

public class Bush extends Tile {
    protected Bush(int id) {
        super(id, Material.plant);
        this.setTicking(true);
        float ss = 0.2F;
        this.setShape(0.5F - ss, 0.0F, 0.5F - ss, 0.5F + ss, ss * 3.0F, 0.5F + ss);
    }

    public boolean mayPlace(Level level, int x, int y, int z) {
        return super.mayPlace(level, x, y, z) && this.mayPlaceOn(level.getTile(x, y - 1, z));
    }

    protected boolean mayPlaceOn(int tile) {
        return tile == Tile.grass.id || tile == Tile.dirt.id || tile == Tile.farmland.id;
    }

    public void neighborChanged(Level level, int x, int y, int z, int type) {
        super.neighborChanged(level, x, y, z, type);
        this.checkAlive(level, x, y, z);
    }

    public void tick(Level level, int x, int y, int z, Random random) {
        this.checkAlive(level, x, y, z);
    }

    protected final void checkAlive(Level level, int x, int y, int z) {
        if (!this.canSurvive(level, x, y, z)) {
            this.spawnResources(level, x, y, z, level.getData(x, y, z));
            level.setTile(x, y, z, 0);
        }
    }

    public boolean canSurvive(Level level, int x, int y, int z) {
        return (level.getUndarkenedRawBrightness(x, y, z) >= 8 || level.canSeeSky(x, y, z)) && this.mayPlaceOn(level.getTile(x, y - 1, z));
    }

    public AABB getAABB(Level level, int x, int y, int z) {
        return null;
    }

    public boolean isSolidRender() {
        return false;
    }

    public boolean isCubeShaped() {
        return false;
    }

    public int getRenderShape() {
        return 1;
    }
}
