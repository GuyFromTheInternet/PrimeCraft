package net.minecraft.client.gui;

import java.text.DateFormat;
import java.text.SimpleDateFormat;
import java.util.Collections;
import java.util.Date;
import java.util.List;
import net.minecraft.client.gamemode.SurvivalMode;
import net.minecraft.client.locale.Language;
import net.minecraft.client.renderer.Tesselator;
import net.minecraft.locale.I18n;
import net.minecraft.world.level.storage.LevelStorageSource;
import net.minecraft.world.level.storage.LevelSummary;
import util.Mth;

public class SelectWorldScreen extends Screen {
    private final DateFormat dateFormat = new SimpleDateFormat();
    protected Screen lastScreen;
    protected String title = "Select world";
    private boolean done = false;
    private int selectedWorld;
    private List<LevelSummary> levels;
    private SelectWorldScreen.WorldSelectionList worldsList;
    private String worldText;
    private String conversionText;
    private boolean deleting;
    private Button bRename;
    private Button bSelect;
    private Button bDelete;

    public SelectWorldScreen(Screen lastScreen) {
        this.lastScreen = lastScreen;
    }

    public void init() {
        Language language = Language.getInstance();
        this.title = language.getElement("selectWorld.title");
        this.worldText = language.getElement("selectWorld.world");
        this.conversionText = language.getElement("selectWorld.conversion");
        this.loadLevelSource();
        this.worldsList = new SelectWorldScreen.WorldSelectionList();
        this.worldsList.init(this.buttons, 4, 5);
        this.postInit();
    }

    private void loadLevelSource() {
        LevelStorageSource levelSource = this.minecraft.getLevelSource();
        this.levels = levelSource.getLevelList();
        Collections.sort(this.levels);
        this.selectedWorld = -1;
    }

    protected String getWorldId(int i) {
        return this.levels.get(i).getId();
    }

    protected String getWorldName(int i) {
        String name = this.levels.get(i).getName();
        if (name == null || Mth.isEmpty(name)) {
            Language language = Language.getInstance();
            name = language.getElement("selectWorld.world") + " " + (i + 1);
        }

        return name;
    }

    public void postInit() {
        Language language = Language.getInstance();
        this.buttons.add(this.bSelect = new Button(1, this.width / 2 - 154, this.height - 52, 150, 20, language.getElement("selectWorld.select")));
        this.buttons.add(this.bRename = new Button(6, this.width / 2 - 154, this.height - 28, 70, 20, language.getElement("selectWorld.rename")));
        this.buttons.add(this.bDelete = new Button(2, this.width / 2 - 74, this.height - 28, 70, 20, language.getElement("selectWorld.delete")));
        this.buttons.add(new Button(3, this.width / 2 + 4, this.height - 52, 150, 20, language.getElement("selectWorld.create")));
        this.buttons.add(new Button(0, this.width / 2 + 4, this.height - 28, 150, 20, language.getElement("gui.cancel")));
        this.bSelect.active = false;
        this.bRename.active = false;
        this.bDelete.active = false;
    }

    protected void buttonClicked(Button button) {
        if (button.active) {
            if (button.id == 2) {
                String worldName = this.getWorldName(this.selectedWorld);
                if (worldName != null) {
                    this.deleting = true;
                    Language language = Language.getInstance();
                    String title1 = language.getElement("selectWorld.deleteQuestion");
                    String title2 = "'" + worldName + "' " + language.getElement("selectWorld.deleteWarning");
                    String yesButton = language.getElement("selectWorld.deleteButton");
                    String noButton = language.getElement("gui.cancel");
                    ConfirmScreen screen = new ConfirmScreen(this, title1, title2, yesButton, noButton, this.selectedWorld);
                    this.minecraft.setScreen(screen);
                }
            } else if (button.id == 1) {
                this.worldSelected(this.selectedWorld);
            } else if (button.id == 3) {
                this.minecraft.setScreen(new CreateWorldScreen(this));
            } else if (button.id == 6) {
                this.minecraft.setScreen(new RenameWorldScreen(this, this.getWorldId(this.selectedWorld)));
            } else if (button.id == 0) {
                this.minecraft.setScreen(this.lastScreen);
            } else {
                this.worldsList.buttonClicked(button);
            }
        }
    }

