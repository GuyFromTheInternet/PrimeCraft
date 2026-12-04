package net.minecraft.world.level.tile;

import net.minecraft.client.renderer.texture.Icon;
import java.util.Random;

public class DeadBush extends Bush {
    protected DeadBush(int id) {
        super(id);
        float ss = 0.4F;
        this.setShape(0.5F - ss, 0.0F, 0.5F - ss, 0.5F + ss, 0.8F, 0.5F + ss);
    }

    protected boolean mayPlaceOn(int tile) {
        return tile == Tile.sand.id;
    }

    public Icon getTexture(int face, int data) {
        return this.icon;
    }

    public int getResource(int data, Random random) {
        return -1;
    }
}
