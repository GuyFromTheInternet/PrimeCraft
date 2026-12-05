package net.minecraft.client.renderer.entity;

import net.minecraft.client.model.BoatModel;
import net.minecraft.client.model.Model;
import net.minecraft.client.renderer.gpu.RenderSystem;
import net.minecraft.world.entity.item.Boat;
import util.Mth;

public class BoatRenderer extends EntityRenderer<Boat> {
    protected Model model;

    public BoatRenderer() {
        this.model = new BoatModel();
    }

    public void render(Boat boat, double x, double y, double z, float rot, float a) {
        RenderSystem.pushMatrix();
        RenderSystem.translate((float)x, (float)y, (float)z);
        RenderSystem.rotate(180.0F - rot, 0.0F, 1.0F, 0.0F);
        float hurt = boat.hurtTime - a;
        float dmg = boat.damage - a;
        if (dmg < 0.0F) {
            dmg = 0.0F;
        }

        if (hurt > 0.0F) {
            RenderSystem.rotate(Mth.sin(hurt) * hurt * dmg / 10.0F * boat.hurtDir, 1.0F, 0.0F, 0.0F);
        }

        this.bindBlockAtlas();
        float ss = 0.75F;
        RenderSystem.scale(ss, ss, ss);
        RenderSystem.scale(1.0F / ss, 1.0F / ss, 1.0F / ss);
        this.bindTexture("/item/boat.png");
        RenderSystem.scale(-1.0F, -1.0F, 1.0F);
        this.model.render(0.0F, 0.0F, -0.1F, 0.0F, 0.0F, 0.0625F);
        RenderSystem.popMatrix();
    }
}
