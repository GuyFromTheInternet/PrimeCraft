package net.minecraft.client.renderer.entity;

import net.minecraft.client.particle.ParticleSprites;
import net.minecraft.client.renderer.Tesselator;
import net.minecraft.client.renderer.gpu.RenderSystem;
import net.minecraft.client.renderer.texture.Icon;
import net.minecraft.world.entity.projectile.FishingHook;
import net.minecraft.world.phys.Vec3;
import util.Mth;

public class FishingHookRenderer extends EntityRenderer<FishingHook> {
    public void render(FishingHook hook, double x, double y, double z, float rot, float a) {
        RenderSystem.pushMatrix();
        RenderSystem.translate((float)x, (float)y, (float)z);
        RenderSystem.scale(0.5F, 0.5F, 0.5F);
        this.bindParticleAtlas();
        Tesselator t = Tesselator.instance;
        Icon hookSprite = ParticleSprites.fishingHook;
        float u0 = hookSprite.getU0();
        float u1 = hookSprite.getU1();
        float v0 = hookSprite.getV0();
        float v1 = hookSprite.getV1();
        float r = 1.0F;
        float xo = 0.5F;
        float yo = 0.5F;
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
        if (hook.owner != null) {
            float rr = (hook.owner.yRotO + (hook.owner.yRot - hook.owner.yRotO) * a) * (float) Math.PI / 180.0F;
            double ss = Mth.sin(rr);
            double cc = Mth.cos(rr);
            float swing = hook.owner.getAttackAnim(a);
            float swing2 = Mth.sin(Mth.sqrt(swing) * (float) Math.PI);
            Vec3 handOffset = Vec3.newTemp(-0.5, 0.03, 0.8);
            handOffset.xRot(-(hook.owner.xRotO + (hook.owner.xRot - hook.owner.xRotO) * a) * (float) Math.PI / 180.0F);
            handOffset.yRot(-(hook.owner.yRotO + (hook.owner.yRot - hook.owner.yRotO) * a) * (float) Math.PI / 180.0F);
            handOffset.yRot(swing2 * 0.5F);
            handOffset.xRot(-swing2 * 0.7F);
            double xp = hook.owner.xo + (hook.owner.x - hook.owner.xo) * a + handOffset.x;
            double yp = hook.owner.yo + (hook.owner.y - hook.owner.yo) * a + handOffset.y;
            double zp = hook.owner.zo + (hook.owner.z - hook.owner.zo) * a + handOffset.z;
            if (this.entityRenderDispatcher.options.thirdPersonView) {
                rr = (hook.owner.yBodyRotO + (hook.owner.yBodyRot - hook.owner.yBodyRotO) * a) * (float) Math.PI / 180.0F;
                ss = Mth.sin(rr);
                cc = Mth.cos(rr);
                xp = hook.owner.xo + (hook.owner.x - hook.owner.xo) * a - cc * 0.35 - ss * 0.85;
                yp = hook.owner.yo + (hook.owner.y - hook.owner.yo) * a - 0.45;
                zp = hook.owner.zo + (hook.owner.z - hook.owner.zo) * a - ss * 0.35 + cc * 0.85;
            }

            double xh = hook.xo + (hook.x - hook.xo) * a;
            double yh = hook.yo + (hook.y - hook.yo) * a + 0.25;
            double zh = hook.zo + (hook.z - hook.zo) * a;
            double xa = (float)(xp - xh);
            double ya = (float)(yp - yh);
            double za = (float)(zp - zh);
            RenderSystem.disableTexture();
            RenderSystem.disableLighting();
            t.begin(3);
            t.color(0);
            byte steps = 16;

            for (int i = 0; i <= steps; i++) {
                float aa = (float)i / steps;
                t.vertex(x + xa * aa, y + ya * (aa * aa + aa) * 0.5 + 0.25, z + za * aa);
            }

            t.end();
            RenderSystem.enableLighting();
            RenderSystem.enableTexture();
        }
    }
}
