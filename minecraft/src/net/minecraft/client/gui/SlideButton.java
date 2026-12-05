package net.minecraft.client.gui;

import net.minecraft.client.Minecraft;
import net.minecraft.client.Options;
import net.minecraft.client.renderer.gpu.RenderSystem;

public class SlideButton extends Button {
    public float value = 1.0F;
    public boolean sliding = false;
    private Options.Option option = null;

    public SlideButton(int id, int x, int y, Options.Option option, String msg, float value) {
        super(id, x, y, 150, 20, msg);
        this.option = option;
        this.value = value;
    }

    protected int getYImage(boolean hovered) {
        return 0;
    }

    protected void renderBg(Minecraft minecraft, int xm, int ym) {
        if (this.visible) {
            if (this.sliding) {
                this.value = (float)(xm - (this.x + 4)) / (this.w - 8);
                if (this.value < 0.0F) {
                    this.value = 0.0F;
                }

                if (this.value > 1.0F) {
                    this.value = 1.0F;
                }

                minecraft.options.set(this.option, this.value);
                this.msg = minecraft.options.getMessage(this.option);
                // An option of a few steps holds the handle at the step it is on.
                this.value = minecraft.options.getProgressValue(this.option);
            }

            RenderSystem.color(1.0F, 1.0F, 1.0F, 1.0F);
            this.blitSprite(minecraft.textures, "widget/button", 200, 20, 0, 0, this.x + (int)(this.value * (this.w - 8)), this.y, 4, 20);
            this.blitSprite(minecraft.textures, "widget/button", 200, 20, 196, 0, this.x + (int)(this.value * (this.w - 8)) + 4, this.y, 4, 20);
        }
    }

    public boolean clicked(Minecraft minecraft, int mx, int my) {
        if (super.clicked(minecraft, mx, my)) {
            this.value = (float)(mx - (this.x + 4)) / (this.w - 8);
            if (this.value < 0.0F) {
                this.value = 0.0F;
            }

            if (this.value > 1.0F) {
                this.value = 1.0F;
            }

            minecraft.options.set(this.option, this.value);
            this.msg = minecraft.options.getMessage(this.option);
            this.value = minecraft.options.getProgressValue(this.option);
            this.sliding = true;
            return true;
        } else {
            return false;
        }
    }

    public void released(int mx, int my) {
        this.sliding = false;
    }
}
