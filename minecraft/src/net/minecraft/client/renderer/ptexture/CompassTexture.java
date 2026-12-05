package net.minecraft.client.renderer.ptexture;

import net.minecraft.client.renderer.texture.Icon;
import net.minecraft.Pos;
import net.minecraft.client.Minecraft;
import net.minecraft.world.item.Item;

public class CompassTexture extends DynamicTexture {
    private Minecraft mc;
    private int[] raw = new int[256];
    private double rot;
    private double rota;

    public CompassTexture(Minecraft mc) {
        super(ITEMS);
        this.mc = mc;
        readImage16("/textures/items/compass.png", this.raw);
    }

    public Icon getTargetIcon() {
        return Item.compass.getIcon(0);
    }

    public void restart(long seed) {
        super.restart(seed);
        this.rot = 0.0;
        this.rota = 0.0;
    }

    public void tick() {
        for (int i = 0; i < 256; i++) {
            int a = this.raw[i] >> 24 & 0xFF;
            int r = this.raw[i] >> 16 & 0xFF;
            int g = this.raw[i] >> 8 & 0xFF;
            int b = this.raw[i] >> 0 & 0xFF;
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

        double rott = 0.0;
        if (this.mc.level != null && this.mc.player != null) {
            Pos sharedSpawnPos = this.mc.level.getSharedSpawnPos();
            double xa = sharedSpawnPos.x - this.mc.player.x;
            double za = sharedSpawnPos.z - this.mc.player.z;
            rott = (this.mc.player.yRot - 90.0F) * Math.PI / 180.0 - Math.atan2(za, xa);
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

        for (int d = -4; d <= 4; d++) {
            int x = (int)(8.5 + cos * d * 0.3);
            int y = (int)(7.5 - sin * d * 0.3 * 0.5);
            int i = y * 16 + x;
            int r = 100;
            int g = 100;
            int b = 100;
            short a = 255;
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

        for (int d = -8; d <= 16; d++) {
            int x = (int)(8.5 + sin * d * 0.3);
            int y = (int)(7.5 + cos * d * 0.3 * 0.5);
            int i = y * 16 + x;
            int r = d >= 0 ? 255 : 100;
            int g = d >= 0 ? 20 : 100;
            int b = d >= 0 ? 20 : 100;
            short a = 255;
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
