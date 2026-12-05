package net.minecraft.client.gui;

import java.util.Random;
import net.minecraft.client.Lighting;
import net.minecraft.client.platform.Mouse;
import net.minecraft.client.renderer.entity.ItemRenderer;
import net.minecraft.client.renderer.gpu.RenderSystem;
import net.minecraft.locale.I18n;
import net.minecraft.stats.Achievement;
import net.minecraft.stats.Achievements;
import net.minecraft.stats.PlayerStats;
import net.minecraft.world.level.tile.Tile;
import util.Mth;

public class AchievementScreen extends Screen {
    private static final int MIN_X = Achievements.minX * 24 - 112;
    private static final int MIN_Y = Achievements.minY * 24 - 112;
    private static final int MAX_X = Achievements.maxX * 24 - 77;
    private static final int MAX_Y = Achievements.maxY * 24 - 77;
    protected int imageWidth = 256;
    protected int imageHeight = 202;
    protected int xLastMouse = 0;
    protected int yLastMouse = 0;
    protected double xScrollO;
    protected double yScrollO;
    protected double xScroll;
    protected double yScroll;
    protected double xScrollGoal;
    protected double yScrollGoal;
    private int dragState = 0;
    private PlayerStats stats;

    public AchievementScreen(PlayerStats stats) {
        this.stats = stats;
        short w = 141;
        short h = 141;
        this.xScrollO = this.xScroll = this.xScrollGoal = Achievements.openInventory.x * 24 - w / 2 - 12;
        this.yScrollO = this.yScroll = this.yScrollGoal = Achievements.openInventory.y * 24 - h / 2;
    }

    public void init() {
        this.buttons.clear();
        this.buttons.add(new SmallButton(1, this.width / 2 + 24, this.height / 2 + 74, 80, 20, I18n.get("gui.done")));
    }

    protected void buttonClicked(Button button) {
        if (button.id == 1) {
            this.minecraft.setScreen(null);
            this.minecraft.grabMouse();
        }

        super.buttonClicked(button);
    }

    protected void keyPressed(char eventCharacter, int eventKey) {
        if (eventKey == this.minecraft.options.keyInventory.key) {
            this.minecraft.setScreen(null);
            this.minecraft.grabMouse();
        } else {
            super.keyPressed(eventCharacter, eventKey);
        }
    }

    public void render(int xm, int ym, float a) {
        if (Mouse.isButtonDown(0)) {
            int xo = (this.width - this.imageWidth) / 2;
            int yo = (this.height - this.imageHeight) / 2;
            int x0 = xo + 8;
            int y0 = yo + 17;
            if ((this.dragState == 0 || this.dragState == 1) && xm >= x0 && xm < x0 + 224 && ym >= y0 && ym < y0 + 155) {
                if (this.dragState == 0) {
                    this.dragState = 1;
                } else {
                    this.xScroll = this.xScroll - (xm - this.xLastMouse);
                    this.yScroll = this.yScroll - (ym - this.yLastMouse);
                    this.xScrollGoal = this.xScrollO = this.xScroll;
                    this.yScrollGoal = this.yScrollO = this.yScroll;
                }

                this.xLastMouse = xm;
                this.yLastMouse = ym;
            }

            if (this.xScrollGoal < MIN_X) {
                this.xScrollGoal = MIN_X;
            }

            if (this.yScrollGoal < MIN_Y) {
                this.yScrollGoal = MIN_Y;
            }

            if (this.xScrollGoal >= MAX_X) {
                this.xScrollGoal = MAX_X - 1;
            }

            if (this.yScrollGoal >= MAX_Y) {
                this.yScrollGoal = MAX_Y - 1;
            }
        } else {
            this.dragState = 0;
        }

        this.renderBackground();
        this.renderMap(xm, ym, a);
        RenderSystem.disableLighting();
        RenderSystem.disableDepthTest();
        this.renderLabels();
        RenderSystem.enableLighting();
        RenderSystem.enableDepthTest();
    }

    public void tick() {
        this.xScrollO = this.xScroll;
        this.yScrollO = this.yScroll;
        double xd = this.xScrollGoal - this.xScroll;
        double yd = this.yScrollGoal - this.yScroll;
        if (xd * xd + yd * yd < 4.0) {
            this.xScroll += xd;
            this.yScroll += yd;
        } else {
            this.xScroll += xd * 0.85;
            this.yScroll += yd * 0.85;
        }
    }

