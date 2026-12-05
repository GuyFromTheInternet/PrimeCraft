package net.minecraft.client.gui;

import java.util.List;
import net.minecraft.client.Minecraft;
import net.minecraft.client.platform.Mouse;
import net.minecraft.client.renderer.Tesselator;
import net.minecraft.client.renderer.gpu.RenderSystem;

public abstract class ScrolledSelectionList {
    private final Minecraft minecraft;
    private final int width;
    private final int height;
    protected final int y0;
    protected final int y1;
    private final int x1;
    private final int x0;
    protected final int itemHeight;
    private int upId;
    private int downId;
    private float yDrag = -2.0F;
    private float scrollPerDragPixel;
    private float yo;
    private int lastSelection = -1;
    private long lastSelectionTime = 0L;
    private boolean renderSelection = true;
    private boolean doRenderHeader;
    private int headerHeight;

    public ScrolledSelectionList(Minecraft minecraft, int width, int height, int y0, int y1, int itemHeight) {
        this.minecraft = minecraft;
        this.width = width;
        this.height = height;
        this.y0 = y0;
        this.y1 = y1;
        this.itemHeight = itemHeight;
        this.x0 = 0;
        this.x1 = width;
    }

    public void setRenderSelection(boolean renderSelection) {
        this.renderSelection = renderSelection;
    }

    protected void setRenderHeader(boolean renderHeader, int headerHeight) {
        this.doRenderHeader = renderHeader;
        this.headerHeight = headerHeight;
        if (!renderHeader) {
            this.headerHeight = 0;
        }
    }

    protected abstract int getNumberOfItems();

    protected abstract void selectItem(int item, boolean doubleClick);

    protected abstract boolean isSelectedItem(int item);

    protected int getMaxPosition() {
        return this.getNumberOfItems() * this.itemHeight + this.headerHeight;
    }

    protected abstract void renderBackground();

    protected abstract void renderItem(int i, int x, int y, int h, Tesselator t);

    protected void renderHeader(int x, int y, Tesselator t) {
    }

    protected void clickedHeader(int headerMouseX, int headerMouseY) {
    }

    protected void renderDecorations(int mouseX, int mouseY) {
    }

    public int getItemAtPosition(int x, int y) {
        int x0 = this.width / 2 - 110;
        int x1 = this.width / 2 + 110;
        int clickSlotPos = y - this.y0 - this.headerHeight + (int)this.yo - 4;
        int slot = clickSlotPos / this.itemHeight;
        return x >= x0 && x <= x1 && slot >= 0 && clickSlotPos >= 0 && slot < this.getNumberOfItems() ? slot : -1;
    }

    public void init(List<Button> buttons, int upId, int downId) {
        this.upId = upId;
        this.downId = downId;
    }

    private void capYPosition() {
        int max = this.getMaxPosition() - (this.y1 - this.y0 - 4);
        if (max < 0) {
            max /= 2;
        }

        if (this.yo < 0.0F) {
            this.yo = 0.0F;
        }

        if (this.yo > max) {
            this.yo = max;
        }
    }

    public void buttonClicked(Button button) {
        if (button.active) {
            if (button.id == this.upId) {
                this.yo = this.yo - this.itemHeight * 2 / 3;
                this.yDrag = -2.0F;
                this.capYPosition();
            } else if (button.id == this.downId) {
                this.yo = this.yo + this.itemHeight * 2 / 3;
                this.yDrag = -2.0F;
                this.capYPosition();
            }
        }
    }

