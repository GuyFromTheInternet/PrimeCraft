package net.minecraft.world.level.tile;

import net.minecraft.client.renderer.texture.IconRegister;
import net.minecraft.client.renderer.texture.Icon;
import net.minecraft.world.level.material.Material;

public class ClothTile extends Tile {
    /** Wool colours by tile data; texture {@code /textures/blocks/wool_colored_<colour>.png}. */
    public static final String[] COLOR_NAMES = new String[]{
        "white", "orange", "magenta", "light_blue", "yellow", "lime", "pink", "gray",
        "silver", "cyan", "purple", "blue", "brown", "green", "red", "black"
    };
    private final Icon[] icons = new Icon[16];

    public ClothTile() {
        super(35, Material.cloth);
    }

    public void registerIcons(IconRegister register) {
        for (int data = 0; data < this.icons.length; data++) {
            this.icons[data] = register.registerIcon("wool_colored_" + COLOR_NAMES[data]);
        }

        this.icon = this.icons[0];
    }

    public Icon getTexture(int face, int data) {
        return this.icons[data & 15];
    }

    protected int getSpawnResourcesAuxValue(int data) {
        return data;
    }

    public static int getTileDataForItemAuxValue(int auxValue) {
        return ~auxValue & 15;
    }

    public static int getItemAuxValueForTileData(int data) {
        return ~data & 15;
    }
}
