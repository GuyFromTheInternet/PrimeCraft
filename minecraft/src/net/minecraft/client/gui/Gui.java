package net.minecraft.client.gui;

import java.awt.Color;
import java.util.ArrayList;
import java.util.List;
import java.util.Random;
import net.minecraft.client.GuiMessage;
import net.minecraft.client.Lighting;
import net.minecraft.client.Minecraft;
import net.minecraft.client.locale.Language;
import net.minecraft.client.renderer.Tesselator;
import net.minecraft.client.renderer.Textures;
import net.minecraft.client.renderer.WorldLight;
import net.minecraft.client.renderer.entity.ItemRenderer;
import net.minecraft.client.renderer.gpu.RenderSystem;
import net.minecraft.client.renderer.texture.Icon;
import net.minecraft.locale.I18n;
import net.minecraft.world.entity.player.Inventory;
import net.minecraft.world.item.ItemInstance;
import net.minecraft.world.level.material.Material;
import net.minecraft.world.level.tile.Tile;
import util.Mth;

public class Gui extends GuiComponent {
    private static ItemRenderer itemRenderer = new ItemRenderer();
    private List<GuiMessage> guiMessages = new ArrayList<>();
    private Random random = new Random();
    private Minecraft minecraft;
    public String selectedName = null;
    private int tickCount = 0;
    private String nowPlayingString = "";
    private int nowPlayingTime = 0;
    private boolean animateOverlayMessageColor = false;
    public float progress;
    float tbr = 1.0F;

    public Gui(Minecraft minecraft) {
        this.minecraft = minecraft;
    }

