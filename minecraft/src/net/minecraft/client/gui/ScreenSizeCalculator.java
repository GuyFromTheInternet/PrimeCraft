package net.minecraft.client.gui;

import net.minecraft.client.Options;

public class ScreenSizeCalculator {
    private int w;
    private int h;
    public double exactWidth;
    public double exactHeight;
    public int scale;

    public ScreenSizeCalculator(Options options, int width, int height) {
        this.w = width;
        this.h = height;
        this.scale = 1;
        int maxScale = options.guiScale;
        if (maxScale == 0) {
            maxScale = 1000;
        }

        while (this.scale < maxScale && this.w / (this.scale + 1) >= 320 && this.h / (this.scale + 1) >= 240) {
            this.scale++;
        }

        this.exactWidth = (double)this.w / this.scale;
        this.exactHeight = (double)this.h / this.scale;
        this.w = (int)Math.ceil(this.exactWidth);
        this.h = (int)Math.ceil(this.exactHeight);
    }

    public int getWidth() {
        return this.w;
    }

    public int getHeight() {
        return this.h;
    }
}
