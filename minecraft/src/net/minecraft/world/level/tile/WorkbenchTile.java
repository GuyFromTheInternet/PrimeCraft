package net.minecraft.world.level.tile;

import net.minecraft.client.renderer.texture.IconRegister;
import net.minecraft.client.renderer.texture.Icon;
import net.minecraft.world.entity.player.Player;
import net.minecraft.world.level.Level;
import net.minecraft.world.level.material.Material;

public class WorkbenchTile extends Tile {
    private Icon iconTop;
    private Icon iconFront;

    protected WorkbenchTile(int id) {
        super(id, Material.wood);
    }

    public void registerIcons(IconRegister register) {
        this.icon = register.registerIcon(this.getTextureName() + "_side");
        this.iconTop = register.registerIcon(this.getTextureName() + "_top");
        this.iconFront = register.registerIcon(this.getTextureName() + "_front");
    }

    public Icon getTexture(int face) {
        if (face == 1) {
            return this.iconTop;
        } else if (face == 0) {
            return Tile.wood.getTexture(0);
        } else {
            return face != 2 && face != 4 ? this.icon : this.iconFront;
        }
    }

    public boolean use(Level level, int x, int y, int z, Player player) {
        if (level.isOnline) {
            return true;
        }

        player.startCrafting(x, y, z);
        return true;
    }
}
