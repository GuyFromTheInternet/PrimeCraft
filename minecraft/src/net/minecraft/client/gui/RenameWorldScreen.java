package net.minecraft.client.gui;

import net.minecraft.client.locale.Language;
import net.minecraft.client.platform.Keyboard;
import net.minecraft.world.level.storage.LevelData;
import net.minecraft.world.level.storage.LevelStorageSource;

public class RenameWorldScreen extends Screen {
    private Screen lastScreen;
    private TextBox nameBox;
    private final String levelId;

    public RenameWorldScreen(Screen lastScreen, String levelId) {
        this.lastScreen = lastScreen;
        this.levelId = levelId;
    }

    public void tick() {
        this.nameBox.tick();
    }

    public void init() {
        Language language = Language.getInstance();
        Keyboard.enableRepeatEvents(true);
        this.buttons.clear();
        this.buttons.add(new Button(0, this.width / 2 - 100, this.height / 4 + 96 + 12, language.getElement("selectWorld.renameButton")));
        this.buttons.add(new Button(1, this.width / 2 - 100, this.height / 4 + 120 + 12, language.getElement("gui.cancel")));
        LevelStorageSource levelSource = this.minecraft.getLevelSource();
        LevelData levelData = levelSource.getDataTagFor(this.levelId);
        String msg = levelData.getLevelName();
        this.nameBox = new TextBox(this, this.font, this.width / 2 - 100, 60, 200, 20, msg);
        this.nameBox.focused = true;
        this.nameBox.setMaxLength(32);
    }

    public void removed() {
        Keyboard.enableRepeatEvents(false);
    }

    protected void buttonClicked(Button button) {
        if (button.active) {
            if (button.id == 1) {
                this.minecraft.setScreen(this.lastScreen);
            } else if (button.id == 0) {
                LevelStorageSource levelSource = this.minecraft.getLevelSource();
                levelSource.renameLevel(this.levelId, this.nameBox.getText().trim());
                this.minecraft.setScreen(this.lastScreen);
            }
        }
    }

    protected void keyPressed(char eventCharacter, int eventKey) {
        this.nameBox.keyPressed(eventCharacter, eventKey);
        this.buttons.get(0).active = this.nameBox.getText().trim().length() > 0;
        if (eventCharacter == '\r') {
            this.buttonClicked(this.buttons.get(0));
        }
    }

    protected void mouseClicked(int x, int y, int buttonNum) {
        super.mouseClicked(x, y, buttonNum);
        this.nameBox.mouseClicked(x, y, buttonNum);
    }

    public void render(int xm, int ym, float a) {
        Language language = Language.getInstance();
        this.renderBackground();
        this.drawCenteredString(this.font, language.getElement("selectWorld.renameTitle"), this.width / 2, this.height / 4 - 60 + 20, 16777215);
        this.drawString(this.font, language.getElement("selectWorld.enterName"), this.width / 2 - 100, 47, 10526880);
        this.nameBox.render();
        super.render(xm, ym, a);
    }
}
