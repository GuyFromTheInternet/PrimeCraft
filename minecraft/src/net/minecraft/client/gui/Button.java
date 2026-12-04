package net.minecraft.client.gui;

import net.minecraft.client.Minecraft;
import org.lwjgl.opengl.GL11;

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
            GL11.glColor4f(1.0F, 1.0F, 1.0F, 1.0F);
            boolean hovered = xm >= this.x && ym >= this.y && xm < this.x + this.w && ym < this.y + this.h;
            String sprite = SPRITES_BY_Y_IMAGE[this.getYImage(hovered)];
            // The left half of the button comes from the sprite's left edge and the right half from its right edge.
            this.blitSprite(minecraft.textures, sprite, 200, 20, 0, 0, this.x, this.y, this.w / 2, this.h);
            this.blitSprite(minecraft.textures, sprite, 200, 20, 200 - this.w / 2, 0, this.x + this.w / 2, this.y, this.w / 2, this.h);
            this.renderBg(minecraft, xm, ym);
            if (!this.active) {
                this.drawCenteredString(font, this.msg, this.x + this.w / 2, this.y + (this.h - 8) / 2, -6250336);
            } else if (hovered) {
                this.drawCenteredString(font, this.msg, this.x + this.w / 2, this.y + (this.h - 8) / 2, 16777120);
            } else {
                this.drawCenteredString(font, this.msg, this.x + this.w / 2, this.y + (this.h - 8) / 2, 14737632);
            }
        }
    }

    protected void renderBg(Minecraft minecraft, int xm, int ym) {
    }

    public void released(int mx, int my) {
    }

    public boolean clicked(Minecraft minecraft, int mx, int my) {
        return this.active && mx >= this.x && my >= this.y && mx < this.x + this.w && my < this.y + this.h;
    }
}
