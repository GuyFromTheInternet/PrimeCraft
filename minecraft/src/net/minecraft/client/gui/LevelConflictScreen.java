package net.minecraft.client.gui;

import net.minecraft.client.title.TitleScreen;
import net.minecraft.locale.I18n;

public class LevelConflictScreen extends Screen {
    private int frame = 0;

    public void tick() {
        this.frame++;
    }

    public void init() {
        this.buttons.clear();
        this.buttons.add(new Button(0, this.width / 2 - 100, this.height / 4 + 120 + 12, I18n.get("gui.toMenu")));
    }

    protected void buttonClicked(Button button) {
        if (button.active) {
            if (button.id == 0) {
                this.minecraft.setScreen(new TitleScreen());
            }
        }
    }

    public void render(int xm, int ym, float a) {
        this.renderBackground();
        this.drawCenteredString(this.font, I18n.get("levelConflict.title"), this.width / 2, this.height / 4 - 60 + 20, 16777215);
        this.drawString(this.font, I18n.get("levelConflict.line1"), this.width / 2 - 140, this.height / 4 - 60 + 60 + 0, 10526880);
        this.drawString(this.font, I18n.get("levelConflict.line2"), this.width / 2 - 140, this.height / 4 - 60 + 60 + 18, 10526880);
        this.drawString(this.font, I18n.get("levelConflict.line3"), this.width / 2 - 140, this.height / 4 - 60 + 60 + 27, 10526880);
        this.drawString(this.font, I18n.get("levelConflict.line4"), this.width / 2 - 140, this.height / 4 - 60 + 60 + 45, 10526880);
        super.render(xm, ym, a);
    }
}
