package net.minecraft.world.level.tile;

import net.minecraft.client.renderer.texture.IconRegister;
import net.minecraft.client.renderer.texture.Icon;
import java.util.Random;
import net.minecraft.world.level.Level;
import net.minecraft.world.level.LevelSource;
import net.minecraft.world.level.material.Material;

public class LockedChestTile extends Tile {
    private Icon iconTop;
    private Icon iconFront;

    protected LockedChestTile(int id) {
        super(id, Material.wood);
    }

    public void registerIcons(IconRegister register) {
        this.icon = register.registerIcon(this.getTextureName() + "_side");
        this.iconTop = register.registerIcon(this.getTextureName() + "_top");
        this.iconFront = register.registerIcon(this.getTextureName() + "_front");
    }

    /** A locked chest gives off light, but nothing on it glows. */
    public int getGlow(LevelSource level, int x, int y, int z, int face) {
        return 0;
    }

    public Icon getTexture(LevelSource level, int x, int y, int z, int face) {
        if (face == 1) {
            return this.iconTop;
        }

        if (face == 0) {
            return this.iconTop;
        }

        int n = level.getTile(x, y, z - 1);
        int s = level.getTile(x, y, z + 1);
        int w = level.getTile(x - 1, y, z);
        int e = level.getTile(x + 1, y, z);
        byte lockDir = 3;
        if (Tile.solid[n] && !Tile.solid[s]) {
            lockDir = 3;
        }

        if (Tile.solid[s] && !Tile.solid[n]) {
            lockDir = 2;
        }

        if (Tile.solid[w] && !Tile.solid[e]) {
            lockDir = 5;
        }

        if (Tile.solid[e] && !Tile.solid[w]) {
            lockDir = 4;
        }

        return face == lockDir ? this.iconFront : this.icon;
    }

    public Icon getTexture(int face) {
        if (face == 1) {
            return this.iconTop;
        } else if (face == 0) {
            return this.iconTop;
        } else {
            return face == 3 ? this.iconFront : this.icon;
        }
    }

    public boolean mayPlace(Level level, int x, int y, int z) {
        return true;
    }

    public void tick(Level level, int x, int y, int z, Random random) {
        level.setTile(x, y, z, 0);
    }
}
