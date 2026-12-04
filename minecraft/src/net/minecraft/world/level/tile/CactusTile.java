package net.minecraft.world.level.tile;

import net.minecraft.client.renderer.texture.IconRegister;
import net.minecraft.client.renderer.texture.Icon;
import java.util.Random;
import net.minecraft.world.entity.Entity;
import net.minecraft.world.level.Level;
import net.minecraft.world.level.material.Material;
import net.minecraft.world.phys.AABB;

public class CactusTile extends Tile {
    private Icon iconTop;
    private Icon iconBottom;

    protected CactusTile(int id) {
        super(id, Material.cactus);
        this.setTicking(true);
    }

    public void tick(Level level, int x, int y, int z, Random random) {
        if (level.isEmptyTile(x, y + 1, z)) {
            int height = 1;

            while (level.getTile(x, y - height, z) == this.id) {
                height++;
            }

            if (height < 3) {
                int age = level.getData(x, y, z);
                if (age == 15) {
                    level.setTile(x, y + 1, z, this.id);
                    level.setData(x, y, z, 0);
                } else {
                    level.setData(x, y, z, age + 1);
                }
            }
        }
    }

    public AABB getAABB(Level level, int x, int y, int z) {
        float r = 0.0625F;
        return AABB.newTemp(x + r, y, z + r, x + 1 - r, y + 1 - r, z + 1 - r);
    }

    public AABB getTileAABB(Level level, int x, int y, int z) {
        float r = 0.0625F;
        return AABB.newTemp(x + r, y, z + r, x + 1 - r, y + 1, z + 1 - r);
    }

    public void registerIcons(IconRegister register) {
        this.icon = register.registerIcon(this.getTextureName() + "_side");
        this.iconTop = register.registerIcon(this.getTextureName() + "_top");
        this.iconBottom = register.registerIcon(this.getTextureName() + "_bottom");
    }

    public Icon getTexture(int face) {
        if (face == 1) {
            return this.iconTop;
        } else {
            return face == 0 ? this.iconBottom : this.icon;
        }
    }

    public boolean isCubeShaped() {
        return false;
    }

    public boolean isSolidRender() {
        return false;
    }

    public int getRenderShape() {
        return 13;
    }

    public boolean mayPlace(Level level, int x, int y, int z) {
        return !super.mayPlace(level, x, y, z) ? false : this.canSurvive(level, x, y, z);
    }

    public void neighborChanged(Level level, int x, int y, int z, int type) {
        if (!this.canSurvive(level, x, y, z)) {
            this.spawnResources(level, x, y, z, level.getData(x, y, z));
            level.setTile(x, y, z, 0);
        }
    }

    public boolean canSurvive(Level level, int x, int y, int z) {
        if (level.getMaterial(x - 1, y, z).isSolid()) {
            return false;
        }

        if (level.getMaterial(x + 1, y, z).isSolid()) {
            return false;
        }

        if (level.getMaterial(x, y, z - 1).isSolid()) {
            return false;
        }

        if (level.getMaterial(x, y, z + 1).isSolid()) {
            return false;
        }

        int below = level.getTile(x, y - 1, z);
        return below == Tile.cactus.id || below == Tile.sand.id;
    }

    public void entityInside(Level level, int x, int y, int z, Entity entity) {
        entity.hurt(null, 1);
    }
}
