package net.minecraft.client.renderer.entity;

import net.minecraft.client.model.HumanoidModel;
import net.minecraft.client.renderer.TileRenderer;
import net.minecraft.client.renderer.gpu.RenderSystem;
import net.minecraft.world.entity.Mob;
import net.minecraft.world.item.Item;
import net.minecraft.world.item.ItemInstance;
import net.minecraft.world.level.tile.Tile;

public class HumanoidMobRenderer<T extends Mob> extends MobRenderer<T> {
    protected HumanoidModel humanoidModel;

    public HumanoidMobRenderer(HumanoidModel humanoidModel) {
        super(humanoidModel);
        this.humanoidModel = humanoidModel;
    }

    protected void additionalRendering(Mob mob, float a) {
        ItemInstance item = mob.getCarriedItem();
        if (item != null) {
            RenderSystem.pushMatrix();
            this.humanoidModel.arm0.translateTo(0.0625F);
            RenderSystem.translate(-0.0625F, 0.4375F, 0.0625F);
            if (item.id < 256 && TileRenderer.canRender(Tile.tiles[item.id].getRenderShape())) {
                float s = 0.5F;
                RenderSystem.translate(0.0F, 0.1875F, -0.3125F);
                s *= 0.75F;
                RenderSystem.rotate(20.0F, 1.0F, 0.0F, 0.0F);
                RenderSystem.rotate(45.0F, 0.0F, 1.0F, 0.0F);
                RenderSystem.scale(s, -s, s);
            } else if (Item.items[item.id].isHandEquipped()) {
                float s = 0.625F;
                RenderSystem.translate(0.0F, 0.1875F, 0.0F);
                RenderSystem.scale(s, -s, s);
                RenderSystem.rotate(-100.0F, 1.0F, 0.0F, 0.0F);
                RenderSystem.rotate(45.0F, 0.0F, 1.0F, 0.0F);
            } else {
                float s = 0.375F;
                RenderSystem.translate(0.25F, 0.1875F, -0.1875F);
                RenderSystem.scale(s, s, s);
                RenderSystem.rotate(60.0F, 0.0F, 0.0F, 1.0F);
                RenderSystem.rotate(-90.0F, 1.0F, 0.0F, 0.0F);
                RenderSystem.rotate(20.0F, 0.0F, 0.0F, 1.0F);
            }

            this.entityRenderDispatcher.itemInHandRenderer.renderItem(mob, item);
            RenderSystem.popMatrix();
        }
    }
}
