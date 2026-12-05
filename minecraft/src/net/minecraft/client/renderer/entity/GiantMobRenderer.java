package net.minecraft.client.renderer.entity;

import net.minecraft.client.model.Model;
import net.minecraft.client.renderer.gpu.RenderSystem;
import net.minecraft.world.entity.monster.Giant;

public class GiantMobRenderer extends MobRenderer<Giant> {
    private float scale;

    public GiantMobRenderer(Model model, float scale) {
        super(model);
        this.scale = scale;
    }

    protected void scale(Giant mob, float a) {
        RenderSystem.scale(this.scale, this.scale, this.scale);
    }
}
