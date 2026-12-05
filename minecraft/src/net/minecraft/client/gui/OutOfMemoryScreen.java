package net.minecraft.client.gui;

import net.minecraft.locale.I18n;

public class OutOfMemoryScreen extends Screen {
    private int tickCount = 0;

    public void tick() {
        this.tickCount++;
    }

    public void init() {
    }

    protected void buttonClicked(Button button) {
    }

    protected void keyPressed(char eventCharacter, int eventKey) {
    }

    public void render(int xm, int ym, float a) {
        this.renderBackground();
        this.drawCenteredString(this.font, I18n.get("outOfMemory.title"), this.width / 2, this.height / 4 - 60 + 20, 16777215);
        this.drawString(this.font, I18n.get("outOfMemory.line1"), this.width / 2 - 140, this.height / 4 - 60 + 60 + 0, 10526880);
        this.drawString(this.font, I18n.get("outOfMemory.line2"), this.width / 2 - 140, this.height / 4 - 60 + 60 + 18, 10526880);
        this.drawString(this.font, I18n.get("outOfMemory.line3"), this.width / 2 - 140, this.height / 4 - 60 + 60 + 27, 10526880);
        this.drawString(this.font, I18n.get("outOfMemory.line4"), this.width / 2 - 140, this.height / 4 - 60 + 60 + 36, 10526880);
        this.drawString(this.font, I18n.get("outOfMemory.line5"), this.width / 2 - 140, this.height / 4 - 60 + 60 + 45, 10526880);
        this.drawString(this.font, I18n.get("outOfMemory.line6"), this.width / 2 - 140, this.height / 4 - 60 + 60 + 63, 10526880);
        this.drawString(this.font, I18n.get("outOfMemory.line7"), this.width / 2 - 140, this.height / 4 - 60 + 60 + 81, 10526880);
        super.render(xm, ym, a);
    }
}
