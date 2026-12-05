package net.minecraft.client.renderer.entity;

import net.minecraft.client.model.SpiderModel;
import net.minecraft.client.renderer.WorldLight;
import net.minecraft.client.renderer.gpu.RenderSystem;
import net.minecraft.world.entity.monster.Spider;
import net.minecraft.world.level.LightColor;

public class SpiderRenderer extends MobRenderer<Spider> {
    public SpiderRenderer() {
        super(new SpiderModel());
        this.setArmor(new SpiderModel());
    }

    protected float getFlipDegrees(Spider spider) {
        return 180.0F;
    }

    protected boolean prepareArmor(Spider spider, int layer, float a) {
        if (layer != 0) {
            return false;
        }

        if (layer != 0) {
            return false;
        }

        this.bindTexture("/mob/spider_eyes.png");
        // The eyes glow by themselves, and show the more the darker it is.
        float br = (1.0F - WorldLight.luminance(spider.getLightColor(1.0F))) * 0.5F;
        WorldLight.setLight(LightColor.glowing(LightColor.FULL_BRIGHT, 15));

        RenderSystem.enableBlend();
        RenderSystem.disableAlphaTest();
        RenderSystem.blendFunc(770, 771);
        RenderSystem.color(1.0F, 1.0F, 1.0F, br);
        return true;
    }
}
