package net.minecraft.world.level.tile;

import net.minecraft.client.renderer.texture.Icon;
import net.minecraft.client.renderer.texture.IconRegister;
import net.minecraft.world.level.Level;
import net.minecraft.world.level.LevelSource;
import net.minecraft.world.level.material.Material;
import net.minecraft.world.phys.AABB;

/**
 * See-through mesh: construction netting hung on scaffolding (data 0, green) or a welded steel mesh fence panel
 * (data 1, blue). Drawn in the translucent pass, with no faces between two meshes, and nothing to collide with, so it
 * can be walked through like torn netting.
 */
public class NettingTile extends Tile {
    private Icon meshIcon;

    public NettingTile(int id) {
        super(id, Material.decoration);
    }

    public void registerIcons(IconRegister register) {
        super.registerIcons(register);
        this.meshIcon = register.registerIcon(this.getTextureName() + "_blue");
    }

    public Icon getTexture(int face, int data) {
        return (data & 1) == 1 ? this.meshIcon : this.icon;
    }

    public boolean isSolidRender() {
        return false;
    }

    public boolean isCubeShaped() {
        return false;
    }

    public int getRenderLayer() {
        return 1;
    }

    public boolean shouldRenderFace(LevelSource level, int x, int y, int z, int face) {
        return level.getTile(x, y, z) == this.id ? false : super.shouldRenderFace(level, x, y, z, face);
    }

    public AABB getAABB(Level level, int x, int y, int z) {
        return null;
    }
}