    public void render(float a, boolean mouseFree, int xMouse, int yMouse) {
        ScreenSizeCalculator ssc = new ScreenSizeCalculator(this.minecraft.options, this.minecraft.width, this.minecraft.height);
        int w = ssc.getWidth();
        int screenHeight = ssc.getHeight();
        Font font = this.minecraft.font;
        this.minecraft.gameRenderer.setupGuiScreen();
        RenderSystem.enableBlend();
        if (Minecraft.isFancyGraphics()) {
            this.renderVignette(WorldLight.luminance(this.minecraft.player.getLightColor(a)), w, screenHeight);
        }

        // The pumpkin and portal overlays are what the player's own eyes see, so a view from elsewhere goes without them.
        boolean viewingAsPlayer = this.minecraft.cameraTargetPlayer == this.minecraft.player;
        ItemInstance item = this.minecraft.player.inventory.getArmor(3);
        if (viewingAsPlayer && !this.minecraft.options.thirdPersonView && item != null && item.id == Tile.pumpkin.id) {
            this.renderPumpkin(w, screenHeight);
        }

        float br = this.minecraft.player.oPortalTime + (this.minecraft.player.portalTime - this.minecraft.player.oPortalTime) * a;
        if (viewingAsPlayer && br > 0.0F) {
            this.renderTp(br, w, screenHeight);
        }

        RenderSystem.color(1.0F, 1.0F, 1.0F, 1.0F);
        Textures textures = this.minecraft.textures;
        Inventory inventory = this.minecraft.player.inventory;
        this.blitOffset = -90.0F;
        this.blitSprite(textures, "hud/hotbar", w / 2 - 91, screenHeight - 22, 182, 22);
        // The selection frame is 24x24 but only its top 22 rows are drawn.
        this.blitSprite(textures, "hud/hotbar_selection", 24, 24, 0, 0, w / 2 - 91 - 1 + inventory.selected * 20, screenHeight - 22 - 1, 24, 22);
        RenderSystem.enableBlend();
        RenderSystem.blendFunc(775, 769);
        this.blitSprite(textures, "hud/crosshair", w / 2 - 7, screenHeight / 2 - 7, 16, 16);
        RenderSystem.disableBlend();
        boolean blink = this.minecraft.player.invulnerableTime / 3 % 2 == 1;
        if (this.minecraft.player.invulnerableTime < 10) {
            blink = false;
        }

        int health = this.minecraft.player.health;
        int lastHealth = this.minecraft.player.lastHealth;
        this.random.setSeed(this.tickCount * 312871);
        if (this.minecraft.gameMode.canHurtPlayer()) {
            int armor = this.minecraft.player.getArmor();

            for (int i = 0; i < 10; i++) {
                int y = screenHeight - 32;
                if (armor > 0) {
                    int x = w / 2 + 91 - i * 8 - 9;
                    if (i * 2 + 1 < armor) {
                        this.blitSprite(textures, "hud/armor_full", x, y, 9, 9);
                    }

                    if (i * 2 + 1 == armor) {
                        this.blitSprite(textures, "hud/armor_half", x, y, 9, 9);
                    }

                    if (i * 2 + 1 > armor) {
                        this.blitSprite(textures, "hud/armor_empty", x, y, 9, 9);
                    }
                }

                int x = w / 2 - 91 + i * 8;
                if (health <= 4) {
                    y += this.random.nextInt(2);
                }

                this.blitSprite(textures, blink ? "hud/heart/container_blinking" : "hud/heart/container", x, y, 9, 9);
                if (blink) {
                    if (i * 2 + 1 < lastHealth) {
                        this.blitSprite(textures, "hud/heart/full_blinking", x, y, 9, 9);
                    }

                    if (i * 2 + 1 == lastHealth) {
                        this.blitSprite(textures, "hud/heart/half_blinking", x, y, 9, 9);
                    }
                }

                if (i * 2 + 1 < health) {
                    this.blitSprite(textures, "hud/heart/full", x, y, 9, 9);
                }

                if (i * 2 + 1 == health) {
                    this.blitSprite(textures, "hud/heart/half", x, y, 9, 9);
                }
            }

            if (this.minecraft.player.isUnderLiquid(Material.water)) {
                int count = (int)Math.ceil((this.minecraft.player.airSupply - 2) * 10.0 / 300.0);
                int extra = (int)Math.ceil(this.minecraft.player.airSupply * 10.0 / 300.0) - count;

                for (int i = 0; i < count + extra; i++) {
                    if (i < count) {
                        this.blitSprite(textures, "hud/air", w / 2 - 91 + i * 8, screenHeight - 32 - 9, 9, 9);
                    } else {
                        this.blitSprite(textures, "hud/air_bursting", w / 2 - 91 + i * 8, screenHeight - 32 - 9, 9, 9);
                    }
                }
            }
        }

        RenderSystem.disableBlend();
        RenderSystem.pushMatrix();
        RenderSystem.rotate(120.0F, 1.0F, 0.0F, 0.0F);
        Lighting.turnOn();
        RenderSystem.popMatrix();

        for (int slot = 0; slot < 9; slot++) {
            int x = w / 2 - 90 + slot * 20 + 2;
            int y = screenHeight - 16 - 3;
            this.renderSlot(slot, x, y, a);
        }

        Lighting.turnOff();
        if (this.minecraft.player.getSleepTimer() > 0) {
            RenderSystem.disableDepthTest();
            RenderSystem.disableAlphaTest();
            int sleepTimer = this.minecraft.player.getSleepTimer();
            float amount = sleepTimer / 100.0F;
            if (amount > 1.0F) {
                amount = 1.0F - (sleepTimer - 100) / 10.0F;
            }

            int col = (int)(220.0F * amount) << 24 | 1052704;
            this.fill(0, 0, w, screenHeight, col);
            RenderSystem.enableAlphaTest();
            RenderSystem.enableDepthTest();
        }

        if (this.minecraft.options.renderDebug) {
            RenderSystem.pushMatrix();
            if (Minecraft.unlicensedTime > 0L) {
                RenderSystem.translate(0.0F, 32.0F, 0.0F);
            }

            font.drawShadow("Minecraft Beta 1.7.3 (" + this.minecraft.fpsString + ")", 2, 2, 16777215);
            font.drawShadow(this.minecraft.gatherStats1(), 2, 12, 16777215);
            font.drawShadow(this.minecraft.gatherStats2(), 2, 22, 16777215);
            font.drawShadow(this.minecraft.gatherStats3(), 2, 32, 16777215);
            font.drawShadow(this.minecraft.gatherStats4(), 2, 42, 16777215);
            font.drawShadow(this.minecraft.levelRenderer.lightVolume.gatherStats(), 2, 52, 16777215);
            font.drawShadow(this.minecraft.levelRenderer.sunShadow.gatherStats(), 2, 62, 16777215);
            long max = Runtime.getRuntime().maxMemory();
            long total = Runtime.getRuntime().totalMemory();
            long free = Runtime.getRuntime().freeMemory();
            long used = total - free;
            String str = "Used memory: " + used * 100L / max + "% (" + used / 1024L / 1024L + "MB) of " + max / 1024L / 1024L + "MB";
            this.drawString(font, str, w - font.width(str) - 2, 2, 14737632);
            str = "Allocated memory: " + total * 100L / max + "% (" + total / 1024L / 1024L + "MB)";
            this.drawString(font, str, w - font.width(str) - 2, 12, 14737632);
            this.drawString(font, "x: " + this.minecraft.player.x, 2, 72, 14737632);
            this.drawString(font, "y: " + this.minecraft.player.y, 2, 80, 14737632);
            this.drawString(font, "z: " + this.minecraft.player.z, 2, 88, 14737632);
            this.drawString(font, "f: " + (Mth.floor(this.minecraft.player.yRot * 4.0F / 360.0F + 0.5) & 3), 2, 96, 14737632);
            RenderSystem.popMatrix();
        }

        if (this.nowPlayingTime > 0) {
            float time = this.nowPlayingTime - a;
            int alpha = (int)(time * 256.0F / 20.0F);
            if (alpha > 255) {
                alpha = 255;
            }

            if (alpha > 0) {
                RenderSystem.pushMatrix();
                RenderSystem.translate(w / 2, screenHeight - 48, 0.0F);
                RenderSystem.enableBlend();
                RenderSystem.blendFunc(770, 771);
                int col = 16777215;
                if (this.animateOverlayMessageColor) {
                    col = Color.HSBtoRGB(time / 50.0F, 0.7F, 0.6F) & 16777215;
                }

                font.draw(this.nowPlayingString, -font.width(this.nowPlayingString) / 2, -4, col + (alpha << 24));
                RenderSystem.disableBlend();
                RenderSystem.popMatrix();
            }
        }

        byte max = 10;
        boolean isChatting = false;
        if (this.minecraft.screen instanceof ChatScreen) {
            max = 20;
            isChatting = true;
        }

        RenderSystem.enableBlend();
        RenderSystem.blendFunc(770, 771);
        RenderSystem.disableAlphaTest();
        RenderSystem.pushMatrix();
        RenderSystem.translate(0.0F, screenHeight - 48, 0.0F);

        for (int i = 0; i < this.guiMessages.size() && i < max; i++) {
            if (this.guiMessages.get(i).ticks < 200 || isChatting) {
                double time = this.guiMessages.get(i).ticks / 200.0;
                time = 1.0 - time;
                time *= 10.0;
                if (time < 0.0) {
                    time = 0.0;
                }

                if (time > 1.0) {
                    time = 1.0;
                }

                time *= time;
                int alpha = (int)(255.0 * time);
                if (isChatting) {
                    alpha = 255;
                }

                if (alpha > 0) {
                    byte xx = 2;
                    int y = -i * 9;
                    String str = this.guiMessages.get(i).string;
                    this.fill(xx, y - 1, xx + 320, y + 8, alpha / 2 << 24);
                    RenderSystem.enableBlend();
                    font.drawShadow(str, xx, y, 16777215 + (alpha << 24));
                }
            }
        }

        RenderSystem.popMatrix();
        RenderSystem.enableAlphaTest();
        RenderSystem.disableBlend();
    }

