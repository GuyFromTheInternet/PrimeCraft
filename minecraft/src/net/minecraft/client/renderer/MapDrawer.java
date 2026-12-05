package net.minecraft.client.renderer;

import java.awt.image.BufferedImage;
import net.minecraft.client.Options;
import net.minecraft.client.gui.Font;
import net.minecraft.client.renderer.gpu.RenderSystem;
import net.minecraft.world.entity.player.Player;
import net.minecraft.world.level.material.MaterialTint;
import net.minecraft.world.level.storage.MapSavedData;

public class MapDrawer {
    /** Marker textures, /textures/map/decorations/<name>.png, by marker type. Other types are not drawn. */
    private static final String[] MARKER_TEXTURES = new String[]{"player", "frame", "red_marker", "blue_marker", "target_x"};
    private int[] pixels = new int[16384];
    private int textureId;
    private Options options;
    private Font font;

    public MapDrawer(Font font, Options options, Textures textures) {
        this.options = options;
        this.font = font;
        this.textureId = textures.getTexture(new BufferedImage(128, 128, 2));

        for (int i = 0; i < 16384; i++) {
            this.pixels[i] = 0;
        }
    }

    public void render(Player player, Textures textures, MapSavedData data) {
        for (int i = 0; i < 16384; i++) {
            byte col = data.colors[i];
            if (col / 4 == 0) {
                this.pixels[i] = (i + i / 128 & 1) * 8 + 16 << 24;
            } else {
                int rgb = MaterialTint.tints[col / 4].rgb;
                int shade = col & 3;
                short br = 220;
                if (shade == 2) {
                    br = 255;
                }

                if (shade == 0) {
                    br = 180;
                }

                int r = (rgb >> 16 & 0xFF) * br / 255;
                int g = (rgb >> 8 & 0xFF) * br / 255;
                int b = (rgb & 0xFF) * br / 255;
                if (this.options.anaglyph3d) {
                    int rr = (r * 30 + g * 59 + b * 11) / 100;
                    int gg = (r * 30 + g * 70) / 100;
                    int bb = (r * 30 + b * 70) / 100;
                    r = rr;
                    g = gg;
                    b = bb;
                }

                this.pixels[i] = 0xFF000000 | r << 16 | g << 8 | b;
            }
        }

        textures.loadTexture(this.pixels, 128, 128, this.textureId);
        byte x = 0;
        byte y = 0;
        Tesselator t = Tesselator.instance;
        float vo = 0.0F;
        RenderSystem.bindTexture(this.textureId);
        RenderSystem.enableBlend();
        RenderSystem.disableAlphaTest();
        t.begin();
        t.vertexUV(x + 0 + vo, y + 128 - vo, -0.01F, 0.0, 1.0);
        t.vertexUV(x + 128 - vo, y + 128 - vo, -0.01F, 1.0, 1.0);
        t.vertexUV(x + 128 - vo, y + 0 + vo, -0.01F, 1.0, 0.0);
        t.vertexUV(x + 0 + vo, y + 0 + vo, -0.01F, 0.0, 0.0);
        t.end();
        RenderSystem.enableAlphaTest();
        RenderSystem.disableBlend();
        for (MapSavedData.MapMarker marker : data.markers) {
            if (marker.type < 0 || marker.type >= MARKER_TEXTURES.length) {
                continue;
            }

            textures.bind(textures.loadTexture("/textures/map/decorations/" + MARKER_TEXTURES[marker.type] + ".png"));
            RenderSystem.pushMatrix();
            RenderSystem.translate(x + marker.x / 2.0F + 64.0F, y + marker.z / 2.0F + 64.0F, -0.02F);
            RenderSystem.rotate(marker.rotation * 360 / 16.0F, 0.0F, 0.0F, 1.0F);
            RenderSystem.scale(4.0F, 4.0F, 3.0F);
            RenderSystem.translate(-0.125F, 0.125F, 0.0F);
            float u = 0.0F;
            float v = 0.0F;
            float u1 = 1.0F;
            float v1 = 1.0F;
            t.begin();
            t.vertexUV(-1.0, 1.0, 0.0, u, v);
            t.vertexUV(1.0, 1.0, 0.0, u1, v);
            t.vertexUV(1.0, -1.0, 0.0, u1, v1);
            t.vertexUV(-1.0, -1.0, 0.0, u, v1);
            t.end();
            RenderSystem.popMatrix();
        }

        RenderSystem.pushMatrix();
        RenderSystem.translate(0.0F, 0.0F, -0.04F);
        RenderSystem.scale(1.0F, 1.0F, 1.0F);
        this.font.draw(data.id, x, y, -16777216);
        RenderSystem.popMatrix();
    }
}
