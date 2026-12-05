package net.minecraft.client.renderer.entity;

import net.minecraft.client.renderer.gpu.RenderSystem;
import net.minecraft.world.entity.Entity;

public class DefaultRenderer extends EntityRenderer<Entity> {
    public void render(Entity entity, double x, double y, double z, float rot, float a) {
        RenderSystem.pushMatrix();
        render(entity.bb, x - entity.xOld, y - entity.yOld, z - entity.zOld);
        RenderSystem.popMatrix();
    }
}