    private void renderPumpkin(int w, int h) {
        RenderSystem.disableDepthTest();
        RenderSystem.depthMask(false);
        RenderSystem.blendFunc(770, 771);
        RenderSystem.color(1.0F, 1.0F, 1.0F, 1.0F);
        RenderSystem.disableAlphaTest();
        RenderSystem.bindTexture(this.minecraft.textures.loadTexture("%blur%/misc/pumpkinblur.png"));
        Tesselator t = Tesselator.instance;
        t.begin();
        t.vertexUV(0.0, h, -90.0, 0.0, 1.0);
        t.vertexUV(w, h, -90.0, 1.0, 1.0);
        t.vertexUV(w, 0.0, -90.0, 1.0, 0.0);
        t.vertexUV(0.0, 0.0, -90.0, 0.0, 0.0);
        t.end();
        RenderSystem.depthMask(true);
        RenderSystem.enableDepthTest();
        RenderSystem.enableAlphaTest();
        RenderSystem.color(1.0F, 1.0F, 1.0F, 1.0F);
    }

    /** Brings the vignette straight to the darkness it eases towards for the light around the player. */
    public void settleVignette() {
        float br = 1.0F - WorldLight.luminance(this.minecraft.player.getLightColor(1.0F));
        this.tbr = br < 0.0F ? 0.0F : br > 1.0F ? 1.0F : br;
    }

