package net.minecraft.client.renderer.entity;

import net.minecraft.client.renderer.TileRenderer;
import net.minecraft.client.renderer.gpu.RenderSystem;
import net.minecraft.world.entity.item.FallingTile;
import net.minecraft.world.level.tile.Tile;
import util.Mth;

public class FallingTileRenderer extends EntityRenderer<FallingTile> {
    private TileRenderer tileRenderer = new TileRenderer();

    public FallingTileRenderer() {
    }

    /**
     * Drawn as the world draws the block placed, lit by the light round each of its corners there (see
     * TileRenderer.renderFalling) rather than from the light volume, as other things that move are: it looks the same as
     * the block it was and the block it becomes.
     */
    public void render(FallingTile tile, double x, double y, double z, float rot, float a) {
        RenderSystem.pushMatrix();
        RenderSystem.translate((float)x, (float)y, (float)z);
        this.bindBlockAtlas();
        Tile tt = Tile.tiles[tile.tile];
        RenderSystem.disableLighting();
        boolean smooth = RenderSystem.isSmoothLight();
        RenderSystem.setSmoothLight(false);
        double wx = tile.xOld + (tile.x - tile.xOld) * a - 0.5;
        double wy = tile.yOld + (tile.y - tile.yOld) * a - 0.5;
        double wz = tile.zOld + (tile.z - tile.zOld) * a - 0.5;
        if (RenderSystem.isShadowPass()) {
            // Only its shape counts for the sun's shadow map: the light at one place will do.
            this.tileRenderer.renderFalling(tt, tile.getLevel(), Mth.floor(wx + 0.5), Mth.floor(wy + 0.5), Mth.floor(wz + 0.5), null);
        } else {
            this.tileRenderer.renderFalling(tt, tile.getLevel(), wx, wy, wz, this.entityRenderDispatcher.lightVolume);
        }

        RenderSystem.setSmoothLight(smooth);
        RenderSystem.enableLighting();
        RenderSystem.popMatrix();
    }
}
