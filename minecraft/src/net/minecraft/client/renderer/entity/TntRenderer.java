package net.minecraft.client.renderer.entity;

import net.minecraft.client.renderer.TileRenderer;
import net.minecraft.client.renderer.WorldLight;
import net.minecraft.client.renderer.gpu.RenderSystem;
import net.minecraft.world.entity.item.PrimedTnt;
import net.minecraft.world.level.tile.Tile;

public class TntRenderer extends EntityRenderer<PrimedTnt> {
    private TileRenderer tileRenderer = new TileRenderer();

    public TntRenderer() {
    }

    public void render(PrimedTnt tnt, double x, double y, double z, float rot, float a) {
        RenderSystem.pushMatrix();
        RenderSystem.translate((float)x, (float)y, (float)z);
        if (tnt.life - a + 1.0F < 10.0F) {
            float g = 1.0F - (tnt.life - a + 1.0F) / 10.0F;
            if (g < 0.0F) {
                g = 0.0F;
            }

            if (g > 1.0F) {
                g = 1.0F;
            }

            g *= g;
            g *= g;
            float s = 1.0F + g * 0.3F;
            RenderSystem.scale(s, s, s);
        }

        float br = (1.0F - (tnt.life - a + 1.0F) / 100.0F) * 0.8F;
        this.bindBlockAtlas();
        WorldLight.forEntity(tnt, a);
        this.tileRenderer.renderTile(Tile.tnt, 0);
        float flash = tnt.getFlash(a);
        if (flash > 0.0F) {
            // White for a moment every half second, coming on and going off quickly (PrimedTnt.getFlash).
            RenderSystem.disableTexture();
            RenderSystem.disableLighting();
            RenderSystem.enableBlend();
            RenderSystem.blendFunc(770, 772);
            RenderSystem.color(1.0F, 1.0F, 1.0F, br * flash);
            // The flash shines by itself, whatever the light.
            boolean lit = WorldLight.suspend();
            this.tileRenderer.renderTile(Tile.tnt, 0);
            WorldLight.resume(lit);
            RenderSystem.color(1.0F, 1.0F, 1.0F, 1.0F);
            RenderSystem.disableBlend();
            RenderSystem.enableLighting();
            RenderSystem.enableTexture();
        }

        RenderSystem.popMatrix();
    }
}
