package net.minecraft.client.gui;

import net.minecraft.client.renderer.Tesselator;
import net.minecraft.client.renderer.Textures;
import net.minecraft.client.renderer.gpu.RenderSystem;
import net.minecraft.client.renderer.texture.Icon;

public class GuiComponent {
    protected float blitOffset = 0.0F;

    protected void fillRow(int x0, int x1, int y, int col) {
        if (x1 < x0) {
            int tmp = x0;
            x0 = x1;
            x1 = tmp;
        }

        this.fill(x0, y, x1 + 1, y + 1, col);
    }

    protected void fillColumn(int x, int y0, int y1, int col) {
        if (y1 < y0) {
            int tmp = y0;
            y0 = y1;
            y1 = tmp;
        }

        this.fill(x, y0 + 1, x + 1, y1, col);
    }

    protected void fill(int x0, int y0, int x1, int y1, int col) {
        if (x0 < x1) {
            int tmp = x0;
            x0 = x1;
            x1 = tmp;
        }

        if (y0 < y1) {
            int col2 = y0;
            y0 = y1;
            y1 = col2;
        }

        float a = (col >> 24 & 0xFF) / 255.0F;
        float r = (col >> 16 & 0xFF) / 255.0F;
        float g = (col >> 8 & 0xFF) / 255.0F;
        float b = (col & 0xFF) / 255.0F;
        Tesselator t = Tesselator.instance;
        RenderSystem.enableBlend();
        RenderSystem.disableTexture();
        RenderSystem.blendFunc(770, 771);
        RenderSystem.color(r, g, b, a);
        t.begin();
        t.vertex(x0, y1, 0.0);
        t.vertex(x1, y1, 0.0);
        t.vertex(x1, y0, 0.0);
        t.vertex(x0, y0, 0.0);
        t.end();
        RenderSystem.enableTexture();
        RenderSystem.disableBlend();
    }

    protected void fillGradient(int x0, int y0, int x1, int y1, int col1, int col2) {
        float a1 = (col1 >> 24 & 0xFF) / 255.0F;
        float r1 = (col1 >> 16 & 0xFF) / 255.0F;
        float g1 = (col1 >> 8 & 0xFF) / 255.0F;
        float b1 = (col1 & 0xFF) / 255.0F;
        float a2 = (col2 >> 24 & 0xFF) / 255.0F;
        float r2 = (col2 >> 16 & 0xFF) / 255.0F;
        float g2 = (col2 >> 8 & 0xFF) / 255.0F;
        float b2 = (col2 & 0xFF) / 255.0F;
        RenderSystem.disableTexture();
        RenderSystem.enableBlend();
        RenderSystem.disableAlphaTest();
        RenderSystem.blendFunc(770, 771);
        Tesselator t = Tesselator.instance;
        t.begin();
        t.color(r1, g1, b1, a1);
        t.vertex(x1, y0, 0.0);
        t.vertex(x0, y0, 0.0);
        t.color(r2, g2, b2, a2);
        t.vertex(x0, y1, 0.0);
        t.vertex(x1, y1, 0.0);
        t.end();
        RenderSystem.disableBlend();
        RenderSystem.enableAlphaTest();
        RenderSystem.enableTexture();
    }

    public void drawCenteredString(Font font, String str, int x, int y, int color) {
        font.drawShadow(str, x - font.width(str) / 2, y, color);
    }

    public void drawString(Font font, String str, int x, int y, int color) {
        font.drawShadow(str, x, y, color);
    }

    /** GUI sprites are one image each: {@code /textures/gui/sprites/<name>.png}. */
    public static final String SPRITES = "/textures/gui/sprites/";

    /** Draws the whole GUI sprite {@code name} as a {@code w} by {@code h} rectangle at (x, y). */
    public void blitSprite(Textures textures, String name, int x, int y, int w, int h) {
        this.blitImage(textures, SPRITES + name + ".png", w, h, 0, 0, x, y, w, h);
    }

    /**
     * Draws the part (u, v, w, h) of the GUI sprite {@code name} at (x, y). The part is measured in GUI pixels of a
     * sprite that is {@code spriteW} by {@code spriteH} GUI pixels, whatever the resolution of its image file.
     */
    public void blitSprite(Textures textures, String name, int spriteW, int spriteH, int u, int v, int x, int y, int w, int h) {
        this.blitImage(textures, SPRITES + name + ".png", spriteW, spriteH, u, v, x, y, w, h);
    }

    /**
     * Draws the part (u, v, w, h) of the image file {@code path}, which is {@code imageW} by {@code imageH} GUI pixels
     * (its real size may differ), at (x, y).
     */
    public void blitImage(Textures textures, String path, int imageW, int imageH, int u, int v, int x, int y, int w, int h) {
        textures.bind(textures.loadTexture(path));
        float u0 = (float)u / imageW;
        float u1 = (float)(u + w) / imageW;
        float v0 = (float)v / imageH;
        float v1 = (float)(v + h) / imageH;
        Tesselator t = Tesselator.instance;
        t.begin();
        t.vertexUV(x + 0, y + h, this.blitOffset, u0, v1);
        t.vertexUV(x + w, y + h, this.blitOffset, u1, v1);
        t.vertexUV(x + w, y + 0, this.blitOffset, u1, v0);
        t.vertexUV(x + 0, y + 0, this.blitOffset, u0, v0);
        t.end();
    }

    /** Draws all of {@code icon}, which must be in the bound texture, as a {@code w} by {@code h} rectangle. */
    public void blitIcon(int x, int y, Icon icon, int w, int h) {
        Tesselator t = Tesselator.instance;
        t.begin();
        t.vertexUV(x + 0, y + h, this.blitOffset, icon.getU0(), icon.getV1());
        t.vertexUV(x + w, y + h, this.blitOffset, icon.getU1(), icon.getV1());
        t.vertexUV(x + w, y + 0, this.blitOffset, icon.getU1(), icon.getV0());
        t.vertexUV(x + 0, y + 0, this.blitOffset, icon.getU0(), icon.getV0());
        t.end();
    }

    public void blit(int x, int y, int sx, int sy, int w, int h) {
        float us = 0.00390625F;
        float vs = 0.00390625F;
        Tesselator t = Tesselator.instance;
        t.begin();
        t.vertexUV(x + 0, y + h, this.blitOffset, (sx + 0) * us, (sy + h) * vs);
        t.vertexUV(x + w, y + h, this.blitOffset, (sx + w) * us, (sy + h) * vs);
        t.vertexUV(x + w, y + 0, this.blitOffset, (sx + w) * us, (sy + 0) * vs);
        t.vertexUV(x + 0, y + 0, this.blitOffset, (sx + 0) * us, (sy + 0) * vs);
        t.end();
    }
}
