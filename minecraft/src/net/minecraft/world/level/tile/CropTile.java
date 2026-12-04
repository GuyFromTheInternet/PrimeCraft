package net.minecraft.world.level.tile;

import net.minecraft.client.renderer.texture.IconRegister;
import net.minecraft.client.renderer.texture.Icon;
import java.util.Random;
import net.minecraft.world.entity.item.ItemEntity;
import net.minecraft.world.item.Item;
import net.minecraft.world.item.ItemInstance;
import net.minecraft.world.level.Level;

public class CropTile extends Bush {
    /** Number of growth stages; stage {@code n} is drawn with {@code <name>_stage_<n>}. */
    public static final int STAGES = 8;
    private final Icon[] icons = new Icon[STAGES];

    protected CropTile(int id) {
        super(id);
        this.setTicking(true);
        float ss = 0.5F;
        this.setShape(0.5F - ss, 0.0F, 0.5F - ss, 0.5F + ss, 0.25F, 0.5F + ss);
    }

    protected boolean mayPlaceOn(int tile) {
        return tile == Tile.farmland.id;
    }

    public void tick(Level level, int x, int y, int z, Random random) {
        super.tick(level, x, y, z, random);
        if (level.getRawBrightness(x, y + 1, z) >= 9) {
            int age = level.getData(x, y, z);
            if (age < 7) {
                float growthSpeed = this.getGrowthSpeed(level, x, y, z);
                if (random.nextInt((int)(100.0F / growthSpeed)) == 0) {
                    level.setData(x, y, z, ++age);
                }
            }
        }
    }

    public void growCropsToMax(Level level, int x, int y, int z) {
        level.setData(x, y, z, 7);
    }

    private float getGrowthSpeed(Level level, int x, int y, int z) {
        float speed = 1.0F;
        int n = level.getTile(x, y, z - 1);
        int s = level.getTile(x, y, z + 1);
        int w = level.getTile(x - 1, y, z);
        int e = level.getTile(x + 1, y, z);
        int d0 = level.getTile(x - 1, y, z - 1);
        int d1 = level.getTile(x + 1, y, z - 1);
        int d2 = level.getTile(x + 1, y, z + 1);
        int d3 = level.getTile(x - 1, y, z + 1);
        boolean horizontal = w == this.id || e == this.id;
        boolean vertical = n == this.id || s == this.id;
        boolean diagonal = d0 == this.id || d1 == this.id || d2 == this.id || d3 == this.id;

        for (int xx = x - 1; xx <= x + 1; xx++) {
            for (int zz = z - 1; zz <= z + 1; zz++) {
                int t = level.getTile(xx, y - 1, zz);
                float tileSpeed = 0.0F;
                if (t == Tile.farmland.id) {
                    tileSpeed = 1.0F;
                    if (level.getData(xx, y - 1, zz) > 0) {
                        tileSpeed = 3.0F;
                    }
                }

                if (xx != x || zz != z) {
                    tileSpeed /= 4.0F;
                }

                speed += tileSpeed;
            }
        }

        if (diagonal || horizontal && vertical) {
            speed /= 2.0F;
        }

        return speed;
    }

    public void registerIcons(IconRegister register) {
        for (int stage = 0; stage < STAGES; stage++) {
            this.icons[stage] = register.registerIcon(this.getTextureName() + "_stage_" + stage);
        }

        this.icon = this.icons[0];
    }

    public Icon getTexture(int face, int data) {
        if (data < 0 || data >= STAGES) {
            data = STAGES - 1;
        }

        return this.icons[data];
    }

    public int getRenderShape() {
        return 6;
    }

    public void spawnResources(Level level, int x, int y, int z, int data, float odds) {
        super.spawnResources(level, x, y, z, data, odds);
        if (!level.isOnline) {
            for (int i = 0; i < 3; i++) {
                if (level.random.nextInt(15) <= data) {
                    float s = 0.7F;
                    float xo = level.random.nextFloat() * s + (1.0F - s) * 0.5F;
                    float yo = level.random.nextFloat() * s + (1.0F - s) * 0.5F;
                    float zo = level.random.nextFloat() * s + (1.0F - s) * 0.5F;
                    ItemEntity item = new ItemEntity(level, x + xo, y + yo, z + zo, new ItemInstance(Item.seeds));
                    item.throwTime = 10;
                    level.addEntity(item);
                }
            }
        }
    }

    public int getResource(int data, Random random) {
        return data == 7 ? Item.wheat.id : -1;
    }

    public int getResourceCount(Random random) {
        return 1;
    }
}
