package net.minecraft.client.renderer.entity;

import net.minecraft.client.model.Model;
import net.minecraft.client.renderer.gpu.RenderSystem;
import net.minecraft.world.entity.animal.Squid;

public class SquidRenderer extends MobRenderer<Squid> {
    public SquidRenderer(Model model) {
        super(model);
    }

    public void render(Squid mob, double x, double y, double z, float rot, float a) {
        super.render(mob, x, y, z, rot, a);
    }

    protected void setupRotations(Squid mob, float bob, float bodyRot, float a) {
        float bodyXRot = mob.xBodyRotO + (mob.xBodyRot - mob.xBodyRotO) * a;
        float bodyZRot = mob.zBodyRotO + (mob.zBodyRot - mob.zBodyRotO) * a;
        RenderSystem.translate(0.0F, 0.5F, 0.0F);
        RenderSystem.rotate(180.0F - bodyRot, 0.0F, 1.0F, 0.0F);
        RenderSystem.rotate(bodyXRot, 1.0F, 0.0F, 0.0F);
        RenderSystem.rotate(bodyZRot, 0.0F, 1.0F, 0.0F);
        RenderSystem.translate(0.0F, -1.2F, 0.0F);
    }

    protected void scale(Squid mob, float a) {
    }

    protected float getBob(Squid mob, float a) {
        return mob.oldTentacleAngle + (mob.tentacleAngle - mob.oldTentacleAngle) * a;
    }
}
