package net.minecraft.client.renderer;

import net.minecraft.client.Minecraft;
import net.minecraft.client.renderer.gpu.RenderSystem;
import net.minecraft.world.entity.Mob;
import util.Mth;

/**
 * The clouds: b1.7.3's clouds, coloured by the time of day (gold and pink underneath at sunrise and
 * sunset, grey-blue by moonlight), lit from inside by lightning, carried by the wind, and with a lower, darker deck of
 * storm cloud drifting faster beneath them while it rains.
 */
public class CloudRenderer {
    /** How far below the clouds the storm deck drifts: low enough to read as a second layer, above most hills. */
    private static final float STORM_DECK_BELOW = 8.0F;

    private final Minecraft mc;
    private final Textures textures;
    private final float[] side = new float[3];
    private final float[] end = new float[3];

    public CloudRenderer(Minecraft mc, Textures textures) {
        this.mc = mc;
        this.textures = textures;
    }

    public void render(float a) {
        Atmosphere atm = this.mc.gameRenderer.atmosphere;
        float height = this.mc.level.dimension.getCloudHeight();
        RenderSystem.bindTexture(this.textures.loadTexture("/environment/clouds.png"));
        RenderSystem.enableBlend();
        RenderSystem.blendFunc(770, 771);
        RenderSystem.disableCull();
        boolean fancy = this.mc.options.fancyGraphics;
        if (atm.stormAlpha > 0.01F) {
            // The storm deck is further from the sky's light: drawn first, beneath the clouds above it.
            double dx = atm.cloudOffsetX * 1.6 + 517.0;
            double dz = atm.cloudOffsetZ * 1.6 + 1231.0;
            if (fancy) {
                this.renderFancy(a, height - STORM_DECK_BELOW, dx, dz, atm.stormTop, atm.stormBottom, atm.stormAlpha);
            } else {
                this.renderFlat(a, height - STORM_DECK_BELOW, dx, dz, atm.stormBottom, atm.stormAlpha);
            }
        }

        if (fancy) {
            this.renderFancy(a, height, atm.cloudOffsetX, atm.cloudOffsetZ, atm.cloudTop, atm.cloudBottom, atm.cloudAlpha);
        } else {
            float[] c = this.side;
            for (int i = 0; i < 3; i++) {
                c[i] = Atmosphere.mix(atm.cloudBottom[i], atm.cloudTop[i], 0.6F);
            }

            this.renderFlat(a, height, atm.cloudOffsetX, atm.cloudOffsetZ, c, atm.cloudAlpha);
        }

        RenderSystem.color(1.0F, 1.0F, 1.0F, 1.0F);
        RenderSystem.disableBlend();
        RenderSystem.enableCull();
    }

    /** Fast graphics: the clouds as one flat layer, as b1.7.3 draws them. */
    private void renderFlat(float a, float height, double driftX, double driftZ, float[] c, float alpha) {
        Mob camera = this.mc.cameraTargetPlayer;
        float yOffs = (float)(camera.yOld + (camera.y - camera.yOld) * a);
        byte s = 32;
        int d = 256 / s;
        Tesselator t = Tesselator.instance;
        float scale = 4.8828125E-4F;
        double xo = camera.xo + (camera.x - camera.xo) * a + driftX;
        double zo = camera.zo + (camera.z - camera.zo) * a + driftZ;
        int xOffs = Mth.floor(xo / 2048.0);
        int zOffs = Mth.floor(zo / 2048.0);
        xo -= xOffs * 2048;
        zo -= zOffs * 2048;
        float yy = height - yOffs + 0.33F;
        float uo = (float)(xo * scale);
        float vo = (float)(zo * scale);
        t.begin();
        this.color(t, c, 1.0F, alpha);

        for (int xx = -s * d; xx < s * d; xx += s) {
            for (int zz = -s * d; zz < s * d; zz += s) {
                t.vertexUV(xx + 0, yy, zz + s, (xx + 0) * scale + uo, (zz + s) * scale + vo);
                t.vertexUV(xx + s, yy, zz + s, (xx + s) * scale + uo, (zz + s) * scale + vo);
                t.vertexUV(xx + s, yy, zz + 0, (xx + s) * scale + uo, (zz + 0) * scale + vo);
                t.vertexUV(xx + 0, yy, zz + 0, (xx + 0) * scale + uo, (zz + 0) * scale + vo);
            }
        }

        t.end();
    }

