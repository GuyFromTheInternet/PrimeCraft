package net.minecraft.client.renderer.tileentity;

import net.minecraft.client.gui.Font;
import net.minecraft.client.renderer.Textures;
import net.minecraft.world.level.Level;
import net.minecraft.world.level.tile.entity.TileEntity;

public abstract class TileEntityRenderer<T extends TileEntity> {
    protected TileEntityRenderDispatcher tileEntityRenderDispatcher;

    public abstract void render(T entity, double x, double y, double z, float a);

    protected void bindTexture(String resourceName) {
        Textures t = this.tileEntityRenderDispatcher.textures;
        t.bind(t.loadTexture(resourceName));
    }

    /** Binds the block atlas, for drawing blocks with {@link net.minecraft.client.renderer.TileRenderer}. */
    protected void bindBlockAtlas() {
        this.tileEntityRenderDispatcher.textures.bindBlockAtlas();
    }

    public void init(TileEntityRenderDispatcher tileEntityRenderDispatcher) {
        this.tileEntityRenderDispatcher = tileEntityRenderDispatcher;
    }

    public void onNewLevel(Level level) {
    }

    public Font getFont() {
        return this.tileEntityRenderDispatcher.getFont();
    }
}
