package net.minecraft.client.renderer.entity;

import net.minecraft.client.model.Model;
import net.minecraft.client.renderer.gpu.RenderSystem;
import net.minecraft.world.entity.monster.Slime;

public class SlimeRenderer extends MobRenderer<Slime> {
    private Model armor;

    public SlimeRenderer(Model model, Model armor) {
        super(model);
        this.armor = armor;
    }

    protected boolean prepareArmor(Slime slime, int layer, float a) {
        if (layer == 0) {
            this.setArmor(this.armor);
            RenderSystem.enableBlend();
            RenderSystem.blendFunc(770, 771);
            return true;
        }

        if (layer == 1) {
            RenderSystem.disableBlend();
            RenderSystem.color(1.0F, 1.0F, 1.0F, 1.0F);
        }

        return false;
    }

    protected void scale(Slime slime, float a) {
        int size = slime.getSize();
        float ss = (slime.oSquish + (slime.squish - slime.oSquish) * a) / (size * 0.5F + 1.0F);
        float w = 1.0F / (ss + 1.0F);
        float s = size;
        RenderSystem.scale(w * s, 1.0F / w * s, w * s);
    }
}
