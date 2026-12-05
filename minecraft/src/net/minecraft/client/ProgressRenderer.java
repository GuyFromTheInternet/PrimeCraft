package net.minecraft.client;

import net.minecraft.client.gui.ScreenSizeCalculator;
import net.minecraft.client.renderer.Tesselator;
import net.minecraft.client.renderer.gpu.RenderSystem;
import util.ProgressListener;

public class ProgressRenderer implements ProgressListener {
    private String status = "";
    private Minecraft minecraft;
    private String title = "";
    private long lastTime = System.currentTimeMillis();
    private boolean noAbort = false;

    public ProgressRenderer(Minecraft minecraft) {
        this.minecraft = minecraft;
    }

    public void progressStart(String title) {
        this.noAbort = false;
        this._progressStart(title);
    }

    public void progressStartNoAbort(String string) {
        this.noAbort = true;
        this._progressStart(this.title);
    }

    public void _progressStart(String title) {
        if (!this.minecraft.running) {
            if (!this.noAbort) {
                throw new StopGameException();
            }
        } else {
            this.title = title;
            ScreenSizeCalculator ssc = new ScreenSizeCalculator(this.minecraft.options, this.minecraft.width, this.minecraft.height);
            RenderSystem.clear(256);
            RenderSystem.matrixMode(RenderSystem.PROJECTION);
            RenderSystem.loadIdentity();
            RenderSystem.ortho(0.0, ssc.exactWidth, ssc.exactHeight, 0.0, 100.0, 300.0);
            RenderSystem.matrixMode(RenderSystem.MODELVIEW);
            RenderSystem.loadIdentity();
            RenderSystem.translate(0.0F, 0.0F, -200.0F);
        }
    }

    public void progressStage(String status) {
        if (!this.minecraft.running) {
            if (!this.noAbort) {
                throw new StopGameException();
            }
        } else {
            this.lastTime = 0L;
            this.status = status;
            this.progressStagePercentage(-1);
            this.lastTime = 0L;
        }
    }

    public void progressStagePercentage(int i) {
        if (!this.minecraft.running) {
            if (!this.noAbort) {
                throw new StopGameException();
            }
        } else {
            long now = System.currentTimeMillis();
            if (now - this.lastTime >= 20L) {
                this.lastTime = now;
                ScreenSizeCalculator ssc = new ScreenSizeCalculator(this.minecraft.options, this.minecraft.width, this.minecraft.height);
                int screenWidth = ssc.getWidth();
                int screenHeight = ssc.getHeight();
                RenderSystem.clear(256);
                RenderSystem.matrixMode(RenderSystem.PROJECTION);
                RenderSystem.loadIdentity();
                RenderSystem.ortho(0.0, ssc.exactWidth, ssc.exactHeight, 0.0, 100.0, 300.0);
                RenderSystem.matrixMode(RenderSystem.MODELVIEW);
                RenderSystem.loadIdentity();
                RenderSystem.translate(0.0F, 0.0F, -200.0F);
                RenderSystem.clear(16640);
                Tesselator t = Tesselator.instance;
                int id = this.minecraft.textures.loadTexture("/gui/background.png");
                RenderSystem.bindTexture(id);
                float s = 32.0F;
                t.begin();
                t.color(4210752);
                t.vertexUV(0.0, screenHeight, 0.0, 0.0, screenHeight / s);
                t.vertexUV(screenWidth, screenHeight, 0.0, screenWidth / s, screenHeight / s);
                t.vertexUV(screenWidth, 0.0, 0.0, screenWidth / s, 0.0);
                t.vertexUV(0.0, 0.0, 0.0, 0.0, 0.0);
                t.end();
                if (i >= 0) {
                    byte w = 100;
                    byte h = 2;
                    int x = screenWidth / 2 - w / 2;
                    int y = screenHeight / 2 + 16;
                    RenderSystem.disableTexture();
                    t.begin();
                    t.color(8421504);
                    t.vertex(x, y, 0.0);
                    t.vertex(x, y + h, 0.0);
                    t.vertex(x + w, y + h, 0.0);
                    t.vertex(x + w, y, 0.0);
                    t.color(8454016);
                    t.vertex(x, y, 0.0);
                    t.vertex(x, y + h, 0.0);
                    t.vertex(x + i, y + h, 0.0);
                    t.vertex(x + i, y, 0.0);
                    t.end();
                    RenderSystem.enableTexture();
                }

                this.minecraft.font.drawShadow(this.title, (screenWidth - this.minecraft.font.width(this.title)) / 2, screenHeight / 2 - 4 - 16, 16777215);
                this.minecraft.font.drawShadow(this.status, (screenWidth - this.minecraft.font.width(this.status)) / 2, screenHeight / 2 - 4 + 8, 16777215);
                // The world is made on this thread between these pictures, so they do not wait for the screen's refresh; the
                // game's next frame waits again if VSync is on.
                this.minecraft.window.setVsync(false);
                this.minecraft.window.update();

                try {
                    Thread.yield();
                } catch (Exception e) {
                }
            }
        }
    }
}
