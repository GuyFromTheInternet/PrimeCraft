package net.minecraft.world.level.tile;

import java.util.Random;
import net.minecraft.world.entity.Entity;
import net.minecraft.world.entity.player.Player;
import net.minecraft.world.item.Item;
import net.minecraft.world.level.Level;
import net.minecraft.world.level.material.Material;

public class RedStoneOreTile extends Tile {
    private boolean lit;

    public RedStoneOreTile(int id, boolean lit) {
        super(id, Material.stone);
        if (lit) {
            this.setTicking(true);
        }

        this.lit = lit;
    }

    public int getTickDelay() {
        return 30;
    }

    public void attack(Level level, int x, int y, int z, Player player) {
        this.interact(level, x, y, z);
        super.attack(level, x, y, z, player);
    }

    public void stepOn(Level level, int x, int y, int z, Entity entity) {
        this.interact(level, x, y, z);
        super.stepOn(level, x, y, z, entity);
    }

    public boolean use(Level level, int x, int y, int z, Player player) {
        this.interact(level, x, y, z);
        return super.use(level, x, y, z, player);
    }

    private void interact(Level level, int x, int y, int z) {
        this.poofParticles(level, x, y, z);
        if (this.id == Tile.redStoneOre.id) {
            level.setTile(x, y, z, Tile.redStoneOre_lit.id);
        }
    }

    public void tick(Level level, int x, int y, int z, Random random) {
        if (this.id == Tile.redStoneOre_lit.id) {
            level.setTile(x, y, z, Tile.redStoneOre.id);
        }
    }

    public int getResource(int data, Random random) {
        return Item.redStone.id;
    }

    public int getResourceCount(Random random) {
        return 4 + random.nextInt(2);
    }

    public void animateTick(Level level, int x, int y, int z, Random random) {
        if (this.lit) {
            this.poofParticles(level, x, y, z);
        }
    }

    private void poofParticles(Level level, int x, int y, int z) {
        Random random = level.random;
        double r = 0.0625;

        for (int i = 0; i < 6; i++) {
            double xx = x + random.nextFloat();
            double yy = y + random.nextFloat();
            double zz = z + random.nextFloat();
            if (i == 0 && !level.isSolidRenderTile(x, y + 1, z)) {
                yy = y + 1 + r;
            }

            if (i == 1 && !level.isSolidRenderTile(x, y - 1, z)) {
                yy = y + 0 - r;
            }

            if (i == 2 && !level.isSolidRenderTile(x, y, z + 1)) {
                zz = z + 1 + r;
            }

            if (i == 3 && !level.isSolidRenderTile(x, y, z - 1)) {
                zz = z + 0 - r;
            }

            if (i == 4 && !level.isSolidRenderTile(x + 1, y, z)) {
                xx = x + 1 + r;
            }

            if (i == 5 && !level.isSolidRenderTile(x - 1, y, z)) {
                xx = x + 0 - r;
            }

            if (xx < x || xx > x + 1 || yy < 0.0 || yy > y + 1 || zz < z || zz > z + 1) {
                level.addParticle("reddust", xx, yy, zz, 0.0, 0.0, 0.0);
            }
        }
    }
}
