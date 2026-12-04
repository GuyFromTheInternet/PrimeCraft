package net.minecraft.client.renderer.entity;

import net.minecraft.client.renderer.Tesselator;
import net.minecraft.world.entity.projectile.Arrow;
import org.lwjgl.opengl.GL11;
import util.Mth;

public class ArrowRenderer extends EntityRenderer<Arrow> {
    public void render(Arrow arrow, double x, double y, double z, float rot, float a) {
        if (arrow.yRotO != 0.0F || arrow.xRotO != 0.0F) {
            this.bindTexture("/item/arrows.png");
            GL11.glPushMatrix();
            GL11.glTranslatef((float)x, (float)y, (float)z);
            GL11.glRotatef(arrow.yRotO + (arrow.yRot - arrow.yRotO) * a - 90.0F, 0.0F, 1.0F, 0.0F);
            GL11.glRotatef(arrow.xRotO + (arrow.xRot - arrow.xRotO) * a, 0.0F, 0.0F, 1.0F);
            Tesselator t = Tesselator.instance;
            byte type = 0;
            float u0 = 0.0F;
            float u1 = 0.5F;
            float v0 = (0 + type * 10) / 32.0F;
            float v1 = (5 + type * 10) / 32.0F;
            float u02 = 0.0F;
            float u12 = 0.15625F;
            float v02 = (5 + type * 10) / 32.0F;
            float v12 = (10 + type * 10) / 32.0F;
            float ss = 0.05625F;
            GL11.glEnable(32826);
            float shake = arrow.shakeTime - a;
            if (shake > 0.0F) {
                float pow = -Mth.sin(shake * 3.0F) * shake;
                GL11.glRotatef(pow, 0.0F, 0.0F, 1.0F);
            }

            GL11.glRotatef(45.0F, 1.0F, 0.0F, 0.0F);
            GL11.glScalef(ss, ss, ss);
            GL11.glTranslatef(-4.0F, 0.0F, 0.0F);
            GL11.glNormal3f(ss, 0.0F, 0.0F);
            t.begin();
            t.vertexUV(-7.0, -2.0, -2.0, u02, v02);
            t.vertexUV(-7.0, -2.0, 2.0, u12, v02);
            t.vertexUV(-7.0, 2.0, 2.0, u12, v12);
            t.vertexUV(-7.0, 2.0, -2.0, u02, v12);
            t.end();
            GL11.glNormal3f(-ss, 0.0F, 0.0F);
            t.begin();
            t.vertexUV(-7.0, 2.0, -2.0, u02, v02);
            t.vertexUV(-7.0, 2.0, 2.0, u12, v02);
            t.vertexUV(-7.0, -2.0, 2.0, u12, v12);
            t.vertexUV(-7.0, -2.0, -2.0, u02, v12);
            t.end();

            for (int i = 0; i < 4; i++) {
                GL11.glRotatef(90.0F, 1.0F, 0.0F, 0.0F);
                GL11.glNormal3f(0.0F, 0.0F, ss);
                t.begin();
                t.vertexUV(-8.0, -2.0, 0.0, u0, v0);
                t.vertexUV(8.0, -2.0, 0.0, u1, v0);
                t.vertexUV(8.0, 2.0, 0.0, u1, v1);
                t.vertexUV(-8.0, 2.0, 0.0, u0, v1);
                t.end();
            }

            GL11.glDisable(32826);
            GL11.glPopMatrix();
        }
    }
}