    public void worldSelected(int i) {
        this.minecraft.setScreen(null);
        if (!this.done) {
            this.done = true;
            this.minecraft.gameMode = new SurvivalMode(this.minecraft);
            String levelId = this.getWorldId(i);
            if (levelId == null) {
                levelId = "World" + i;
            }

            this.minecraft.selectLevel(levelId, this.getWorldName(i), 0L);
            this.minecraft.setScreen(null);
        }
    }

    public void confirmResult(boolean result, int id) {
        if (this.deleting) {
            this.deleting = false;
            if (result) {
                LevelStorageSource levelSource = this.minecraft.getLevelSource();
                levelSource.clearAll();
                levelSource.deleteLevel(this.getWorldId(id));
                this.loadLevelSource();
            }

            this.minecraft.setScreen(this);
        }
    }

    public void render(int xm, int ym, float a) {
        this.worldsList.render(xm, ym, a);
        this.drawCenteredString(this.font, this.title, this.width / 2, 20, 16777215);
        super.render(xm, ym, a);
    }

    class WorldSelectionList extends ScrolledSelectionList {
        public WorldSelectionList() {
            super(SelectWorldScreen.this.minecraft, SelectWorldScreen.this.width, SelectWorldScreen.this.height, 32, SelectWorldScreen.this.height - 64, 36);
        }

        protected int getNumberOfItems() {
            return SelectWorldScreen.this.levels.size();
        }

        protected void selectItem(int item, boolean doubleClick) {
            SelectWorldScreen.this.selectedWorld = item;
            boolean active = SelectWorldScreen.this.selectedWorld >= 0 && SelectWorldScreen.this.selectedWorld < this.getNumberOfItems();
            SelectWorldScreen.this.bSelect.active = active;
            SelectWorldScreen.this.bRename.active = active;
            SelectWorldScreen.this.bDelete.active = active;
            if (doubleClick && active) {
                SelectWorldScreen.this.worldSelected(item);
            }
        }

        protected boolean isSelectedItem(int item) {
            return item == SelectWorldScreen.this.selectedWorld;
        }

        protected int getMaxPosition() {
            return SelectWorldScreen.this.levels.size() * 36;
        }

        protected void renderBackground() {
            SelectWorldScreen.this.renderBackground();
        }

        protected void renderItem(int i, int x, int y, int h, Tesselator t) {
            LevelSummary levelSummary = SelectWorldScreen.this.levels.get(i);
            String name = levelSummary.getName();
            if (name == null || Mth.isEmpty(name)) {
                name = SelectWorldScreen.this.worldText + " " + (i + 1);
            }

            String str = levelSummary.getId();
            str = str + " (" + SelectWorldScreen.this.dateFormat.format(new Date(levelSummary.getLastPlayed()));
            long size = levelSummary.getSizeOnDisk();
            str = str + ", " + I18n.get("selectWorld.sizeMB", (float)(size / 1024L * 100L / 1024L) / 100.0F) + ")";
            String info = "";
            if (levelSummary.requiresConversion()) {
                info = SelectWorldScreen.this.conversionText + " " + info;
            }

            SelectWorldScreen.this.drawString(SelectWorldScreen.this.font, name, x + 2, y + 1, 16777215);
            SelectWorldScreen.this.drawString(SelectWorldScreen.this.font, str, x + 2, y + 12, 8421504);
            SelectWorldScreen.this.drawString(SelectWorldScreen.this.font, info, x + 2, y + 12 + 10, 8421504);
        }
    }
}
