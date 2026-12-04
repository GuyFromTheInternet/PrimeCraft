package net.minecraft.world.level.tile;

import java.util.Random;
import net.minecraft.stats.Stats;
import net.minecraft.world.entity.item.ItemEntity;
import net.minecraft.world.entity.player.Player;
import net.minecraft.world.item.Item;
import net.minecraft.world.item.ItemInstance;
import net.minecraft.world.level.Level;
import net.minecraft.world.level.LevelSource;
import net.minecraft.world.level.LightLayer;
import net.minecraft.world.level.material.Material;
import net.minecraft.world.phys.AABB;

public class TopSnowTile extends Tile {
    protected TopSnowTile(int id) {
        super(id, Material.topSnow);
        this.setShape(0.0F, 0.0F, 0.0F, 1.0F, 0.125F, 1.0F);
        this.setTicking(true);
    }

    public AABB getAABB(Level level, int x, int y, int z) {
        int height = level.getData(x, y, z) & 7;
        return height >= 3 ? AABB.newTemp(x + this.xx0, y + this.yy0, z + this.zz0, x + this.xx1, y + 0.5F, z + this.zz1) : null;
    }

    public boolean isSolidRender() {
        return false;
    }

    public boolean isCubeShaped() {
        return false;
    }

    public void updateShape(LevelSource level, int x, int y, int z) {
        int height = level.getData(x, y, z) & 7;
        float y1 = 2 * (1 + height) / 16.0F;
        this.setShape(0.0F, 0.0F, 0.0F, 1.0F, y1, 1.0F);
    }

    public boolean mayPlace(Level level, int x, int y, int z) {
        int t = level.getTile(x, y - 1, z);
        return t != 0 && Tile.tiles[t].isSolidRender() ? level.getMaterial(x, y - 1, z).blocksMotion() : false;
    }

    public void neighborChanged(Level level, int x, int y, int z, int type) {
        this.checkCanSurvive(level, x, y, z);
    }

    private boolean checkCanSurvive(Level level, int x, int y, int z) {
        if (!this.mayPlace(level, x, y, z)) {
            this.spawnResources(level, x, y, z, level.getData(x, y, z));
            level.setTile(x, y, z, 0);
            return false;
        } else {
            return true;
        }
    }

    public void playerDestroy(Level level, Player player, int x, int y, int z, int data) {
        int type = Item.snowBall.id;
        float s = 0.7F;
        double xo = level.random.nextFloat() * s + (1.0F - s) * 0.5;
        double yo = level.random.nextFloat() * s + (1.0F - s) * 0.5;
        double zo = level.random.nextFloat() * s + (1.0F - s) * 0.5;
        ItemEntity item = new ItemEntity(level, x + xo, y + yo, z + zo, new ItemInstance(type, 1, 0));
        item.throwTime = 10;
        level.addEntity(item);
        level.setTile(x, y, z, 0);
        player.awardStat(Stats.blockMined[this.id], 1);
    }

    public int getResource(int data, Random random) {
        return Item.snowBall.id;
    }

    public int getResourceCount(Random random) {
        return 0;
    }

    public void tick(Level level, int x, int y, int z, Random random) {
        if (level.getBrightness(LightLayer.Block, x, y, z) > 11) {
            this.spawnResources(level, x, y, z, level.getData(x, y, z));
            level.setTile(x, y, z, 0);
        }
    }

    public boolean shouldRenderFace(LevelSource level, int x, int y, int z, int face) {
        return face == 1 ? true : super.shouldRenderFace(level, x, y, z, face);
    }
}
