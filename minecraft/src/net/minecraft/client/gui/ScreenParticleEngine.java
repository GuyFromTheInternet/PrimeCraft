package net.minecraft.client.gui;

import java.util.ArrayList;
import java.util.List;
import net.minecraft.client.Minecraft;
import net.minecraft.client.renderer.gpu.RenderSystem;

public class ScreenParticleEngine extends GuiComponent {
    private List<ScreenParticle> particles = new ArrayList<>();
    private Minecraft minecraft;

    public ScreenParticleEngine(Minecraft minecraft) {
        this.minecraft = minecraft;
    }

    public void tick() {
        for (int i = 0; i < this.particles.size(); i++) {
            ScreenParticle p = this.particles.get(i);
            p.saveOld();
            p.tick(this);
            if (p.removed) {
                this.particles.remove(i--);
            }
        }
    }

    public void render(float a) {
        for (int i = 0; i < this.particles.size(); i++) {
            ScreenParticle screenParticle = this.particles.get(i);
            int x = (int)(screenParticle.xo + (screenParticle.x - screenParticle.xo) * a - 4.0);
            int y = (int)(screenParticle.yo + (screenParticle.y - screenParticle.yo) * a - 4.0);
            float alpha = (float)(screenParticle.ao + (screenParticle.a - screenParticle.ao) * a);
            float r = (float)(screenParticle.ro + (screenParticle.r - screenParticle.ro) * a);
            float g = (float)(screenParticle.go + (screenParticle.g - screenParticle.go) * a);
            float b = (float)(screenParticle.bo + (screenParticle.b - screenParticle.bo) * a);
            RenderSystem.color(r, g, b, alpha);
            this.blitSprite(this.minecraft.textures, "screen_particle", x, y, 8, 8);
        }
    }
}
