package net.minecraft.client.renderer.ptexture;

import net.minecraft.client.renderer.texture.Icon;
import net.minecraft.client.Minecraft;
import net.minecraft.world.item.Item;

public class ClockTexture extends DynamicTexture {
    private Minecraft mc;
    private int[] raw = new int[256];
    private int[] dialRaw = new int[256];
    private double rot;
    private double rota;

    public ClockTexture(Minecraft mc) {
        super(ITEMS);
        this.mc = mc;
        readImage16("/textures/items/clock.png", this.raw);
        readImage16("/misc/dial.png", this.dialRaw);
    }

    public Icon getTargetIcon() {
        return Item.clock.getIcon(0);
    }

    public void restart(long seed) {
        super.restart(seed);
        this.rot = 0.0;
        this.rota = 0.0;
    }

    public void tick() {
        double rott = 0.0;
        if (this.mc.level != null && this.mc.player != null) {
            float time = this.mc.level.getTimeOfDay(1.0F);
            rott = -time * (float) Math.PI * 2.0F;
            if (this.mc.level.dimension.foggy) {
                rott = this.random.nextDouble() * (float) Math.PI * 2.0;
            }
        }

        double rotd = rott - this.rot;

        while (rotd < -Math.PI) {
            rotd += Math.PI * 2;
        }

        while (rotd >= Math.PI) {
            rotd -= Math.PI * 2;
        }

        if (rotd < -1.0) {
            rotd = -1.0;
        }

        if (rotd > 1.0) {
            rotd = 1.0;
        }

        this.rota += rotd * 0.1;
        this.rota *= 0.8;
        this.rot = this.rot + this.rota;
        double sin = Math.sin(this.rot);
        double cos = Math.cos(this.rot);

        for (int i = 0; i < 256; i++) {
            int a = this.raw[i] >> 24 & 0xFF;
            int r = this.raw[i] >> 16 & 0xFF;
            int g = this.raw[i] >> 8 & 0xFF;
            int b = this.raw[i] >> 0 & 0xFF;
            if (r == b && g == 0 && b > 0) {
                double xo = -(i % 16 / 15.0 - 0.5);
                double yo = i / 16 / 15.0 - 0.5;
                int br = r;
                int x = (int)((xo * cos + yo * sin + 0.5) * 16.0);
                int y = (int)((yo * cos - xo * sin + 0.5) * 16.0);
                int j = (x & 15) + (y & 15) * 16;
                a = this.dialRaw[j] >> 24 & 0xFF;
                r = (this.dialRaw[j] >> 16 & 0xFF) * br / 255;
                g = (this.dialRaw[j] >> 8 & 0xFF) * br / 255;
                b = (this.dialRaw[j] >> 0 & 0xFF) * br / 255;
            }

            if (this.anaglyph3d) {
                int rr = (r * 30 + g * 59 + b * 11) / 100;
                int gg = (r * 30 + g * 70) / 100;
                int bb = (r * 30 + b * 70) / 100;
                r = rr;
                g = gg;
                b = bb;
            }

            this.pixels[i * 4 + 0] = (byte)r;
            this.pixels[i * 4 + 1] = (byte)g;
            this.pixels[i * 4 + 2] = (byte)b;
            this.pixels[i * 4 + 3] = (byte)a;
        }
    }
}
