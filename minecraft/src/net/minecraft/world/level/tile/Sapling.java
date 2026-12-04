package net.minecraft.world.level.tile;

import net.minecraft.client.renderer.texture.IconRegister;
import net.minecraft.client.renderer.texture.Icon;
import java.util.Random;
import net.minecraft.world.level.Level;
import net.minecraft.world.level.levelgen.feature.BasicTree;
import net.minecraft.world.level.levelgen.feature.BirchFeature;
import net.minecraft.world.level.levelgen.feature.Feature;
import net.minecraft.world.level.levelgen.feature.SpruceFeature;
import net.minecraft.world.level.levelgen.feature.TreeFeature;

public class Sapling extends Bush {
    /** Sapling types by the low two bits of the tile data. */
    public static final String[] TYPE_NAMES = new String[]{"oak", "spruce", "birch"};
    private final Icon[] icons = new Icon[TYPE_NAMES.length];

    protected Sapling(int id) {
        super(id);
        float ss = 0.4F;
        this.setShape(0.5F - ss, 0.0F, 0.5F - ss, 0.5F + ss, ss * 2.0F, 0.5F + ss);
    }

    public void tick(Level level, int x, int y, int z, Random random) {
        if (!level.isOnline) {
            super.tick(level, x, y, z, random);
            if (level.getRawBrightness(x, y + 1, z) >= 9 && random.nextInt(30) == 0) {
                int data = level.getData(x, y, z);
                if ((data & 8) == 0) {
                    level.setData(x, y, z, data | 8);
                } else {
                    this.growTree(level, x, y, z, random);
                }
            }
        }
    }

    public void registerIcons(IconRegister register) {
        for (int type = 0; type < TYPE_NAMES.length; type++) {
            this.icons[type] = register.registerIcon(this.getTextureName() + "_" + TYPE_NAMES[type]);
        }

        this.icon = this.icons[0];
    }

    public Icon getTexture(int face, int data) {
        data &= 3;
        return data < this.icons.length ? this.icons[data] : this.icon;
    }

    public void growTree(Level level, int x, int y, int z, Random random) {
        int data = level.getData(x, y, z) & 3;
        level.setTileNoUpdate(x, y, z, 0);
        Feature feature = null;
        if (data == 1) {
            feature = new SpruceFeature();
        } else if (data == 2) {
            feature = new BirchFeature();
        } else {
            feature = new TreeFeature();
            if (random.nextInt(10) == 0) {
                feature = new BasicTree();
            }
        }

        if (!feature.place(level, random, x, y, z)) {
            level.setTileAndDataNoUpdate(x, y, z, this.id, data);
        }
    }

    protected int getSpawnResourcesAuxValue(int data) {
        return data & 3;
    }
}
