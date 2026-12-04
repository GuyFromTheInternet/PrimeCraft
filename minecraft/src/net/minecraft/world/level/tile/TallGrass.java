package net.minecraft.world.level.tile;

import net.minecraft.client.renderer.texture.IconRegister;
import net.minecraft.client.renderer.texture.Icon;
import java.util.Random;
import net.minecraft.world.item.Item;
import net.minecraft.world.level.GrassColor;
import net.minecraft.world.level.LevelSource;

public class TallGrass extends Bush {
    private Icon iconFern;
    private Icon iconDeadShrub;

    protected TallGrass(int id) {
        super(id);
        float ss = 0.4F;
        this.setShape(0.5F - ss, 0.0F, 0.5F - ss, 0.5F + ss, 0.8F, 0.5F + ss);
    }

    public void registerIcons(IconRegister register) {
        this.icon = register.registerIcon("tallgrass");
        this.iconFern = register.registerIcon("fern");
        this.iconDeadShrub = register.registerIcon("deadbush");
    }

    public Icon getTexture(int face, int data) {
        if (data == 1) {
            return this.icon;
        } else if (data == 2) {
            return this.iconFern;
        } else {
            return data == 0 ? this.iconDeadShrub : this.icon;
        }
    }

    public int getColor(LevelSource level, int x, int y, int z) {
        int data = level.getData(x, y, z);
        if (data == 0) {
            return 16777215;
        }

        long seed = x * 3129871 + z * 6129781 + y;
        seed = seed * seed * 42317861L + seed * 11L;
        x = (int)(x + (seed >> 14 & 31L));
        y = (int)(y + (seed >> 19 & 31L));
        z = (int)(z + (seed >> 24 & 31L));
        level.getBiomeSource().getBiomeBlock(x, z, 1, 1);
        double temperature = level.getBiomeSource().temperatures[0];
        double downfall = level.getBiomeSource().downfalls[0];
        return GrassColor.get(temperature, downfall);
    }

    public int getResource(int data, Random random) {
        return random.nextInt(8) == 0 ? Item.seeds.id : -1;
    }
}
