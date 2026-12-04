package net.minecraft.world.level.tile;

import net.minecraft.client.renderer.texture.Icon;
import java.util.Random;
import net.minecraft.world.level.material.Material;

public class BookshelfTile extends Tile {
    public BookshelfTile(int id) {
        super(id, Material.wood);
    }

    public Icon getTexture(int face) {
        return face <= 1 ? Tile.wood.getTexture(face) : this.icon;
    }

    public int getResourceCount(Random random) {
        return 0;
    }
}
