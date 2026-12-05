package net.minecraft.client.renderer.ptexture;

import net.minecraft.client.renderer.texture.Icon;
import net.minecraft.world.level.tile.Tile;

public class FireTexture extends DynamicTexture {
    protected float[] current = new float[320];
    protected float[] next = new float[320];

    private final int layer;

    public FireTexture(int layer) {
        this.layer = layer;
    }

    public Icon getTargetIcon() {
        return Tile.fire.getLayerIcon(this.layer);
    }

    public void restart(long seed) {
        super.restart(seed);
        clear(this.current, this.next);
    }

    public void tick() {
        for (int x = 0; x < 16; x++) {
            for (int y = 0; y < 20; y++) {
                int count = 18;
                float pow = this.current[x + (y + 1) % 20 * 16] * count;

                for (int xx = x - 1; xx <= x + 1; xx++) {
                    for (int yy = y; yy <= y + 1; yy++) {
                        int xi = xx;
                        int yi = yy;
                        if (xi >= 0 && yi >= 0 && xi < 16 && yi < 20) {
                            pow += this.current[xi + yi * 16];
                        }

                        count++;
                    }
                }

                this.next[x + y * 16] = pow / (count * 1.06F);
                if (y >= 19) {
                    this.next[x + y * 16] = (float)(this.random.nextDouble() * this.random.nextDouble() * this.random.nextDouble() * 4.0 + this.random.nextDouble() * 0.1F + 0.2F);
                }
            }
        }

        float[] tmp = this.next;
        this.next = this.current;
        this.current = tmp;

        for (int i = 0; i < 256; i++) {
            float pow = this.current[i] * 1.8F;
            if (pow > 1.0F) {
                pow = 1.0F;
            }

            if (pow < 0.0F) {
                pow = 0.0F;
            }

            float pp = pow;
            int r = (int)(pp * 155.0F + 100.0F);
            int g = (int)(pp * pp * 255.0F);
            int b = (int)(pp * pp * pp * pp * pp * pp * pp * pp * pp * pp * 255.0F);
            short a = 255;
            if (pp < 0.5F) {
                a = 0;
            }

            pp = (pp - 0.5F) * 2.0F;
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
