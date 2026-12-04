package net.minecraft.client.renderer.entity;

import net.minecraft.client.model.Model;
import net.minecraft.world.entity.animal.Wolf;

public class WolfRenderer extends MobRenderer<Wolf> {
    public WolfRenderer(Model model, float shadow) {
        super(model, shadow);
    }

    public void render(Wolf mob, double x, double y, double z, float rot, float a) {
        super.render(mob, x, y, z, rot, a);
    }

    protected float getBob(Wolf wolf, float a) {
        return wolf.getTailXRot();
    }

    protected void scale(Wolf wolf, float a) {
    }
}
