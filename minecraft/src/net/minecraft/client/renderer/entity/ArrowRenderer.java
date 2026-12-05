package net.minecraft.client.renderer.entity;

import net.minecraft.client.renderer.Tesselator;
import net.minecraft.client.renderer.gpu.RenderSystem;
import net.minecraft.world.entity.projectile.Arrow;
import util.Mth;

public class ArrowRenderer extends EntityRenderer<Arrow> {
    public void render(Arrow arrow, double x, double y, double z, float rot, float a) {
        if (arrow.yRotO != 0.0F || arrow.xRotO != 0.0F) {
            this.bindTexture("/item/arrows.png");
            RenderSystem.pushMatrix();
            RenderSystem.translate((float)x, (float)y, (float)z);
            RenderSystem.rotate(arrow.yRotO + (arrow.yRot - arrow.yRotO) * a - 90.0F, 0.0F, 1.0F, 0.0F);
            RenderSystem.rotate(arrow.xRotO + (arrow.xRot - arrow.xRotO) * a, 0.0F, 0.0F, 1.0F);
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
            float shake = arrow.shakeTime - a;
            if (shake > 0.0F) {
                float pow = -Mth.sin(shake * 3.0F) * shake;
                RenderSystem.rotate(pow, 0.0F, 0.0F, 1.0F);
            }

            RenderSystem.rotate(45.0F, 1.0F, 0.0F, 0.0F);
            RenderSystem.scale(ss, ss, ss);
            RenderSystem.translate(-4.0F, 0.0F, 0.0F);
            RenderSystem.normal(ss, 0.0F, 0.0F);
            t.begin();
            t.vertexUV(-7.0, -2.0, -2.0, u02, v02);
            t.vertexUV(-7.0, -2.0, 2.0, u12, v02);
            t.vertexUV(-7.0, 2.0, 2.0, u12, v12);
            t.vertexUV(-7.0, 2.0, -2.0, u02, v12);
            t.end();
            RenderSystem.normal(-ss, 0.0F, 0.0F);
            t.begin();
            t.vertexUV(-7.0, 2.0, -2.0, u02, v02);
            t.vertexUV(-7.0, 2.0, 2.0, u12, v02);
            t.vertexUV(-7.0, -2.0, 2.0, u12, v12);
            t.vertexUV(-7.0, -2.0, -2.0, u02, v12);
            t.end();

            for (int i = 0; i < 4; i++) {
                RenderSystem.rotate(90.0F, 1.0F, 0.0F, 0.0F);
                RenderSystem.normal(0.0F, 0.0F, ss);
                t.begin();
                t.vertexUV(-8.0, -2.0, 0.0, u0, v0);
                t.vertexUV(8.0, -2.0, 0.0, u1, v0);
                t.vertexUV(8.0, 2.0, 0.0, u1, v1);
                t.vertexUV(-8.0, 2.0, 0.0, u0, v1);
                t.end();
            }

            RenderSystem.popMatrix();
        }
    }
}
