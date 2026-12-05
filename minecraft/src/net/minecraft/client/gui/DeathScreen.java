package net.minecraft.client.gui;

import net.minecraft.client.renderer.gpu.RenderSystem;
import net.minecraft.client.title.TitleScreen;
import net.minecraft.locale.I18n;

public class DeathScreen extends Screen {
    public void init() {
        this.buttons.clear();
        this.buttons.add(new Button(1, this.width / 2 - 100, this.height / 4 + 72, I18n.get("deathScreen.respawn")));
        this.buttons.add(new Button(2, this.width / 2 - 100, this.height / 4 + 96, I18n.get("deathScreen.titleScreen")));
        if (this.minecraft.user == null) {
            this.buttons.get(1).active = false;
        }
    }

    protected void keyPressed(char eventCharacter, int eventKey) {
    }

    protected void buttonClicked(Button button) {
        if (button.id == 0) {
        }

        if (button.id == 1) {
            this.minecraft.player.respawn();
            this.minecraft.setScreen(null);
        }

        if (button.id == 2) {
            this.minecraft.setLevel(null);
            this.minecraft.setScreen(new TitleScreen());
        }
    }

    public void render(int xm, int ym, float a) {
        this.fillGradient(0, 0, this.width, this.height, 1615855616, -1602211792);
        RenderSystem.pushMatrix();
        RenderSystem.scale(2.0F, 2.0F, 2.0F);
        this.drawCenteredString(this.font, I18n.get("deathScreen.title"), this.width / 2 / 2, 30, 16777215);
        RenderSystem.popMatrix();
        this.drawCenteredString(this.font, I18n.get("deathScreen.score", this.minecraft.player.getScore()), this.width / 2, 100, 16777215);
        super.render(xm, ym, a);
    }

    public boolean isPauseScreen() {
        return false;
    }
}
