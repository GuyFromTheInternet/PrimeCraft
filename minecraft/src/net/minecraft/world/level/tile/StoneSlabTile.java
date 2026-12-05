package net.minecraft.world.level.tile;

import net.minecraft.client.renderer.texture.IconRegister;
import net.minecraft.client.renderer.texture.Icon;
import java.util.Random;
import net.minecraft.world.level.Level;
import net.minecraft.world.level.LevelSource;
import net.minecraft.world.level.material.Material;

public class StoneSlabTile extends Tile {
    public static final String[] SLAB_NAMES = new String[]{"stone", "sand", "wood", "cobble"};
    private boolean fullSize;

    public StoneSlabTile(int id, boolean fullSize) {
        super(id, Material.stone);
        this.fullSize = fullSize;
        if (!fullSize) {
            this.setShape(0.0F, 0.0F, 0.0F, 1.0F, 0.5F, 1.0F);
        }

        this.setLightBlock(255);
    }

    private Icon iconSide;

    public void registerIcons(IconRegister register) {
        this.icon = register.registerIcon(this.getTextureName() + "_top");
        this.iconSide = register.registerIcon(this.getTextureName() + "_side");
    }

    public Icon getTexture(int face, int data) {
        if (data == 0) {
            return face <= 1 ? this.icon : this.iconSide;
        }

        if (data == 1) {
            return Tile.sandStone.getTexture(face);
        } else if (data == 2) {
            return Tile.wood.getTexture(face);
        } else {
            return data == 3 ? Tile.stoneBrick.getTexture(face) : this.icon;
        }
    }

    public Icon getTexture(int face) {
        return this.getTexture(face, 0);
    }

    public boolean isSolidRender() {
        return this.fullSize;
    }

    public void onPlace(Level level, int x, int y, int z) {
        if (this.id != Tile.stoneSlabHalf.id) {
            super.onPlace(level, x, y, z);
        }

        int tile = level.getTile(x, y - 1, z);
        int data = level.getData(x, y, z);
        int belowData = level.getData(x, y - 1, z);
        if (data == belowData) {
            if (tile == stoneSlabHalf.id) {
                level.setTile(x, y, z, 0);
                level.setTileAndData(x, y - 1, z, Tile.stoneSlab.id, data);
            }
        }
    }

    public int getResource(int data, Random random) {
        return Tile.stoneSlabHalf.id;
    }

    public int getResourceCount(Random random) {
        return this.fullSize ? 2 : 1;
    }

    protected int getSpawnResourcesAuxValue(int data) {
        return data;
    }

    public boolean isCubeShaped() {
        return this.fullSize;
    }

    public boolean shouldRenderFace(LevelSource level, int x, int y, int z, int face) {
        if (this.id != Tile.stoneSlabHalf.id) {
            super.shouldRenderFace(level, x, y, z, face);
        }

        if (face == 1) {
            return true;
        } else if (!super.shouldRenderFace(level, x, y, z, face)) {
            return false;
        } else {
            return face == 0 ? true : level.getTile(x, y, z) != this.id;
        }
    }
}
