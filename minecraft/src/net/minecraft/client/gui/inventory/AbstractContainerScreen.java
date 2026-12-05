package net.minecraft.client.gui.inventory;

import net.minecraft.client.Lighting;
import net.minecraft.client.gui.Screen;
import net.minecraft.client.locale.Language;
import net.minecraft.client.platform.Keyboard;
import net.minecraft.client.renderer.entity.ItemRenderer;
import net.minecraft.client.renderer.gpu.RenderSystem;
import net.minecraft.client.renderer.texture.Icon;
import net.minecraft.world.entity.player.Inventory;
import net.minecraft.world.inventory.AbstractContainerMenu;
import net.minecraft.world.inventory.Slot;
import net.minecraft.world.item.ItemInstance;
import org.lwjgl.glfw.GLFW;

public abstract class AbstractContainerScreen extends Screen {
    private static ItemRenderer itemRenderer = new ItemRenderer();
    protected int imageWidth = 176;
    protected int imageHeight = 166;
    public AbstractContainerMenu menu;

    public AbstractContainerScreen(AbstractContainerMenu menu) {
        this.menu = menu;
    }

    public void init() {
        super.init();
        this.minecraft.player.containerMenu = this.menu;
    }

    public void render(int xm, int ym, float a) {
        this.renderBackground();
        int xo = (this.width - this.imageWidth) / 2;
        int yo = (this.height - this.imageHeight) / 2;
        this.renderBg(a);
        RenderSystem.pushMatrix();
        RenderSystem.rotate(120.0F, 1.0F, 0.0F, 0.0F);
        Lighting.turnOn();
        RenderSystem.popMatrix();
        RenderSystem.pushMatrix();
        RenderSystem.translate(xo, yo, 0.0F);
        RenderSystem.color(1.0F, 1.0F, 1.0F, 1.0F);
        Slot slot = null;

        for (int i = 0; i < this.menu.slots.size(); i++) {
            Slot slot2 = this.menu.slots.get(i);
            this.renderSlot(slot2);
            if (this.isHovering(slot2, xm, ym)) {
                slot = slot2;
                RenderSystem.disableLighting();
                RenderSystem.disableDepthTest();
                int x0 = slot2.x;
                int y0 = slot2.y;
                this.fillGradient(x0, y0, x0 + 16, y0 + 16, -2130706433, -2130706433);
                RenderSystem.enableLighting();
                RenderSystem.enableDepthTest();
            }
        }

        Inventory inventory = this.minecraft.player.inventory;
        if (inventory.getCarried() != null) {
            RenderSystem.translate(0.0F, 0.0F, 32.0F);
            itemRenderer.renderGuiItem(this.font, this.minecraft.textures, inventory.getCarried(), xm - xo - 8, ym - yo - 8);
            itemRenderer.renderGuiItemDecorations(this.font, this.minecraft.textures, inventory.getCarried(), xm - xo - 8, ym - yo - 8);
        }

        Lighting.turnOff();
        RenderSystem.disableLighting();
        RenderSystem.disableDepthTest();
        this.renderLabels();
        if (inventory.getCarried() == null && slot != null && slot.hasItem()) {
            String str = ("" + Language.getInstance().getElementName(slot.getItem().getDescriptionId())).trim();
            if (str.length() > 0) {
                int x = xm - xo + 12;
                int y = ym - yo - 12;
                int w = this.font.width(str);
                this.fillGradient(x - 3, y - 3, x + w + 3, y + 8 + 3, -1073741824, -1073741824);
                this.font.drawShadow(str, x, y, -1);
            }
        }

        RenderSystem.popMatrix();
        super.render(xm, ym, a);
        RenderSystem.enableLighting();
        RenderSystem.enableDepthTest();
    }

    protected void renderLabels() {
    }

    protected abstract void renderBg(float a);

    private void renderSlot(Slot slot) {
        int x = slot.x;
        int y = slot.y;
        ItemInstance item = slot.getItem();
        if (item == null) {
            Icon icon = slot.getNoItemIcon();
            if (icon != null) {
                RenderSystem.disableLighting();
                this.minecraft.textures.bindItemAtlas();
                this.blitIcon(x, y, icon, 16, 16);
                RenderSystem.enableLighting();
                return;
            }
        }

        itemRenderer.renderGuiItem(this.font, this.minecraft.textures, item, x, y);
        itemRenderer.renderGuiItemDecorations(this.font, this.minecraft.textures, item, x, y);
    }

    /** The GUI x coordinate of the container image's left edge; slot positions are relative to it. */
    public int getLeftPos() {
        return (this.width - this.imageWidth) / 2;
    }

    /** The GUI y coordinate of the container image's top edge; slot positions are relative to it. */
    public int getTopPos() {
        return (this.height - this.imageHeight) / 2;
    }

    private Slot findSlot(int x, int y) {
        for (int i = 0; i < this.menu.slots.size(); i++) {
            Slot slot = this.menu.slots.get(i);
            if (this.isHovering(slot, x, y)) {
                return slot;
            }
        }

        return null;
    }

    private boolean isHovering(Slot slot, int xm, int ym) {
        int xo = (this.width - this.imageWidth) / 2;
        int yo = (this.height - this.imageHeight) / 2;
        xm -= xo;
        ym -= yo;
        return xm >= slot.x - 1 && xm < slot.x + 16 + 1 && ym >= slot.y - 1 && ym < slot.y + 16 + 1;
    }

    protected void mouseClicked(int x, int y, int buttonNum) {
        super.mouseClicked(x, y, buttonNum);
        if (buttonNum == 0 || buttonNum == 1) {
            Slot slot = this.findSlot(x, y);
            int xo = (this.width - this.imageWidth) / 2;
            int yo = (this.height - this.imageHeight) / 2;
            boolean clickedOutside = x < xo || y < yo || x >= xo + this.imageWidth || y >= yo + this.imageHeight;
            int slotNum = -1;
            if (slot != null) {
                slotNum = slot.index;
            }

            if (clickedOutside) {
                slotNum = -999;
            }

            if (slotNum != -1) {
                boolean shiftDown = slotNum != -999 && Keyboard.isShiftDown();
                this.minecraft.gameMode.handleInventoryMouseClick(this.menu.containerId, slotNum, buttonNum, shiftDown, this.minecraft.player);
            }
        }
    }

    protected void mouseReleased(int x, int y, int buttonNum) {
        if (buttonNum == 0) {
        }
    }

    protected void keyPressed(char eventCharacter, int eventKey) {
        if (eventKey == GLFW.GLFW_KEY_ESCAPE || eventKey == this.minecraft.options.keyInventory.key) {
            this.minecraft.player.closeContainer();
        }
    }

    public void removed() {
        if (this.minecraft.player != null) {
            this.minecraft.gameMode.handleCloseInventory(this.menu.containerId, this.minecraft.player);
        }
    }

    public boolean isPauseScreen() {
        return false;
    }

    public void tick() {
        super.tick();
        if (!this.minecraft.player.isAlive() || this.minecraft.player.removed) {
            this.minecraft.player.closeContainer();
        }
    }
}
