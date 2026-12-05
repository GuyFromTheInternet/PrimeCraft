package net.minecraft.client.gui.inventory;

import net.minecraft.client.renderer.Textures;
import net.minecraft.client.renderer.gpu.RenderSystem;
import net.minecraft.locale.I18n;
import net.minecraft.world.entity.player.Inventory;
import net.minecraft.world.inventory.FurnaceMenu;
import net.minecraft.world.level.tile.entity.FurnaceTileEntity;

public class FurnaceScreen extends AbstractContainerScreen {
    private FurnaceTileEntity furnace;

    public FurnaceScreen(Inventory inventory, FurnaceTileEntity furnace) {
        super(new FurnaceMenu(inventory, furnace));
        this.furnace = furnace;
    }

    protected void renderLabels() {
        this.font.draw(I18n.get("container.furnace"), 60, 6, 4210752);
        this.font.draw(I18n.get("container.inventory"), 8, this.imageHeight - 96 + 2, 4210752);
    }

    protected void renderBg(float a) {
        RenderSystem.color(1.0F, 1.0F, 1.0F, 1.0F);
        int xo = (this.width - this.imageWidth) / 2;
        int yo = (this.height - this.imageHeight) / 2;
        Textures textures = this.minecraft.textures;
        this.blitImage(textures, "/textures/gui/container/furnace.png", this.imageWidth, this.imageHeight, 0, 0, xo, yo, this.imageWidth, this.imageHeight);
        if (this.furnace.isLit()) {
            // The flame burns down: only its lower p + 2 rows are drawn.
            int p = this.furnace.getLitProgress(12);
            this.blitSprite(textures, "container/furnace/lit_progress", 14, 14, 0, 12 - p, xo + 56, yo + 36 + 12 - p, 14, p + 2);
        }

        int p = this.furnace.getBurnProgress(24);
        this.blitSprite(textures, "container/furnace/burn_progress", 24, 16, 0, 0, xo + 79, yo + 34, p + 1, 16);
    }
}
