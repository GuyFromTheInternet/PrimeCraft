package net.minecraft.client.renderer.entity;

import java.util.Random;
import net.minecraft.client.renderer.Tesselator;
import net.minecraft.world.entity.Painting;
import org.lwjgl.opengl.GL11;
import util.Mth;

public class PaintingRenderer extends EntityRenderer<Painting> {
    private Random random = new Random();

    public void render(Painting painting, double x, double y, double z, float rot, float a) {
        this.random.setSeed(187L);
        GL11.glPushMatrix();
        GL11.glTranslatef((float)x, (float)y, (float)z);
        GL11.glRotatef(rot, 0.0F, 1.0F, 0.0F);
        GL11.glEnable(32826);
        Painting.Motive motive = painting.motive;
        float s = 0.0625F;
        GL11.glScalef(s, s, s);
        this.renderPainting(painting, motive);
        GL11.glDisable(32826);
        GL11.glPopMatrix();
    }

    /**
     * Draws the painting in 16x16 pixel pieces, each lit by the block it is in: first all fronts, textured with the
     * motive's own image (/textures/painting/&lt;name&gt;.png), then the backs and edges, textured with
     * /textures/painting/back.png.
     */
    private void renderPainting(Painting painting, Painting.Motive motive) {
        int w = motive.w;
        int h = motive.h;
        float xx0 = -w / 2.0F;
        float yy0 = -h / 2.0F;
        float z0 = -0.5F;
        float z1 = 0.5F;
        Tesselator t = Tesselator.instance;
        this.bindTexture("/textures/painting/" + motive.getTextureName() + ".png");

        for (int xs = 0; xs < w / 16; xs++) {
            for (int ys = 0; ys < h / 16; ys++) {
                float x0 = xx0 + (xs + 1) * 16;
                float x1 = xx0 + xs * 16;
                float y0 = yy0 + (ys + 1) * 16;
                float y1 = yy0 + ys * 16;
                this.setBrightness(painting, (x0 + x1) / 2.0F, (y0 + y1) / 2.0F);
                float fu0 = (float)(w - xs * 16) / w;
                float fu1 = (float)(w - (xs + 1) * 16) / w;
                float fv0 = (float)(h - ys * 16) / h;
                float fv1 = (float)(h - (ys + 1) * 16) / h;
                t.begin();
                t.normal(0.0F, 0.0F, -1.0F);
                t.vertexUV(x0, y1, z0, fu1, fv0);
                t.vertexUV(x1, y1, z0, fu0, fv0);
                t.vertexUV(x1, y0, z0, fu0, fv1);
                t.vertexUV(x0, y0, z0, fu1, fv1);
                t.end();
            }
        }

        this.bindTexture("/textures/painting/back.png");
        // The back shows the whole back texture; the top and bottom edges show its first row of pixels and the
        // sides its first column. They sample just inside its border, so this holds at any resolution.
        float edge = 1.0E-4F;

        for (int xs = 0; xs < w / 16; xs++) {
            for (int ys = 0; ys < h / 16; ys++) {
                float x0 = xx0 + (xs + 1) * 16;
                float x1 = xx0 + xs * 16;
                float y0 = yy0 + (ys + 1) * 16;
                float y1 = yy0 + ys * 16;
                this.setBrightness(painting, (x0 + x1) / 2.0F, (y0 + y1) / 2.0F);
                t.begin();
                t.normal(0.0F, 0.0F, 1.0F);
                t.vertexUV(x0, y0, z1, 0.0, 0.0);
                t.vertexUV(x1, y0, z1, 1.0, 0.0);
                t.vertexUV(x1, y1, z1, 1.0, 1.0);
                t.vertexUV(x0, y1, z1, 0.0, 1.0);
                t.normal(0.0F, -1.0F, 0.0F);
                t.vertexUV(x0, y0, z0, 0.0, edge);
                t.vertexUV(x1, y0, z0, 1.0, edge);
                t.vertexUV(x1, y0, z1, 1.0, edge);
                t.vertexUV(x0, y0, z1, 0.0, edge);
                t.normal(0.0F, 1.0F, 0.0F);
                t.vertexUV(x0, y1, z1, 0.0, edge);
                t.vertexUV(x1, y1, z1, 1.0, edge);
                t.vertexUV(x1, y1, z0, 1.0, edge);
                t.vertexUV(x0, y1, z0, 0.0, edge);
                t.normal(-1.0F, 0.0F, 0.0F);
                t.vertexUV(x0, y0, z1, edge, 0.0);
                t.vertexUV(x0, y1, z1, edge, 1.0);
                t.vertexUV(x0, y1, z0, edge, 1.0);
                t.vertexUV(x0, y0, z0, edge, 0.0);
                t.normal(1.0F, 0.0F, 0.0F);
                t.vertexUV(x1, y0, z0, edge, 0.0);
                t.vertexUV(x1, y1, z0, edge, 1.0);
                t.vertexUV(x1, y1, z1, edge, 1.0);
                t.vertexUV(x1, y0, z1, edge, 0.0);
                t.end();
            }
        }
    }

    private void setBrightness(Painting painting, float ss, float ya) {
        int x = Mth.floor(painting.x);
        int y = Mth.floor(painting.y + ya / 16.0F);
        int z = Mth.floor(painting.z);
        if (painting.dir == 0) {
            x = Mth.floor(painting.x + ss / 16.0F);
        }

        if (painting.dir == 1) {
            z = Mth.floor(painting.z - ss / 16.0F);
        }

        if (painting.dir == 2) {
            x = Mth.floor(painting.x - ss / 16.0F);
        }

        if (painting.dir == 3) {
            z = Mth.floor(painting.z + ss / 16.0F);
        }

        float br = this.entityRenderDispatcher.level.getBrightness(x, y, z);
        GL11.glColor3f(br, br, br);
    }
}
