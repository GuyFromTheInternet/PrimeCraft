package net.minecraft.client.renderer.entity;

import net.minecraft.client.model.Model;
import net.minecraft.client.renderer.WorldLight;
import net.minecraft.client.renderer.gpu.RenderSystem;
import net.minecraft.world.entity.animal.Sheep;

public class SheepRenderer extends MobRenderer<Sheep> {
    public SheepRenderer(Model model, Model armor) {
        super(model);
        this.setArmor(armor);
    }

    protected boolean prepareArmor(Sheep sheep, int layer, float a) {
        if (layer == 0 && !sheep.isSheared()) {
            this.bindTexture("/mob/sheep_fur.png");
            WorldLight.forEntity(sheep, a);
            int color = sheep.getColor();
            RenderSystem.color(Sheep.COLOR[color][0], Sheep.COLOR[color][1], Sheep.COLOR[color][2]);
            return true;
        } else {
            return false;
        }
    }
}
