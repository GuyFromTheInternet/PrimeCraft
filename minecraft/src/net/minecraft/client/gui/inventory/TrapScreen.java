package net.minecraft.client.gui.inventory;

import net.minecraft.client.renderer.gpu.RenderSystem;
import net.minecraft.locale.I18n;
import net.minecraft.world.entity.player.Inventory;
import net.minecraft.world.inventory.TrapMenu;
import net.minecraft.world.level.tile.entity.DispenserTileEntity;

public class TrapScreen extends AbstractContainerScreen {
    public TrapScreen(Inventory inventory, DispenserTileEntity trap) {
        super(new TrapMenu(inventory, trap));
    }

    protected void renderLabels() {
        this.font.draw(I18n.get("container.dispenser"), 60, 6, 4210752);
        this.font.draw(I18n.get("container.inventory"), 8, this.imageHeight - 96 + 2, 4210752);
    }

    protected void renderBg(float a) {
        int tex = this.minecraft.textures.loadTexture("/gui/trap.png");
        RenderSystem.color(1.0F, 1.0F, 1.0F, 1.0F);
        this.minecraft.textures.bind(tex);
        int xo = (this.width - this.imageWidth) / 2;
        int yo = (this.height - this.imageHeight) / 2;
        this.blit(xo, yo, 0, 0, this.imageWidth, this.imageHeight);
    }
}