    public void render(int xm, int ym, float a) {
        this.renderBackground();
        int itemCount = this.getNumberOfItems();
        int x = this.width / 2 + 124;
        int x2 = x + 6;
        if (Mouse.isButtonDown(0)) {
            if (this.yDrag == -1.0F) {
                boolean drag = true;
                if (ym >= this.y0 && ym <= this.y1) {
                    int xItem0 = this.width / 2 - 110;
                    int xItem1 = this.width / 2 + 110;
                    int yList = ym - this.y0 - this.headerHeight + (int)this.yo - 4;
                    int slot = yList / this.itemHeight;
                    if (xm >= xItem0 && xm <= xItem1 && slot >= 0 && yList >= 0 && slot < itemCount) {
                        boolean doubleClick = slot == this.lastSelection && System.currentTimeMillis() - this.lastSelectionTime < 250L;
                        this.selectItem(slot, doubleClick);
                        this.lastSelection = slot;
                        this.lastSelectionTime = System.currentTimeMillis();
                    } else if (xm >= xItem0 && xm <= xItem1 && yList < 0) {
                        this.clickedHeader(xm - xItem0, ym - this.y0 + (int)this.yo - 4);
                        drag = false;
                    }

                    if (xm >= x && xm <= x2) {
                        this.scrollPerDragPixel = -1.0F;
                        int max = this.getMaxPosition() - (this.y1 - this.y0 - 4);
                        if (max < 1) {
                            max = 1;
                        }

                        int barHeight = (int)((float)((this.y1 - this.y0) * (this.y1 - this.y0)) / this.getMaxPosition());
                        if (barHeight < 32) {
                            barHeight = 32;
                        }

                        if (barHeight > this.y1 - this.y0 - 8) {
                            barHeight = this.y1 - this.y0 - 8;
                        }

                        this.scrollPerDragPixel = this.scrollPerDragPixel / ((float)(this.y1 - this.y0 - barHeight) / max);
                    } else {
                        this.scrollPerDragPixel = 1.0F;
                    }

                    if (drag) {
                        this.yDrag = ym;
                    } else {
                        this.yDrag = -2.0F;
                    }
                } else {
                    this.yDrag = -2.0F;
                }
            } else if (this.yDrag >= 0.0F) {
                this.yo = this.yo - (ym - this.yDrag) * this.scrollPerDragPixel;
                this.yDrag = ym;
            }
        } else {
            this.yDrag = -1.0F;
        }

        this.capYPosition();
        RenderSystem.disableLighting();
        RenderSystem.disableFog();
        Tesselator t = Tesselator.instance;
        RenderSystem.bindTexture(this.minecraft.textures.loadTexture("/gui/background.png"));
        RenderSystem.color(1.0F, 1.0F, 1.0F, 1.0F);
        float s = 32.0F;
        t.begin();
        t.color(2105376);
        t.vertexUV(this.x0, this.y1, 0.0, this.x0 / s, (this.y1 + (int)this.yo) / s);
        t.vertexUV(this.x1, this.y1, 0.0, this.x1 / s, (this.y1 + (int)this.yo) / s);
        t.vertexUV(this.x1, this.y0, 0.0, this.x1 / s, (this.y0 + (int)this.yo) / s);
        t.vertexUV(this.x0, this.y0, 0.0, this.x0 / s, (this.y0 + (int)this.yo) / s);
        t.end();
        int rowX = this.width / 2 - 92 - 16;
        int rowBaseY = this.y0 + 4 - (int)this.yo;
        if (this.doRenderHeader) {
            this.renderHeader(rowX, rowBaseY, t);
        }

        for (int i = 0; i < itemCount; i++) {
            int y = rowBaseY + i * this.itemHeight + this.headerHeight;
            int h = this.itemHeight - 4;
            if (y <= this.y1 && y + h >= this.y0) {
                if (this.renderSelection && this.isSelectedItem(i)) {
                    int xItem0 = this.width / 2 - 110;
                    int xItem1 = this.width / 2 + 110;
                    RenderSystem.color(1.0F, 1.0F, 1.0F, 1.0F);
                    RenderSystem.disableTexture();
                    t.begin();
                    t.color(8421504);
                    t.vertexUV(xItem0, y + h + 2, 0.0, 0.0, 1.0);
                    t.vertexUV(xItem1, y + h + 2, 0.0, 1.0, 1.0);
                    t.vertexUV(xItem1, y - 2, 0.0, 1.0, 0.0);
                    t.vertexUV(xItem0, y - 2, 0.0, 0.0, 0.0);
                    t.color(0);
                    t.vertexUV(xItem0 + 1, y + h + 1, 0.0, 0.0, 1.0);
                    t.vertexUV(xItem1 - 1, y + h + 1, 0.0, 1.0, 1.0);
                    t.vertexUV(xItem1 - 1, y - 1, 0.0, 1.0, 0.0);
                    t.vertexUV(xItem0 + 1, y - 1, 0.0, 0.0, 0.0);
                    t.end();
                    RenderSystem.enableTexture();
                }

                this.renderItem(i, rowX, y, h, t);
            }
        }

        RenderSystem.disableDepthTest();
        byte d = 4;
        this.renderHoleBackground(0, this.y0, 255, 255);
        this.renderHoleBackground(this.y1, this.height, 255, 255);
        RenderSystem.enableBlend();
        RenderSystem.blendFunc(770, 771);
        RenderSystem.disableAlphaTest();
        RenderSystem.disableTexture();
        t.begin();
        t.color(0, 0);
        t.vertexUV(this.x0, this.y0 + d, 0.0, 0.0, 1.0);
        t.vertexUV(this.x1, this.y0 + d, 0.0, 1.0, 1.0);
        t.color(0, 255);
        t.vertexUV(this.x1, this.y0, 0.0, 1.0, 0.0);
        t.vertexUV(this.x0, this.y0, 0.0, 0.0, 0.0);
        t.end();
        t.begin();
        t.color(0, 255);
        t.vertexUV(this.x0, this.y1, 0.0, 0.0, 1.0);
        t.vertexUV(this.x1, this.y1, 0.0, 1.0, 1.0);
        t.color(0, 0);
        t.vertexUV(this.x1, this.y1 - d, 0.0, 1.0, 0.0);
        t.vertexUV(this.x0, this.y1 - d, 0.0, 0.0, 0.0);
        t.end();
        int max = this.getMaxPosition() - (this.y1 - this.y0 - 4);
        if (max > 0) {
            int barHeight = (this.y1 - this.y0) * (this.y1 - this.y0) / this.getMaxPosition();
            if (barHeight < 32) {
                barHeight = 32;
            }

            if (barHeight > this.y1 - this.y0 - 8) {
                barHeight = this.y1 - this.y0 - 8;
            }

            int y = (int)this.yo * (this.y1 - this.y0 - barHeight) / max + this.y0;
            if (y < this.y0) {
                y = this.y0;
            }

            t.begin();
            t.color(0, 255);
            t.vertexUV(x, this.y1, 0.0, 0.0, 1.0);
            t.vertexUV(x2, this.y1, 0.0, 1.0, 1.0);
            t.vertexUV(x2, this.y0, 0.0, 1.0, 0.0);
            t.vertexUV(x, this.y0, 0.0, 0.0, 0.0);
            t.end();
            t.begin();
            t.color(8421504, 255);
            t.vertexUV(x, y + barHeight, 0.0, 0.0, 1.0);
            t.vertexUV(x2, y + barHeight, 0.0, 1.0, 1.0);
            t.vertexUV(x2, y, 0.0, 1.0, 0.0);
            t.vertexUV(x, y, 0.0, 0.0, 0.0);
            t.end();
            t.begin();
            t.color(12632256, 255);
            t.vertexUV(x, y + barHeight - 1, 0.0, 0.0, 1.0);
            t.vertexUV(x2 - 1, y + barHeight - 1, 0.0, 1.0, 1.0);
            t.vertexUV(x2 - 1, y, 0.0, 1.0, 0.0);
            t.vertexUV(x, y, 0.0, 0.0, 0.0);
            t.end();
        }

        this.renderDecorations(xm, ym);
        RenderSystem.enableTexture();
        RenderSystem.enableAlphaTest();
        RenderSystem.disableBlend();
    }

    private void renderHoleBackground(int y0, int y1, int a0, int a1) {
        Tesselator t = Tesselator.instance;
        RenderSystem.bindTexture(this.minecraft.textures.loadTexture("/gui/background.png"));
        RenderSystem.color(1.0F, 1.0F, 1.0F, 1.0F);
        float s = 32.0F;
        t.begin();
        t.color(4210752, a1);
        t.vertexUV(0.0, y1, 0.0, 0.0, y1 / s);
        t.vertexUV(this.width, y1, 0.0, this.width / s, y1 / s);
        t.color(4210752, a0);
        t.vertexUV(this.width, y0, 0.0, this.width / s, y0 / s);
        t.vertexUV(0.0, y0, 0.0, 0.0, y0 / s);
        t.end();
    }
}