    private void renderVignette(float br, int w, int h) {
        br = 1.0F - br;
        if (br < 0.0F) {
            br = 0.0F;
        }

        if (br > 1.0F) {
            br = 1.0F;
        }

        this.tbr = (float)(this.tbr + (br - this.tbr) * 0.01);
        RenderSystem.disableDepthTest();
        RenderSystem.depthMask(false);
        RenderSystem.blendFunc(0, 769);
        RenderSystem.color(this.tbr, this.tbr, this.tbr, 1.0F);
        RenderSystem.bindTexture(this.minecraft.textures.loadTexture("%blur%/misc/vignette.png"));
        Tesselator t = Tesselator.instance;
        t.begin();
        t.vertexUV(0.0, h, -90.0, 0.0, 1.0);
        t.vertexUV(w, h, -90.0, 1.0, 1.0);
        t.vertexUV(w, 0.0, -90.0, 1.0, 0.0);
        t.vertexUV(0.0, 0.0, -90.0, 0.0, 0.0);
        t.end();
        RenderSystem.depthMask(true);
        RenderSystem.enableDepthTest();
        RenderSystem.color(1.0F, 1.0F, 1.0F, 1.0F);
        RenderSystem.blendFunc(770, 771);
    }

    private void renderTp(float br, int w, int h) {
        if (br < 1.0F) {
            br *= br;
            br *= br;
            br = br * 0.8F + 0.2F;
        }

        RenderSystem.disableAlphaTest();
        RenderSystem.disableDepthTest();
        RenderSystem.depthMask(false);
        RenderSystem.blendFunc(770, 771);
        RenderSystem.color(1.0F, 1.0F, 1.0F, br);
        this.minecraft.textures.bindBlockAtlas();
        Icon portal = Tile.portalTile.getTexture(1);
        float u0 = portal.getU0();
        float v = portal.getV0();
        float u = portal.getU1();
        float v1 = portal.getV1();
        Tesselator t = Tesselator.instance;
        t.begin();
        t.vertexUV(0.0, h, -90.0, u0, v1);
        t.vertexUV(w, h, -90.0, u, v1);
        t.vertexUV(w, 0.0, -90.0, u, v);
        t.vertexUV(0.0, 0.0, -90.0, u0, v);
        t.end();
        RenderSystem.depthMask(true);
        RenderSystem.enableDepthTest();
        RenderSystem.enableAlphaTest();
        RenderSystem.color(1.0F, 1.0F, 1.0F, 1.0F);
    }

    private void renderSlot(int slot, int x, int y, float a) {
        ItemInstance item = this.minecraft.player.inventory.items[slot];
        if (item != null) {
            float time = item.popTime - a;
            if (time > 0.0F) {
                RenderSystem.pushMatrix();
                float ss = 1.0F + time / 5.0F;
                RenderSystem.translate(x + 8, y + 12, 0.0F);
                RenderSystem.scale(1.0F / ss, (ss + 1.0F) / 2.0F, 1.0F);
                RenderSystem.translate(-(x + 8), -(y + 12), 0.0F);
            }

            itemRenderer.renderGuiItem(this.minecraft.font, this.minecraft.textures, item, x, y);
            if (time > 0.0F) {
                RenderSystem.popMatrix();
            }

            itemRenderer.renderGuiItemDecorations(this.minecraft.font, this.minecraft.textures, item, x, y);
        }
    }

    public void tick() {
        if (this.nowPlayingTime > 0) {
            this.nowPlayingTime--;
        }

        this.tickCount++;

        for (int i = 0; i < this.guiMessages.size(); i++) {
            this.guiMessages.get(i).ticks++;
        }
    }

    public void clearMessages() {
        this.guiMessages.clear();
    }

    public void addMessage(String string) {
        while (this.minecraft.font.width(string) > 320) {
            int i = 1;

            while (i < string.length() && this.minecraft.font.width(string.substring(0, i + 1)) <= 320) {
                i++;
            }

            this.addMessage(string.substring(0, i));
            string = string.substring(i);
        }

        this.guiMessages.add(0, new GuiMessage(string));

        while (this.guiMessages.size() > 50) {
            this.guiMessages.remove(this.guiMessages.size() - 1);
        }
    }

    public void setNowPlaying(String string) {
        this.nowPlayingString = I18n.get("record.nowPlaying", string);
        this.nowPlayingTime = 60;
        this.animateOverlayMessageColor = true;
    }

    public void displayClientMessage(String messageId) {
        Language language = Language.getInstance();
        String string = language.getElement(messageId);
        this.addMessage(string);
    }
}
