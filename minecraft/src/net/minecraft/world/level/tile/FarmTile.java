package net.minecraft.world.level.tile;

import net.minecraft.client.renderer.texture.IconRegister;
import net.minecraft.client.renderer.texture.Icon;
import java.util.Random;
import net.minecraft.world.entity.Entity;
import net.minecraft.world.level.Level;
import net.minecraft.world.level.material.Material;
import net.minecraft.world.phys.AABB;

public class FarmTile extends Tile {
    protected FarmTile(int id) {
        super(id, Material.dirt);
        this.setTicking(true);
        this.setShape(0.0F, 0.0F, 0.0F, 1.0F, 0.9375F, 1.0F);
        this.setLightBlock(255);
    }

    public AABB getAABB(Level level, int x, int y, int z) {
        return AABB.newTemp(x + 0, y + 0, z + 0, x + 1, y + 1, z + 1);
    }

    public boolean isSolidRender() {
        return false;
    }

    public boolean isCubeShaped() {
        return false;
    }

    private Icon iconWet;

    public void registerIcons(IconRegister register) {
        this.icon = register.registerIcon(this.getTextureName() + "_dry");
        this.iconWet = register.registerIcon(this.getTextureName() + "_wet");
    }

    public Icon getTexture(int face, int data) {
        if (face == 1 && data > 0) {
            return this.iconWet;
        } else {
            return face == 1 ? this.icon : Tile.dirt.getTexture(face);
        }
    }

    public void tick(Level level, int x, int y, int z, Random random) {
        if (random.nextInt(5) == 0) {
            if (!this.isNearWater(level, x, y, z) && !level.isRainingOn(x, y + 1, z)) {
                int moisture = level.getData(x, y, z);
                if (moisture > 0) {
                    level.setData(x, y, z, moisture - 1);
                } else if (!this.isUnderCrops(level, x, y, z)) {
                    level.setTile(x, y, z, Tile.dirt.id);
                }
            } else {
                level.setData(x, y, z, 7);
            }
        }
    }

    public void stepOn(Level level, int x, int y, int z, Entity entity) {
        if (level.random.nextInt(4) == 0) {
            level.setTile(x, y, z, Tile.dirt.id);
        }
    }

    private boolean isUnderCrops(Level level, int x, int y, int z) {
        byte r = 0;

        for (int xx = x - r; xx <= x + r; xx++) {
            for (int zz = z - r; zz <= z + r; zz++) {
                if (level.getTile(xx, y + 1, zz) == Tile.crops.id) {
                    return true;
                }
            }
        }

        return false;
    }

    private boolean isNearWater(Level level, int x, int y, int z) {
        for (int xx = x - 4; xx <= x + 4; xx++) {
            for (int yy = y; yy <= y + 1; yy++) {
                for (int zz = z - 4; zz <= z + 4; zz++) {
                    if (level.getMaterial(xx, yy, zz) == Material.water) {
                        return true;
                    }
                }
            }
        }

        return false;
    }

    public void neighborChanged(Level level, int x, int y, int z, int type) {
        super.neighborChanged(level, x, y, z, type);
        Material above = level.getMaterial(x, y + 1, z);
        if (above.isSolid()) {
            level.setTile(x, y, z, Tile.dirt.id);
        }
    }

    public int getResource(int data, Random random) {
        return Tile.dirt.getResource(0, random);
    }
}
