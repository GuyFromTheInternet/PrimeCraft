package net.minecraft.world.level.tile;

import java.util.Random;
import net.minecraft.world.level.Level;
import net.minecraft.world.level.material.Material;

public class LiquidTileStatic extends LiquidTile {
    protected LiquidTileStatic(int id, Material material) {
        super(id, material);
        this.setTicking(false);
        if (material == Material.lava) {
            this.setTicking(true);
        }
    }

    public void neighborChanged(Level level, int x, int y, int z, int type) {
        super.neighborChanged(level, x, y, z, type);
        if (level.getTile(x, y, z) == this.id) {
            this.setDynamic(level, x, y, z);
        }
    }

    private void setDynamic(Level level, int x, int y, int z) {
        int d = level.getData(x, y, z);
        level.noNeighborUpdate = true;
        level.setTileAndDataNoUpdate(x, y, z, this.id - 1, d);
        level.setTilesDirty(x, y, z, x, y, z);
        level.addToTickNextTick(x, y, z, this.id - 1, this.getTickDelay());
        level.noNeighborUpdate = false;
    }

    public void tick(Level level, int x, int y, int z, Random random) {
        if (this.material == Material.lava) {
            int h = random.nextInt(3);

            for (int i = 0; i < h; i++) {
                x += random.nextInt(3) - 1;
                y++;
                z += random.nextInt(3) - 1;
                int t = level.getTile(x, y, z);
                if (t == 0) {
                    if (this.isFlammable(level, x - 1, y, z)
                        || this.isFlammable(level, x + 1, y, z)
                        || this.isFlammable(level, x, y, z - 1)
                        || this.isFlammable(level, x, y, z + 1)
                        || this.isFlammable(level, x, y - 1, z)
                        || this.isFlammable(level, x, y + 1, z)) {
                        level.setTile(x, y, z, Tile.fire.id);
                        return;
                    }
                } else if (Tile.tiles[t].material.blocksMotion()) {
                    return;
                }
            }
        }
    }

    private boolean isFlammable(Level level, int x, int y, int z) {
        return level.getMaterial(x, y, z).isFlammable();
    }
}
