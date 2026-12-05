package net.minecraft.client.particle;

import net.minecraft.client.renderer.Tesselator;
import net.minecraft.client.renderer.Textures;
import net.minecraft.client.renderer.gpu.RenderSystem;
import net.minecraft.world.level.Level;
import util.Mth;

public class FootstepParticle extends Particle {
    private int stepAge = 0;
    private int stepLifetime = 0;
    private Textures textures;

    public FootstepParticle(Textures textures, Level level, double x, double y, double z) {
        super(level, x, y, z, 0.0, 0.0, 0.0);
        this.textures = textures;
        this.xd = this.yd = this.zd = 0.0;
        this.stepLifetime = 200;
        // It has faded out by its end.
        this.endTicks = 0;
    }

    public void render(Tesselator t, float a, float xa, float ya, float za, float xa2, float za2) {
        float time = (this.stepAge + a) / this.stepLifetime;
        time *= time;
        float alpha = 2.0F - time * 2.0F;
        if (alpha > 1.0F) {
            alpha = 1.0F;
        }

        alpha *= 0.2F;
        RenderSystem.disableLighting();
        float r = 0.125F;
        float xx = (float)(this.x - xOff);
        float y = (float)(this.y - yOff);
        float zz = (float)(this.z - zOff);
        int light = this.level.getLightColor(Mth.floor(this.x), Mth.floor(this.y), Mth.floor(this.z), 0);
        this.textures.bind(this.textures.loadTexture("/misc/footprint.png"));
        RenderSystem.enableBlend();
        RenderSystem.blendFunc(770, 771);
        t.begin();
        t.tex2(light);
        t.color(1.0F, 1.0F, 1.0F, alpha);
        t.vertexUV(xx - r, y, zz + r, 0.0, 1.0);
        t.vertexUV(xx + r, y, zz + r, 1.0, 1.0);
        t.vertexUV(xx + r, y, zz - r, 1.0, 0.0);
        t.vertexUV(xx - r, y, zz - r, 0.0, 0.0);
        t.end();
        RenderSystem.disableBlend();
        RenderSystem.enableLighting();
    }

    public void tick() {
        this.stepAge++;
        if (this.stepAge == this.stepLifetime) {
            this.remove();
        }
    }

    public int getParticleTexture() {
        return 3;
    }
}
