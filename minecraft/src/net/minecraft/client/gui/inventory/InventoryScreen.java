package net.minecraft.client.gui.inventory;

import net.minecraft.client.Lighting;
import net.minecraft.client.gui.AchievementScreen;
import net.minecraft.client.gui.Button;
import net.minecraft.client.gui.StatisticsScreen;
import net.minecraft.client.renderer.entity.EntityRenderDispatcher;
import net.minecraft.client.renderer.gpu.RenderSystem;
import net.minecraft.locale.I18n;
import net.minecraft.stats.Achievements;
import net.minecraft.world.entity.player.Player;

public class InventoryScreen extends AbstractContainerScreen {
    private float xMouse;
    private float yMouse;

    public InventoryScreen(Player player) {
        super(player.inventoryMenu);
        this.passEvents = true;
        player.awardStat(Achievements.openInventory, 1);
    }

    public void init() {
        this.buttons.clear();
    }

    protected void renderLabels() {
        this.font.draw(I18n.get("container.crafting"), 86, 16, 4210752);
    }

    public void render(int xm, int ym, float a) {
        super.render(xm, ym, a);
        this.xMouse = xm;
        this.yMouse = ym;
    }

    protected void renderBg(float a) {
        int tex = this.minecraft.textures.loadTexture("/gui/inventory.png");
        RenderSystem.color(1.0F, 1.0F, 1.0F, 1.0F);
        this.minecraft.textures.bind(tex);
        int xo = (this.width - this.imageWidth) / 2;
        int yo = (this.height - this.imageHeight) / 2;
        this.blit(xo, yo, 0, 0, this.imageWidth, this.imageHeight);
        RenderSystem.pushMatrix();
        RenderSystem.translate(xo + 51, yo + 75, 50.0F);
        float ss = 30.0F;
        RenderSystem.scale(-ss, ss, ss);
        RenderSystem.rotate(180.0F, 0.0F, 0.0F, 1.0F);
        float oybr = this.minecraft.player.yBodyRot;
        float oyr = this.minecraft.player.yRot;
        float oxr = this.minecraft.player.xRot;
        float xd = xo + 51 - this.xMouse;
        float yd = yo + 75 - 50 - this.yMouse;
        RenderSystem.rotate(135.0F, 0.0F, 1.0F, 0.0F);
        Lighting.turnOn();
        RenderSystem.rotate(-135.0F, 0.0F, 1.0F, 0.0F);
        RenderSystem.rotate(-((float)Math.atan(yd / 40.0F)) * 20.0F, 1.0F, 0.0F, 0.0F);
        this.minecraft.player.yBodyRot = (float)Math.atan(xd / 40.0F) * 20.0F;
        this.minecraft.player.yRot = (float)Math.atan(xd / 40.0F) * 40.0F;
        this.minecraft.player.xRot = -((float)Math.atan(yd / 40.0F)) * 20.0F;
        this.minecraft.player.minBrightness = 1.0F;
        RenderSystem.translate(0.0F, this.minecraft.player.heightOffset, 0.0F);
        EntityRenderDispatcher.instance.playerRotY = 180.0F;
        EntityRenderDispatcher.instance.render(this.minecraft.player, 0.0, 0.0, 0.0, 0.0F, 1.0F);
        this.minecraft.player.minBrightness = 0.0F;
        this.minecraft.player.yBodyRot = oybr;
        this.minecraft.player.yRot = oyr;
        this.minecraft.player.xRot = oxr;
        RenderSystem.popMatrix();
        Lighting.turnOff();
    }

    protected void buttonClicked(Button button) {
        if (button.id == 0) {
            this.minecraft.setScreen(new AchievementScreen(this.minecraft.stats));
        }

        if (button.id == 1) {
            this.minecraft.setScreen(new StatisticsScreen(this, this.minecraft.stats));
        }
    }
}
