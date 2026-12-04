package net.minecraft.world.level.tile;

import net.minecraft.client.renderer.texture.Icon;
import net.minecraft.client.renderer.texture.IconRegister;
import net.minecraft.world.level.material.Material;

/**
 * Cream silicate brick, the face brick of Moscow's brick blocks of flats. Data 1 lays two courses of red brick across
 * its sides, the thin red band such facades carry at each floor.
 */
public class CreamBrickTile extends Tile {
    private Icon bandIcon;

    public CreamBrickTile(int id) {
        super(id, Material.stone);
    }

    public void registerIcons(IconRegister register) {
        super.registerIcons(register);
        this.bandIcon = register.registerIcon(this.getTextureName() + "_band");
    }

    public Icon getTexture(int face, int data) {
        return data == 1 && face >= 2 ? this.bandIcon : this.icon;
    }
}
