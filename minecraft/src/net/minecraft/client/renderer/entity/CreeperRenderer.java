package net.minecraft.client.renderer.entity;

import net.minecraft.client.model.CreeperModel;
import net.minecraft.client.model.Model;
import net.minecraft.world.entity.monster.Creeper;
import org.lwjgl.opengl.GL11;
import util.Mth;

public class CreeperRenderer extends MobRenderer<Creeper> {
    private Model armorModel = new CreeperModel(2.0F);

    public CreeperRenderer() {
        super(new CreeperModel(), 0.5F);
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
        GL11.glScalef(s, hs, s);
    }

    protected int getOverlayColor(Creeper mob, float br, float a) {
        Creeper creeper = mob;
        float step = creeper.getSwelling(a);
        if ((int)(step * 10.0F) % 2 == 0) {
            return 0;
        }

        int _a = (int)(step * 0.2F * 255.0F);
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
                GL11.glMatrixMode(5890);
                GL11.glLoadIdentity();
                float uo = time * 0.01F;
                float vo = time * 0.01F;
                GL11.glTranslatef(uo, vo, 0.0F);
                this.setArmor(this.armorModel);
                GL11.glMatrixMode(5888);
                GL11.glEnable(3042);
                float br = 0.5F;
                GL11.glColor4f(br, br, br, 1.0F);
                GL11.glDisable(2896);
                GL11.glBlendFunc(1, 1);
                return true;
            }

            if (layer == 2) {
                GL11.glMatrixMode(5890);
                GL11.glLoadIdentity();
                GL11.glMatrixMode(5888);
                GL11.glEnable(2896);
                GL11.glDisable(3042);
            }
        }

        return false;
    }

    protected boolean prepareArmorOverlay(Creeper mob, int layer, float a) {
        return false;
    }
}
