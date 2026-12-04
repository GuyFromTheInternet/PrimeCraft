package net.minecraft.client.gui;

import net.minecraft.client.Lighting;
import net.minecraft.client.Minecraft;
import net.minecraft.client.renderer.entity.ItemRenderer;
import net.minecraft.locale.I18n;
import net.minecraft.stats.Achievement;
import org.lwjgl.opengl.GL11;

public class AchievementPopup extends GuiComponent {
    private Minecraft minecraft;
    private int width;
    private int height;
    private String title;
    private String text;
    private Achievement achievement;
    private long startTime;
    private ItemRenderer itemRenderer;
    private boolean staysOpen;

    public AchievementPopup(Minecraft minecraft) {
        this.minecraft = minecraft;
        this.itemRenderer = new ItemRenderer();
    }

    public void popup(Achievement achievement) {
        this.title = I18n.get("achievement.get");
        this.text = achievement.name;
        this.startTime = System.currentTimeMillis();
        this.achievement = achievement;
        this.staysOpen = false;
    }

    public void popupDescription(Achievement achievement) {
        this.title = achievement.name;
        this.text = achievement.getDescription();
        this.startTime = System.currentTimeMillis() - 2500L;
        this.achievement = achievement;
        this.staysOpen = true;
    }

    private void setupView() {
        GL11.glViewport(0, 0, this.minecraft.width, this.minecraft.height);
        GL11.glMatrixMode(5889);
        GL11.glLoadIdentity();
        GL11.glMatrixMode(5888);
        GL11.glLoadIdentity();
        this.width = this.minecraft.width;
        this.height = this.minecraft.height;
        ScreenSizeCalculator ssc = new ScreenSizeCalculator(this.minecraft.options, this.minecraft.width, this.minecraft.height);
        this.width = ssc.getWidth();
        this.height = ssc.getHeight();
        GL11.glClear(256);
        GL11.glMatrixMode(5889);
        GL11.glLoadIdentity();
        GL11.glOrtho(0.0, this.width, this.height, 0.0, 1000.0, 3000.0);
        GL11.glMatrixMode(5888);
        GL11.glLoadIdentity();
        GL11.glTranslatef(0.0F, 0.0F, -2000.0F);
    }

    public void render() {
        if (Minecraft.unlicensedTime > 0L) {
            GL11.glDisable(2929);
            GL11.glDepthMask(false);
            Lighting.turnOff();
            this.setupView();
            String str = "Minecraft Beta 1.7.3   Unlicensed Copy :(";
            String line2 = "(Or logged in from another location)";
            String line3 = "Purchase at minecraft.net";
            this.minecraft.font.drawShadow(str, 2, 2, 16777215);
            this.minecraft.font.drawShadow(line2, 2, 11, 16777215);
            this.minecraft.font.drawShadow(line3, 2, 20, 16777215);
            GL11.glDepthMask(true);
            GL11.glEnable(2929);
        }

        if (this.achievement != null && this.startTime != 0L) {
            double time = (System.currentTimeMillis() - this.startTime) / 3000.0;
            if (this.staysOpen || this.staysOpen || !(time < 0.0) && !(time > 1.0)) {
                this.setupView();
                GL11.glDisable(2929);
                GL11.glDepthMask(false);
                double offs = time * 2.0;
                if (offs > 1.0) {
                    offs = 2.0 - offs;
                }

                offs *= 4.0;
                offs = 1.0 - offs;
                if (offs < 0.0) {
                    offs = 0.0;
                }

                offs *= offs;
                offs *= offs;
                int x = this.width - 160;
                int y = 0 - (int)(offs * 36.0);
                GL11.glColor4f(1.0F, 1.0F, 1.0F, 1.0F);
                GL11.glEnable(3553);
                GL11.glDisable(2896);
                this.blitSprite(this.minecraft.textures, "achievement/toast", x, y, 160, 32);
                if (this.staysOpen) {
                    this.minecraft.font.drawWordWrap(this.text, x + 30, y + 7, 120, -1);
                } else {
                    this.minecraft.font.draw(this.title, x + 30, y + 7, -256);
                    this.minecraft.font.draw(this.text, x + 30, y + 18, -1);
                }

                GL11.glPushMatrix();
                GL11.glRotatef(180.0F, 1.0F, 0.0F, 0.0F);
                Lighting.turnOn();
                GL11.glPopMatrix();
                GL11.glDisable(2896);
                GL11.glEnable(32826);
                GL11.glEnable(2903);
                GL11.glEnable(2896);
                this.itemRenderer.renderGuiItem(this.minecraft.font, this.minecraft.textures, this.achievement.icon, x + 8, y + 8);
                GL11.glDisable(2896);
                GL11.glDepthMask(true);
                GL11.glEnable(2929);
            } else {
                this.startTime = 0L;
            }
        }
    }
}
