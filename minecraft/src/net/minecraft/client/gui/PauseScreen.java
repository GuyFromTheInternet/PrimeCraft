package net.minecraft.client.gui;

import net.minecraft.client.title.TitleScreen;
import net.minecraft.locale.I18n;
import net.minecraft.stats.Stats;
import util.Mth;

public class PauseScreen extends Screen {
    private int saveStep = 0;
    private int visibleTime = 0;

    public void init() {
        this.saveStep = 0;
        this.buttons.clear();
        byte yo = -16;
        this.buttons.add(new Button(1, this.width / 2 - 100, this.height / 4 + 120 + yo, I18n.get("menu.returnToMenu")));
        if (this.minecraft.isOnline()) {
            this.buttons.get(0).msg = I18n.get("menu.disconnect");
        }

        this.buttons.add(new Button(4, this.width / 2 - 100, this.height / 4 + 24 + yo, I18n.get("menu.returnToGame")));
        this.buttons.add(new Button(0, this.width / 2 - 100, this.height / 4 + 96 + yo, I18n.get("menu.options")));
        this.buttons.add(new Button(5, this.width / 2 - 100, this.height / 4 + 48 + yo, 98, 20, I18n.get("gui.achievements")));
        this.buttons.add(new Button(6, this.width / 2 + 2, this.height / 4 + 48 + yo, 98, 20, I18n.get("gui.stats")));
    }

    protected void buttonClicked(Button button) {
        if (button.id == 0) {
            this.minecraft.setScreen(new OptionsScreen(this, this.minecraft.options));
        }

        if (button.id == 1) {
            this.minecraft.stats.award(Stats.leaveGame, 1);
            if (this.minecraft.isOnline()) {
                this.minecraft.level.disconnect();
            }

            this.minecraft.setLevel(null);
            this.minecraft.setScreen(new TitleScreen());
        }

        if (button.id == 4) {
            this.minecraft.setScreen(null);
            this.minecraft.grabMouse();
        }

        if (button.id == 5) {
            this.minecraft.setScreen(new AchievementScreen(this.minecraft.stats));
        }

        if (button.id == 6) {
            this.minecraft.setScreen(new StatisticsScreen(this, this.minecraft.stats));
        }
    }

    public void tick() {
        super.tick();
        this.visibleTime++;
    }

    public void render(int xm, int ym, float a) {
        this.renderBackground();
        boolean isSaving = !this.minecraft.level.pauseSave(this.saveStep++);
        if (isSaving || this.visibleTime < 20) {
            float col = (this.visibleTime % 10 + a) / 10.0F;
            col = Mth.sin(col * (float) Math.PI * 2.0F) * 0.2F + 0.8F;
            int br = (int)(255.0F * col);
            this.drawString(this.font, I18n.get("menu.savingLevelNotice"), 8, this.height - 16, br << 16 | br << 8 | br);
        }

        this.drawCenteredString(this.font, I18n.get("menu.game"), this.width / 2, 40, 16777215);
        super.render(xm, ym, a);
    }
}
