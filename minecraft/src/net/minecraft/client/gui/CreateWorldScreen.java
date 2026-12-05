package net.minecraft.client.gui;

import java.util.Random;
import net.minecraft.SharedConstants;
import net.minecraft.client.gamemode.SurvivalMode;
import net.minecraft.client.locale.Language;
import net.minecraft.client.platform.Keyboard;
import net.minecraft.world.level.storage.LevelStorageSource;
import util.Mth;

public class CreateWorldScreen extends Screen {
    private Screen lastScreen;
    private TextBox nameBox;
    private TextBox seedBox;
    private String resultFolder;
    private boolean done;

    public CreateWorldScreen(Screen lastScreen) {
        this.lastScreen = lastScreen;
    }

    public void tick() {
        this.nameBox.tick();
        this.seedBox.tick();
    }

    public void init() {
        Language language = Language.getInstance();
        Keyboard.enableRepeatEvents(true);
        this.buttons.clear();
        this.buttons.add(new Button(0, this.width / 2 - 100, this.height / 4 + 96 + 12, language.getElement("selectWorld.create")));
        this.buttons.add(new Button(1, this.width / 2 - 100, this.height / 4 + 120 + 12, language.getElement("gui.cancel")));
        this.nameBox = new TextBox(this, this.font, this.width / 2 - 100, 60, 200, 20, language.getElement("selectWorld.newWorld"));
        this.nameBox.focused = true;
        this.nameBox.setMaxLength(32);
        this.seedBox = new TextBox(this, this.font, this.width / 2 - 100, 116, 200, 20, "");
        this.updateResultFolder();
    }

    private void updateResultFolder() {
        this.resultFolder = this.nameBox.getText().trim();

        for (char ch : SharedConstants.ILLEGAL_FILE_CHARACTERS) {
            this.resultFolder = this.resultFolder.replace(ch, '_');
        }

        if (Mth.isEmpty(this.resultFolder)) {
            this.resultFolder = "World";
        }

        this.resultFolder = getUniqueLevelName(this.minecraft.getLevelSource(), this.resultFolder);
    }

    public static String getUniqueLevelName(LevelStorageSource levelStorageSource, String levelId) {
        while (levelStorageSource.getDataTagFor(levelId) != null) {
            levelId = levelId + "-";
        }

        return levelId;
    }

    public void removed() {
        Keyboard.enableRepeatEvents(false);
    }

    protected void buttonClicked(Button button) {
        if (button.active) {
            if (button.id == 1) {
                this.minecraft.setScreen(this.lastScreen);
            } else if (button.id == 0) {
                this.minecraft.setScreen(null);
                if (this.done) {
                    return;
                }

                this.done = true;
                long seed = new Random().nextLong();
                String str = this.seedBox.getText();
                if (!Mth.isEmpty(str)) {
                    try {
                        long parseLong = Long.parseLong(str);
                        if (parseLong != 0L) {
                            seed = parseLong;
                        }
                    } catch (NumberFormatException e) {
                        seed = str.hashCode();
                    }
                }

                this.minecraft.gameMode = new SurvivalMode(this.minecraft);
                this.minecraft.selectLevel(this.resultFolder, this.nameBox.getText(), seed);
                this.minecraft.setScreen(null);
            }
        }
    }

    protected void keyPressed(char eventCharacter, int eventKey) {
        if (this.nameBox.focused) {
            this.nameBox.keyPressed(eventCharacter, eventKey);
        } else {
            this.seedBox.keyPressed(eventCharacter, eventKey);
        }

        if (eventCharacter == '\r') {
            this.buttonClicked(this.buttons.get(0));
        }

        this.buttons.get(0).active = this.nameBox.getText().length() > 0;
        this.updateResultFolder();
    }

    protected void mouseClicked(int x, int y, int buttonNum) {
        super.mouseClicked(x, y, buttonNum);
        this.nameBox.mouseClicked(x, y, buttonNum);
        this.seedBox.mouseClicked(x, y, buttonNum);
    }

    public void render(int xm, int ym, float a) {
        Language language = Language.getInstance();
        this.renderBackground();
        this.drawCenteredString(this.font, language.getElement("selectWorld.create"), this.width / 2, this.height / 4 - 60 + 20, 16777215);
        this.drawString(this.font, language.getElement("selectWorld.enterName"), this.width / 2 - 100, 47, 10526880);
        this.drawString(this.font, language.getElement("selectWorld.resultFolder") + " " + this.resultFolder, this.width / 2 - 100, 85, 10526880);
        this.drawString(this.font, language.getElement("selectWorld.enterSeed"), this.width / 2 - 100, 104, 10526880);
        this.drawString(this.font, language.getElement("selectWorld.seedInfo"), this.width / 2 - 100, 140, 10526880);
        this.nameBox.render();
        this.seedBox.render();
        super.render(xm, ym, a);
    }

    public void focusNextBox() {
        if (this.nameBox.focused) {
            this.nameBox.setFocus(false);
            this.seedBox.setFocus(true);
        } else {
            this.nameBox.setFocus(true);
            this.seedBox.setFocus(false);
        }
    }
}
