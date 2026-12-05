package net.minecraft.client.renderer.entity;

import net.minecraft.client.renderer.Tesselator;
import net.minecraft.client.renderer.gpu.RenderSystem;
import net.minecraft.client.renderer.texture.Icon;
import net.minecraft.world.entity.projectile.Fireball;
import net.minecraft.world.item.Item;

public class FireballRenderer extends EntityRenderer<Fireball> {
    public void render(Fireball snowball, double x, double y, double z, float rot, float a) {
        RenderSystem.pushMatrix();
        RenderSystem.translate((float)x, (float)y, (float)z);
        float s = 2.0F;
        RenderSystem.scale(s / 1.0F, s / 1.0F, s / 1.0F);
        Icon icon = Item.snowBall.getIcon(0);
        this.bindItemAtlas();
        Tesselator t = Tesselator.instance;
        float u0 = icon.getU0();
        float u1 = icon.getU1();
        float v0 = icon.getV0();
        float v1 = icon.getV1();
        float r = 1.0F;
        float xo = 0.5F;
        float yo = 0.25F;
        RenderSystem.rotate(180.0F - this.entityRenderDispatcher.playerRotY, 0.0F, 1.0F, 0.0F);
        RenderSystem.rotate(-this.entityRenderDispatcher.playerRotX, 1.0F, 0.0F, 0.0F);
        t.begin();
        t.normal(0.0F, 1.0F, 0.0F);
        t.vertexUV(0.0F - xo, 0.0F - yo, 0.0, u0, v1);
        t.vertexUV(r - xo, 0.0F - yo, 0.0, u1, v1);
        t.vertexUV(r - xo, 1.0F - yo, 0.0, u1, v0);
        t.vertexUV(0.0F - xo, 1.0F - yo, 0.0, u0, v0);
        t.end();
        RenderSystem.popMatrix();
    }
}