    protected void renderLabels() {
        int xo = (this.width - this.imageWidth) / 2;
        int yo = (this.height - this.imageHeight) / 2;
        this.font.draw(I18n.get("gui.achievements"), xo + 15, yo + 5, 4210752);
    }

    protected void renderMap(int xm, int ym, float a) {
        int xs = Mth.floor(this.xScrollO + (this.xScroll - this.xScrollO) * a);
        int ys = Mth.floor(this.yScrollO + (this.yScroll - this.yScrollO) * a);
        if (xs < MIN_X) {
            xs = MIN_X;
        }

        if (ys < MIN_Y) {
            ys = MIN_Y;
        }

        if (xs >= MAX_X) {
            xs = MAX_X - 1;
        }

        if (ys >= MAX_Y) {
            ys = MAX_Y - 1;
        }

        int x = (this.width - this.imageWidth) / 2;
        int y = (this.height - this.imageHeight) / 2;
        int xMap = x + 16;
        int yMap = y + 17;
        this.blitOffset = 0.0F;
        RenderSystem.depthFunc(518);
        RenderSystem.pushMatrix();
        RenderSystem.translate(0.0F, 0.0F, -200.0F);
        RenderSystem.enableTexture();
        RenderSystem.disableLighting();
        this.minecraft.textures.bindBlockAtlas();
        int xTile = xs + 288 >> 4;
        int yTile = ys + 288 >> 4;
        int xTileOffs = (xs + 288) % 16;
        int yTileOffs = (ys + 288) % 16;
        Random random = new Random();

        for (int i = 0; i * 16 - yTileOffs < 155; i++) {
            float br = 0.6F - (yTile + i) / 25.0F * 0.3F;
            RenderSystem.color(br, br, br, 1.0F);

            for (int j = 0; j * 16 - xTileOffs < 224; j++) {
                random.setSeed(1234 + xTile + j);
                random.nextInt();
                int depth = random.nextInt(1 + yTile + i) + (yTile + i) / 2;
                Tile tile = Tile.sand;
                if (depth > 37 || yTile + i == 35) {
                    tile = Tile.unbreakable;
                } else if (depth == 22) {
                    if (random.nextInt(2) == 0) {
                        tile = Tile.emeraldOre;
                    } else {
                        tile = Tile.redStoneOre;
                    }
                } else if (depth == 10) {
                    tile = Tile.ironOre;
                } else if (depth == 8) {
                    tile = Tile.coalOre;
                } else if (depth > 4) {
                    tile = Tile.rock;
                } else if (depth > 0) {
                    tile = Tile.dirt;
                }

                this.blitIcon(xMap + j * 16 - xTileOffs, yMap + i * 16 - yTileOffs, tile.getTexture(0), 16, 16);
            }
        }

        RenderSystem.enableDepthTest();
        RenderSystem.depthFunc(515);
        RenderSystem.disableTexture();

        for (int i = 0; i < Achievements.achievements.size(); i++) {
            Achievement achievement = Achievements.achievements.get(i);
            if (achievement.parent != null) {
                xTileOffs = achievement.x * 24 - xs + 11 + xMap;
                yTileOffs = achievement.y * 24 - ys + 11 + yMap;
                int x2 = achievement.parent.x * 24 - xs + 11 + xMap;
                int y2 = achievement.parent.y * 24 - ys + 11 + yMap;
                int color = 0;
                boolean taken = this.stats.hasAchievement(achievement);
                boolean available = this.stats.hasParent(achievement);
                int alpha = Math.sin(System.currentTimeMillis() % 600L / 600.0 * Math.PI * 2.0) > 0.6 ? 255 : 130;
                if (taken) {
                    color = -9408400;
                } else if (available) {
                    color = 65280 + (alpha << 24);
                } else {
                    color = -16777216;
                }

                this.fillRow(xTileOffs, x2, yTileOffs, color);
                this.fillColumn(x2, yTileOffs, y2, color);
            }
        }

        Achievement achievement = null;
        ItemRenderer itemRenderer = new ItemRenderer();
        RenderSystem.pushMatrix();
        RenderSystem.rotate(180.0F, 1.0F, 0.0F, 0.0F);
        Lighting.turnOn();
        RenderSystem.popMatrix();
        RenderSystem.disableLighting();

        for (int i = 0; i < Achievements.achievements.size(); i++) {
            Achievement ach = Achievements.achievements.get(i);
            int xx = ach.x * 24 - xs;
            int yy = ach.y * 24 - ys;
            if (xx >= -24 && yy >= -24 && xx <= 224 && yy <= 155) {
                if (this.stats.hasAchievement(ach)) {
                    float br = 1.0F;
                    RenderSystem.color(br, br, br, 1.0F);
                } else if (this.stats.hasParent(ach)) {
                    float br = Math.sin(System.currentTimeMillis() % 600L / 600.0 * Math.PI * 2.0) < 0.6 ? 0.6F : 0.8F;
                    RenderSystem.color(br, br, br, 1.0F);
                } else {
                    float br = 0.3F;
                    RenderSystem.color(br, br, br, 1.0F);
                }

                int xIcon = xMap + xx;
                int yIcon = yMap + yy;
                this.blitSprite(this.minecraft.textures, ach.hasOtherFrame() ? "achievement/frame_special" : "achievement/frame", xIcon - 2, yIcon - 2, 26, 26);

                if (!this.stats.hasParent(ach)) {
                    float br = 0.1F;
                    RenderSystem.color(br, br, br, 1.0F);
                    itemRenderer.useColor = false;
                }

                RenderSystem.enableLighting();
                RenderSystem.enableCull();
                itemRenderer.renderGuiItem(this.minecraft.font, this.minecraft.textures, ach.icon, xIcon + 3, yIcon + 3);
                RenderSystem.disableLighting();
                if (!this.stats.hasParent(ach)) {
                    itemRenderer.useColor = true;
                }

                RenderSystem.color(1.0F, 1.0F, 1.0F, 1.0F);
                if (xm >= xMap && ym >= yMap && xm < xMap + 224 && ym < yMap + 155 && xm >= xIcon && xm <= xIcon + 22 && ym >= yIcon && ym <= yIcon + 22) {
                    achievement = ach;
                }
            }
        }

        RenderSystem.disableDepthTest();
        RenderSystem.enableBlend();
        RenderSystem.color(1.0F, 1.0F, 1.0F, 1.0F);
        this.blitImage(this.minecraft.textures, "/textures/gui/achievement/window.png", this.imageWidth, this.imageHeight, 0, 0, x, y, this.imageWidth, this.imageHeight);
        RenderSystem.popMatrix();
        this.blitOffset = 0.0F;
        RenderSystem.depthFunc(515);
        RenderSystem.disableDepthTest();
        RenderSystem.enableTexture();
        super.render(xm, ym, a);
        if (achievement != null) {
            Achievement ach = achievement;
            String str = ach.getName();
            String desc = ach.getDescription();
            int xt = xm + 12;
            int yt = ym - 4;
            if (this.stats.hasParent(ach)) {
                int w = Math.max(this.font.width(str), 120);
                int h = this.font.getWordWrapHeight(desc, w);
                if (this.stats.hasAchievement(ach)) {
                    h += 12;
                }

                this.fillGradient(xt - 3, yt - 3, xt + w + 3, yt + h + 3 + 12, -1073741824, -1073741824);
                this.font.drawWordWrap(desc, xt, yt + 12, w, -6250336);
                if (this.stats.hasAchievement(ach)) {
                    this.font.drawShadow(I18n.get("achievement.taken"), xt, yt + h + 4, -7302913);
                }
            } else {
                int w = Math.max(this.font.width(str), 120);
                String s = I18n.get("achievement.requires", ach.parent.getName());
                int h = this.font.getWordWrapHeight(s, w);
                this.fillGradient(xt - 3, yt - 3, xt + w + 3, yt + h + 12 + 3, -1073741824, -1073741824);
                this.font.drawWordWrap(s, xt, yt + 12, w, -9416624);
            }

            this.font.drawShadow(str, xt, yt, this.stats.hasParent(ach) ? (ach.hasOtherFrame() ? -128 : -1) : (ach.hasOtherFrame() ? -8355776 : -8355712));
        }

        RenderSystem.enableDepthTest();
        RenderSystem.enableLighting();
        Lighting.turnOff();
    }

    public boolean isPauseScreen() {
        return true;
    }
}
