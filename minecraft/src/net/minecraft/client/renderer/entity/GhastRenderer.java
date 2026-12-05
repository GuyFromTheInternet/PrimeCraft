package net.minecraft.client.renderer.entity;

import net.minecraft.client.model.GhastModel;
import net.minecraft.client.renderer.gpu.RenderSystem;
import net.minecraft.world.entity.monster.Ghast;

public class GhastRenderer extends MobRenderer<Ghast> {
    public GhastRenderer() {
        super(new GhastModel());
    }

    protected void scale(Ghast mob, float a) {
        Ghast ghast = mob;
        float ss = (ghast.oCharge + (ghast.charge - ghast.oCharge) * a) / 20.0F;
        if (ss < 0.0F) {
            ss = 0.0F;
        }

        ss = 1.0F / (ss * ss * ss * ss * ss * 2.0F + 1.0F);
        float s = (8.0F + ss) / 2.0F;
        float hs = (8.0F + 1.0F / ss) / 2.0F;
        RenderSystem.scale(hs, s, hs);
        RenderSystem.color(1.0F, 1.0F, 1.0F, 1.0F);
    }
}