    /** Fancy graphics: the clouds as blocks, as b1.7.3 draws them, with their tops and undersides coloured apart. */
    private void renderFancy(float a, float height, double driftX, double driftZ, float[] top, float[] bottom, float alpha) {
        Mob camera = this.mc.cameraTargetPlayer;
        float yOffs = (float)(camera.yOld + (camera.y - camera.yOld) * a);
        Tesselator t = Tesselator.instance;
        float ss = 12.0F;
        float h = 4.0F;
        double xo = (camera.xo + (camera.x - camera.xo) * a + driftX) / ss;
        double zo = (camera.zo + (camera.z - camera.zo) * a + driftZ) / ss + 0.33F;
        float yy = height - yOffs + 0.33F;
        int xOffs = Mth.floor(xo / 2048.0);
        int zOffs = Mth.floor(zo / 2048.0);
        xo -= xOffs * 2048;
        zo -= zOffs * 2048;
        float scale = 0.00390625F;
        float uo = Mth.floor(xo) * scale;
        float vo = Mth.floor(zo) * scale;
        float xoffs = (float)(xo - Mth.floor(xo));
        float zoffs = (float)(zo - Mth.floor(zo));
        byte D = 8;
        byte radius = 3;
        float e = 9.765625E-4F;
        for (int i = 0; i < 3; i++) {
            this.side[i] = Atmosphere.mix(bottom[i], top[i], 0.75F);
            this.end[i] = Atmosphere.mix(bottom[i], top[i], 0.55F);
        }

        RenderSystem.pushMatrix();
        RenderSystem.scale(ss, 1.0F, ss);

        for (int pass = 0; pass < 2; pass++) {
            if (pass == 0) {
                RenderSystem.colorMask(false, false, false, false);
            } else if (this.mc.options.anaglyph3d) {
                if (GameRenderer.anaglyphEye == 0) {
                    RenderSystem.colorMask(false, true, true, true);
                } else {
                    RenderSystem.colorMask(true, false, false, true);
                }
            } else {
                RenderSystem.colorMask(true, true, true, true);
            }

            for (int xPos = -radius + 1; xPos <= radius; xPos++) {
                for (int zPos = -radius + 1; zPos <= radius; zPos++) {
                    t.begin();
                    float xx = xPos * D;
                    float zz = zPos * D;
                    float xp = xx - xoffs;
                    float zp = zz - zoffs;
                    if (yy > -h - 1.0F) {
                        this.color(t, bottom, 1.0F, alpha);
                        t.normal(0.0F, -1.0F, 0.0F);
                        t.vertexUV(xp + 0.0F, yy + 0.0F, zp + D, (xx + 0.0F) * scale + uo, (zz + D) * scale + vo);
                        t.vertexUV(xp + D, yy + 0.0F, zp + D, (xx + D) * scale + uo, (zz + D) * scale + vo);
                        t.vertexUV(xp + D, yy + 0.0F, zp + 0.0F, (xx + D) * scale + uo, (zz + 0.0F) * scale + vo);
                        t.vertexUV(xp + 0.0F, yy + 0.0F, zp + 0.0F, (xx + 0.0F) * scale + uo, (zz + 0.0F) * scale + vo);
                    }

                    if (yy <= h + 1.0F) {
                        this.color(t, top, 1.0F, alpha);
                        t.normal(0.0F, 1.0F, 0.0F);
                        t.vertexUV(xp + 0.0F, yy + h - e, zp + D, (xx + 0.0F) * scale + uo, (zz + D) * scale + vo);
                        t.vertexUV(xp + D, yy + h - e, zp + D, (xx + D) * scale + uo, (zz + D) * scale + vo);
                        t.vertexUV(xp + D, yy + h - e, zp + 0.0F, (xx + D) * scale + uo, (zz + 0.0F) * scale + vo);
                        t.vertexUV(xp + 0.0F, yy + h - e, zp + 0.0F, (xx + 0.0F) * scale + uo, (zz + 0.0F) * scale + vo);
                    }

                    this.color(t, this.side, 1.0F, alpha);
                    if (xPos > -1) {
                        t.normal(-1.0F, 0.0F, 0.0F);

                        for (int i = 0; i < D; i++) {
                            t.vertexUV(xp + i + 0.0F, yy + 0.0F, zp + D, (xx + i + 0.5F) * scale + uo, (zz + D) * scale + vo);
                            t.vertexUV(xp + i + 0.0F, yy + h, zp + D, (xx + i + 0.5F) * scale + uo, (zz + D) * scale + vo);
                            t.vertexUV(xp + i + 0.0F, yy + h, zp + 0.0F, (xx + i + 0.5F) * scale + uo, (zz + 0.0F) * scale + vo);
                            t.vertexUV(xp + i + 0.0F, yy + 0.0F, zp + 0.0F, (xx + i + 0.5F) * scale + uo, (zz + 0.0F) * scale + vo);
                        }
                    }

                    if (xPos <= 1) {
                        t.normal(1.0F, 0.0F, 0.0F);

                        for (int i = 0; i < D; i++) {
                            t.vertexUV(xp + i + 1.0F - e, yy + 0.0F, zp + D, (xx + i + 0.5F) * scale + uo, (zz + D) * scale + vo);
                            t.vertexUV(xp + i + 1.0F - e, yy + h, zp + D, (xx + i + 0.5F) * scale + uo, (zz + D) * scale + vo);
                            t.vertexUV(xp + i + 1.0F - e, yy + h, zp + 0.0F, (xx + i + 0.5F) * scale + uo, (zz + 0.0F) * scale + vo);
                            t.vertexUV(xp + i + 1.0F - e, yy + 0.0F, zp + 0.0F, (xx + i + 0.5F) * scale + uo, (zz + 0.0F) * scale + vo);
                        }
                    }

                    this.color(t, this.end, 1.0F, alpha);
                    if (zPos > -1) {
                        t.normal(0.0F, 0.0F, -1.0F);

                        for (int i = 0; i < D; i++) {
                            t.vertexUV(xp + 0.0F, yy + h, zp + i + 0.0F, (xx + 0.0F) * scale + uo, (zz + i + 0.5F) * scale + vo);
                            t.vertexUV(xp + D, yy + h, zp + i + 0.0F, (xx + D) * scale + uo, (zz + i + 0.5F) * scale + vo);
                            t.vertexUV(xp + D, yy + 0.0F, zp + i + 0.0F, (xx + D) * scale + uo, (zz + i + 0.5F) * scale + vo);
                            t.vertexUV(xp + 0.0F, yy + 0.0F, zp + i + 0.0F, (xx + 0.0F) * scale + uo, (zz + i + 0.5F) * scale + vo);
                        }
                    }

                    if (zPos <= 1) {
                        t.normal(0.0F, 0.0F, 1.0F);

                        for (int i = 0; i < D; i++) {
                            t.vertexUV(xp + 0.0F, yy + h, zp + i + 1.0F - e, (xx + 0.0F) * scale + uo, (zz + i + 0.5F) * scale + vo);
                            t.vertexUV(xp + D, yy + h, zp + i + 1.0F - e, (xx + D) * scale + uo, (zz + i + 0.5F) * scale + vo);
                            t.vertexUV(xp + D, yy + 0.0F, zp + i + 1.0F - e, (xx + D) * scale + uo, (zz + i + 0.5F) * scale + vo);
                            t.vertexUV(xp + 0.0F, yy + 0.0F, zp + i + 1.0F - e, (xx + 0.0F) * scale + uo, (zz + i + 0.5F) * scale + vo);
                        }
                    }

                    t.end();
                }
            }
        }

        RenderSystem.popMatrix();
    }

    private void color(Tesselator t, float[] c, float scale, float alpha) {
        float r = c[0] * scale;
        float g = c[1] * scale;
        float b = c[2] * scale;
        if (this.mc.options.anaglyph3d) {
            float rr = (r * 30.0F + g * 59.0F + b * 11.0F) / 100.0F;
            float gg = (r * 30.0F + g * 70.0F) / 100.0F;
            float bb = (r * 30.0F + b * 70.0F) / 100.0F;
            r = rr;
            g = gg;
            b = bb;
        }

        t.color(Math.min(r, 1.0F), Math.min(g, 1.0F), Math.min(b, 1.0F), alpha);
    }
}
