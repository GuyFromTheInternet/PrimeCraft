package net.minecraft.world.level.tile;

import net.minecraft.client.renderer.texture.IconRegister;
import net.minecraft.client.renderer.texture.Icon;
import net.minecraft.world.level.material.Material;

public class SandStoneTile extends Tile {
    private Icon iconTop;
    private Icon iconBottom;

    public SandStoneTile(int id) {
        super(id, Material.stone);
    }

    public void registerIcons(IconRegister register) {
        this.icon = register.registerIcon(this.getTextureName() + "_normal");
        this.iconTop = register.registerIcon(this.getTextureName() + "_top");
        this.iconBottom = register.registerIcon(this.getTextureName() + "_bottom");
    }

    public Icon getTexture(int face) {
        if (face == 1) {
            return this.iconTop;
        } else {
            return face == 0 ? this.iconBottom : this.icon;
        }
    }
}
