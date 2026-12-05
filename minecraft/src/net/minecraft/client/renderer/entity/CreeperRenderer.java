package net.minecraft.client.renderer.entity;

import net.minecraft.client.model.CreeperModel;
import net.minecraft.client.model.Model;
import net.minecraft.client.renderer.gpu.RenderSystem;
import net.minecraft.world.entity.monster.Creeper;
import util.Mth;

public class CreeperRenderer extends MobRenderer<Creeper> {
    private Model armorModel = new CreeperModel(2.0F);

    public CreeperRenderer() {
        super(new CreeperModel());
    }

    protected void scale(Creeper mob, float a) {
        Creeper creeper = mob;
        float g = creeper.getSwelling(a);
        float wobble = 1.0F + Mth.sin(g * 100.0F) * g * 0.01F;
        if (g < 0.0F) {
            g = 0.0F;
        }

        if (g > 1.0F) {
            g = 1.0F;
        }

        g *= g;
        g *= g;
        float s = (1.0F + g * 0.4F) * wobble;
        float hs = (1.0F + g * 0.1F) / wobble;
        RenderSystem.scale(s, hs, s);
    }

    protected int getOverlayColor(Creeper mob, float a) {
        Creeper creeper = mob;
        float step = creeper.getSwelling(a);
        // White every other moment as it swells, coming on and going off quickly (Creeper.getFlash).
        int _a = (int)(step * 0.2F * creeper.getFlash(a) * 255.0F);
        if (_a < 0) {
            _a = 0;
        }

        if (_a > 255) {
            _a = 255;
        }

        short r = 255;
        short g = 255;
        short b = 255;
        return _a << 24 | r << 16 | g << 8 | b;
    }

    protected boolean prepareArmor(Creeper mob, int layer, float a) {
        if (mob.isPowered()) {
            if (layer == 1) {
                float time = mob.tickCount + a;
                this.bindTexture("/armor/power.png");
                RenderSystem.matrixMode(RenderSystem.TEXTURE);
                RenderSystem.loadIdentity();
                float uo = time * 0.01F;
                float vo = time * 0.01F;
                RenderSystem.translate(uo, vo, 0.0F);
                this.setArmor(this.armorModel);
                RenderSystem.matrixMode(RenderSystem.MODELVIEW);
                RenderSystem.enableBlend();
                float br = 0.5F;
                RenderSystem.color(br, br, br, 1.0F);
                RenderSystem.disableLighting();
                RenderSystem.blendFunc(1, 1);
                return true;
            }

            if (layer == 2) {
                RenderSystem.matrixMode(RenderSystem.TEXTURE);
                RenderSystem.loadIdentity();
                RenderSystem.matrixMode(RenderSystem.MODELVIEW);
                RenderSystem.enableLighting();
                RenderSystem.disableBlend();
            }
        }

        return false;
    }

    protected boolean prepareArmorOverlay(Creeper mob, int layer, float a) {
        return false;
    }
}
