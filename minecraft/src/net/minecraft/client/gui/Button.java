package net.minecraft.client.gui;

import net.minecraft.client.Minecraft;
import net.minecraft.client.renderer.gpu.RenderSystem;
import org.lwjgl.opengl.GL11C;

public class Button extends GuiComponent {
    protected int w = 200;
    protected int h = 20;
    public int x;
    public int y;
    public String msg;
    public int id;
    public boolean active = true;
    public boolean visible = true;

    public Button(int id, int x, int y, String msg) {
        this(id, x, y, 200, 20, msg);
    }

    public Button(int id, int x, int y, int w, int h, String msg) {
        this.id = id;
        this.x = x;
        this.y = y;
        this.w = w;
        this.h = h;
        this.msg = msg;
    }

    public int getWidth() {
        return this.w;
    }

    public int getHeight() {
        return this.h;
    }

    protected int getYImage(boolean hovered) {
        byte res = 1;
        if (!this.active) {
            res = 0;
        } else if (hovered) {
            res = 2;
        }

        return res;
    }

    /** The 200x20 button sprites, indexed by {@link #getYImage(boolean)}: disabled, normal, hovered. */
    private static final String[] SPRITES_BY_Y_IMAGE = new String[]{"widget/button_disabled", "widget/button", "widget/button_highlighted"};

    public void render(Minecraft minecraft, int xm, int ym) {
        if (this.visible) {
            Font font = minecraft.font;
            RenderSystem.color(1.0F, 1.0F, 1.0F, 1.0F);
            boolean hovered = xm >= this.x && ym >= this.y && xm < this.x + this.w && ym < this.y + this.h;
            String sprite = SPRITES_BY_Y_IMAGE[this.getYImage(hovered)];
            // The left half of the button comes from the sprite's left edge and the right half from its right edge.
            this.blitSprite(minecraft.textures, sprite, 200, 20, 0, 0, this.x, this.y, this.w / 2, this.h);
            this.blitSprite(minecraft.textures, sprite, 200, 20, 200 - this.w / 2, 0, this.x + this.w / 2, this.y, this.w / 2, this.h);
            this.renderBg(minecraft, xm, ym);
            if (!this.active) {
                this.drawLabel(minecraft, font, -6250336);
            } else if (hovered) {
                this.drawLabel(minecraft, font, 16777120);
            } else {
                this.drawLabel(minecraft, font, 14737632);
            }
        }
    }

    /**
     * The label, centred on the button. One too wide for it (a long name in Russian) is cut off at the button's edges and
     * slides slowly from its end to its start and back, resting a moment at each, so that all of it can be read, as
     * Minecraft 26.1 shows a long label (renderScrollingString). It slides a screen pixel at a time, so the letters keep
     * their shape.
     */
    private void drawLabel(Minecraft minecraft, Font font, int color) {
        int textY = this.y + (this.h - 8) / 2;
        int left = this.x + 2;
        int right = this.x + this.w - 2;
        int width = font.width(this.msg);
        if (width <= right - left) {
            this.drawCenteredString(font, this.msg, this.x + this.w / 2, textY, color);
            return;
        }

        int maxMove = width - (right - left);
        double time = System.nanoTime() / 1.0E9;
        double period = Math.max(maxMove * 0.5, 3.0);
        double along = Math.sin(Math.PI / 2.0 * Math.cos(Math.PI * 2.0 * (time % period) / period)) / 2.0 + 0.5;
        ScreenSizeCalculator size = new ScreenSizeCalculator(minecraft.options, minecraft.width, minecraft.height);
        int scale = size.scale;
        float shift = Math.round(along * maxMove * scale) / (float)scale;
        GL11C.glEnable(GL11C.GL_SCISSOR_TEST);
        GL11C.glScissor(left * scale, minecraft.height - (this.y + this.h) * scale, (right - left) * scale, this.h * scale);
        RenderSystem.pushMatrix();
        RenderSystem.translate(-shift, 0.0F, 0.0F);
        this.drawString(font, this.msg, left, textY, color);
        RenderSystem.popMatrix();
        GL11C.glDisable(GL11C.GL_SCISSOR_TEST);
    }

    protected void renderBg(Minecraft minecraft, int xm, int ym) {
    }

    public void released(int mx, int my) {
    }

    public boolean clicked(Minecraft minecraft, int mx, int my) {
        return this.active && mx >= this.x && my >= this.y && mx < this.x + this.w && my < this.y + this.h;
    }
}
