package net.minecraft.client.renderer.entity;

import java.util.Random;
import net.minecraft.client.renderer.Tesselator;
import net.minecraft.client.renderer.WorldLight;
import net.minecraft.client.renderer.gpu.RenderSystem;
import net.minecraft.world.entity.Lightning;

public class LightningRenderer extends EntityRenderer<Lightning> {
    public void render(Lightning lightning, double x, double y, double z, float rot, float a) {
        Tesselator t = Tesselator.instance;
        // The bolt shines by itself.
        boolean lit = WorldLight.suspend();
        RenderSystem.disableTexture();
        RenderSystem.disableLighting();
        RenderSystem.enableBlend();
        RenderSystem.blendFunc(770, 1);
        double[] xOffs = new double[8];
        double[] zOffs = new double[8];
        double xOff = 0.0;
        double zOff = 0.0;
        Random random2 = new Random(lightning.shapeSeed);

        for (int i = 7; i >= 0; i--) {
            xOffs[i] = xOff;
            zOffs[i] = zOff;
            xOff += random2.nextInt(11) - 5;
            zOff += random2.nextInt(11) - 5;
        }

        for (int j = 0; j < 4; j++) {
            Random random = new Random(lightning.shapeSeed);

            for (int k = 0; k < 3; k++) {
                int hs = 7;
                int ht = 0;
                if (k > 0) {
                    hs = 7 - k;
                }

                if (k > 0) {
                    ht = hs - 2;
                }

                double xo0 = xOffs[hs] - xOff;
                double zo0 = zOffs[hs] - zOff;

                for (int l = hs; l >= ht; l--) {
                    double xo1 = xo0;
                    double zo1 = zo0;
                    if (k == 0) {
                        xo0 += random.nextInt(11) - 5;
                        zo0 += random.nextInt(11) - 5;
                    } else {
                        xo0 += random.nextInt(31) - 15;
                        zo0 += random.nextInt(31) - 15;
                    }

                    t.begin(5);
                    float br = 0.5F;
                    t.color(0.9F * br, 0.9F * br, 1.0F * br, 0.3F);
                    double rr1 = 0.1 + j * 0.2;
                    if (k == 0) {
                        rr1 *= l * 0.1 + 1.0;
                    }

                    double rr2 = 0.1 + j * 0.2;
                    if (k == 0) {
                        rr2 *= (l - 1) * 0.1 + 1.0;
                    }

                    for (int i = 0; i < 5; i++) {
                        double xx1 = x + 0.5 - rr1;
                        double zz1 = z + 0.5 - rr1;
                        if (i == 1 || i == 2) {
                            xx1 += rr1 * 2.0;
                        }

                        if (i == 2 || i == 3) {
                            zz1 += rr1 * 2.0;
                        }

                        double xx2 = x + 0.5 - rr2;
                        double zz2 = z + 0.5 - rr2;
                        if (i == 1 || i == 2) {
                            xx2 += rr2 * 2.0;
                        }

                        if (i == 2 || i == 3) {
                            zz2 += rr2 * 2.0;
                        }

                        t.vertex(xx2 + xo0, y + l * 16, zz2 + zo0);
                        t.vertex(xx1 + xo1, y + (l + 1) * 16, zz1 + zo1);
                    }

                    t.end();
                }
            }
        }

        RenderSystem.disableBlend();
        RenderSystem.enableLighting();
        RenderSystem.enableTexture();
        WorldLight.resume(lit);
    }
}
