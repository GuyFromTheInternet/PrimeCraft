package net.minecraft.client.gui;

import java.util.ArrayList;
import java.util.Collections;
import java.util.Comparator;
import java.util.List;
import net.minecraft.client.Lighting;
import net.minecraft.client.locale.Language;
import net.minecraft.client.platform.Mouse;
import net.minecraft.client.renderer.Tesselator;
import net.minecraft.client.renderer.entity.ItemRenderer;
import net.minecraft.client.renderer.gpu.RenderSystem;
import net.minecraft.locale.I18n;
import net.minecraft.stats.ItemStat;
import net.minecraft.stats.PlayerStats;
import net.minecraft.stats.Stat;
import net.minecraft.stats.Stats;
import net.minecraft.world.item.Item;

public class StatisticsScreen extends Screen {
    private static ItemRenderer itemRenderer = new ItemRenderer();
    protected Screen lastScreen;
    protected String title = "Select world";
    private StatisticsScreen.GeneralList generalList;
    private StatisticsScreen.ItemsList itemsList;
    private StatisticsScreen.BlocksList blocksList;
    private PlayerStats stats;
    private ScrolledSelectionList currentList = null;

    public StatisticsScreen(Screen lastScreen, PlayerStats stats) {
        this.lastScreen = lastScreen;
        this.stats = stats;
    }

    public void init() {
        this.title = I18n.get("gui.stats");
        this.generalList = new StatisticsScreen.GeneralList();
        this.generalList.init(this.buttons, 1, 1);
        this.itemsList = new StatisticsScreen.ItemsList();
        this.itemsList.init(this.buttons, 1, 1);
        this.blocksList = new StatisticsScreen.BlocksList();
        this.blocksList.init(this.buttons, 1, 1);
        this.currentList = this.generalList;
        this.addButtons();
    }

    public void addButtons() {
        Language language = Language.getInstance();
        this.buttons.add(new Button(0, this.width / 2 + 4, this.height - 28, 150, 20, language.getElement("gui.done")));
        this.buttons.add(new Button(1, this.width / 2 - 154, this.height - 52, 100, 20, language.getElement("stat.generalButton")));
        Button button2;
        this.buttons.add(button2 = new Button(2, this.width / 2 - 46, this.height - 52, 100, 20, language.getElement("stat.blocksButton")));
        Button button;
        this.buttons.add(button = new Button(3, this.width / 2 + 62, this.height - 52, 100, 20, language.getElement("stat.itemsButton")));
        if (this.blocksList.getNumberOfItems() == 0) {
            button2.active = false;
        }

        if (this.itemsList.getNumberOfItems() == 0) {
            button.active = false;
        }
    }

    protected void buttonClicked(Button button) {
        if (button.active) {
            if (button.id == 0) {
                this.minecraft.setScreen(this.lastScreen);
            } else if (button.id == 1) {
                this.currentList = this.generalList;
            } else if (button.id == 3) {
                this.currentList = this.itemsList;
            } else if (button.id == 2) {
                this.currentList = this.blocksList;
            } else {
                this.currentList.buttonClicked(button);
            }
        }
    }

    public void render(int xm, int ym, float a) {
        this.currentList.render(xm, ym, a);
        this.drawCenteredString(this.font, this.title, this.width / 2, 20, 16777215);
        super.render(xm, ym, a);
    }

    private void renderSlotItem(int x, int y, int id) {
        this.renderSlot(x + 1, y + 1);
        RenderSystem.pushMatrix();
        RenderSystem.rotate(180.0F, 1.0F, 0.0F, 0.0F);
        Lighting.turnOn();
        RenderSystem.popMatrix();
        itemRenderer.renderGuiItem(this.font, this.minecraft.textures, id, 0, Item.items[id].getIcon(0), x + 2, y + 2);
        Lighting.turnOff();
    }

    private void renderSlot(int x, int y) {
        this.renderSlot(x, y, "statistics/slot");
    }

    /** Draws the 18x18 GUI sprite {@code sprite}. */
    private void renderSlot(int x, int y, String sprite) {
        RenderSystem.color(1.0F, 1.0F, 1.0F, 1.0F);
        this.blitSprite(this.minecraft.textures, sprite, x, y, 18, 18);
    }

    class BlocksList extends StatisticsScreen.StatList {
        public BlocksList() {
            this.stats = new ArrayList<>();

            for (ItemStat stat : Stats.blockStats) {
                boolean show = false;
                int id = stat.getItemId();
                if (StatisticsScreen.this.stats.getValue(stat) > 0) {
                    show = true;
                } else if (Stats.itemUsed[id] != null && StatisticsScreen.this.stats.getValue(Stats.itemUsed[id]) > 0) {
                    show = true;
                } else if (Stats.itemCrafted[id] != null && StatisticsScreen.this.stats.getValue(Stats.itemCrafted[id]) > 0) {
                    show = true;
                }

                if (show) {
                    this.stats.add(stat);
                }
            }

            this.comparator = new Comparator<ItemStat>() {
                public int compare(ItemStat s0, ItemStat s1) {
                    int id0 = s0.getItemId();
                    int id1 = s1.getItemId();
                    Stat stat0 = null;
                    Stat stat1 = null;
                    if (BlocksList.this.sortColumn == 2) {
                        stat0 = Stats.blockMined[id0];
                        stat1 = Stats.blockMined[id1];
                    } else if (BlocksList.this.sortColumn == 0) {
                        stat0 = Stats.itemCrafted[id0];
                        stat1 = Stats.itemCrafted[id1];
                    } else if (BlocksList.this.sortColumn == 1) {
                        stat0 = Stats.itemUsed[id0];
                        stat1 = Stats.itemUsed[id1];
                    }

                    if (stat0 != null || stat1 != null) {
                        if (stat0 == null) {
                            return 1;
                        }

                        if (stat1 == null) {
                            return -1;
                        }

                        int v0 = StatisticsScreen.this.stats.getValue(stat0);
                        int v1 = StatisticsScreen.this.stats.getValue(stat1);
                        if (v0 != v1) {
                            return (v0 - v1) * BlocksList.this.sortOrder;
                        }
                    }

                    return id0 - id1;
                }
            };
        }

        protected void renderHeader(int x, int y, Tesselator t) {
            super.renderHeader(x, y, t);
            if (this.pressedColumn == 0) {
                StatisticsScreen.this.renderSlot(x + 115 - 18 + 1, y + 1 + 1, "statistics/item_crafted");
            } else {
                StatisticsScreen.this.renderSlot(x + 115 - 18, y + 1, "statistics/item_crafted");
            }

            if (this.pressedColumn == 1) {
                StatisticsScreen.this.renderSlot(x + 165 - 18 + 1, y + 1 + 1, "statistics/item_used");
            } else {
                StatisticsScreen.this.renderSlot(x + 165 - 18, y + 1, "statistics/item_used");
            }

            if (this.pressedColumn == 2) {
                StatisticsScreen.this.renderSlot(x + 215 - 18 + 1, y + 1 + 1, "statistics/block_mined");
            } else {
                StatisticsScreen.this.renderSlot(x + 215 - 18, y + 1, "statistics/block_mined");
            }
        }

        protected void renderItem(int i, int x, int y, int h, Tesselator t) {
            ItemStat stat = this.getStat(i);
            int id = stat.getItemId();
            StatisticsScreen.this.renderSlotItem(x + 40, y, id);
            this.renderValue((ItemStat)Stats.itemCrafted[id], x + 115, y, i % 2 == 0);
            this.renderValue((ItemStat)Stats.itemUsed[id], x + 165, y, i % 2 == 0);
            this.renderValue(stat, x + 215, y, i % 2 == 0);
        }

        protected String getColumnName(int face) {
            if (face == 0) {
                return "stat.crafted";
            } else {
                return face == 1 ? "stat.used" : "stat.mined";
            }
        }
    }

    class GeneralList extends ScrolledSelectionList {
        public GeneralList() {
            super(StatisticsScreen.this.minecraft, StatisticsScreen.this.width, StatisticsScreen.this.height, 32, StatisticsScreen.this.height - 64, 10);
            this.setRenderSelection(false);
        }

        protected int getNumberOfItems() {
            return Stats.general.size();
        }

        protected void selectItem(int item, boolean doubleClick) {
        }

        protected boolean isSelectedItem(int item) {
            return false;
        }

        protected int getMaxPosition() {
            return this.getNumberOfItems() * 10;
        }

        protected void renderBackground() {
            StatisticsScreen.this.renderBackground();
        }

        protected void renderItem(int i, int x, int y, int h, Tesselator t) {
            Stat stat = Stats.general.get(i);
            StatisticsScreen.this.drawString(StatisticsScreen.this.font, stat.getName(), x + 2, y + 1, i % 2 == 0 ? 16777215 : 9474192);
            String str = stat.formatValue(StatisticsScreen.this.stats.getValue(stat));
            StatisticsScreen.this.drawString(
                StatisticsScreen.this.font, str, x + 2 + 213 - StatisticsScreen.this.font.width(str), y + 1, i % 2 == 0 ? 16777215 : 9474192
            );
        }
    }

    class ItemsList extends StatisticsScreen.StatList {
        public ItemsList() {
            this.stats = new ArrayList<>();

            for (ItemStat stat : Stats.itemStats) {
                boolean show = false;
                int id = stat.getItemId();
                if (StatisticsScreen.this.stats.getValue(stat) > 0) {
                    show = true;
                } else if (Stats.itemBroken[id] != null && StatisticsScreen.this.stats.getValue(Stats.itemBroken[id]) > 0) {
                    show = true;
                } else if (Stats.itemCrafted[id] != null && StatisticsScreen.this.stats.getValue(Stats.itemCrafted[id]) > 0) {
                    show = true;
                }

                if (show) {
                    this.stats.add(stat);
                }
            }

            this.comparator = new Comparator<ItemStat>() {
                public int compare(ItemStat s0, ItemStat s1) {
                    int id0 = s0.getItemId();
                    int id1 = s1.getItemId();
                    Stat stat0 = null;
                    Stat stat1 = null;
                    if (ItemsList.this.sortColumn == 0) {
                        stat0 = Stats.itemBroken[id0];
                        stat1 = Stats.itemBroken[id1];
                    } else if (ItemsList.this.sortColumn == 1) {
                        stat0 = Stats.itemCrafted[id0];
                        stat1 = Stats.itemCrafted[id1];
                    } else if (ItemsList.this.sortColumn == 2) {
                        stat0 = Stats.itemUsed[id0];
                        stat1 = Stats.itemUsed[id1];
                    }

                    if (stat0 != null || stat1 != null) {
                        if (stat0 == null) {
                            return 1;
                        }

                        if (stat1 == null) {
                            return -1;
                        }

                        int v0 = StatisticsScreen.this.stats.getValue(stat0);
                        int v1 = StatisticsScreen.this.stats.getValue(stat1);
                        if (v0 != v1) {
                            return (v0 - v1) * ItemsList.this.sortOrder;
                        }
                    }

                    return id0 - id1;
                }
            };
        }

        protected void renderHeader(int x, int y, Tesselator t) {
            super.renderHeader(x, y, t);
            if (this.pressedColumn == 0) {
                StatisticsScreen.this.renderSlot(x + 115 - 18 + 1, y + 1 + 1, "statistics/item_broken");
            } else {
                StatisticsScreen.this.renderSlot(x + 115 - 18, y + 1, "statistics/item_broken");
            }

            if (this.pressedColumn == 1) {
                StatisticsScreen.this.renderSlot(x + 165 - 18 + 1, y + 1 + 1, "statistics/item_crafted");
            } else {
                StatisticsScreen.this.renderSlot(x + 165 - 18, y + 1, "statistics/item_crafted");
            }

            if (this.pressedColumn == 2) {
                StatisticsScreen.this.renderSlot(x + 215 - 18 + 1, y + 1 + 1, "statistics/item_used");
            } else {
                StatisticsScreen.this.renderSlot(x + 215 - 18, y + 1, "statistics/item_used");
            }
        }

        protected void renderItem(int i, int x, int y, int h, Tesselator t) {
            ItemStat stat = this.getStat(i);
            int id = stat.getItemId();
            StatisticsScreen.this.renderSlotItem(x + 40, y, id);
            this.renderValue((ItemStat)Stats.itemBroken[id], x + 115, y, i % 2 == 0);
            this.renderValue((ItemStat)Stats.itemCrafted[id], x + 165, y, i % 2 == 0);
            this.renderValue(stat, x + 215, y, i % 2 == 0);
        }

        protected String getColumnName(int face) {
            if (face == 1) {
                return "stat.crafted";
            } else {
                return face == 2 ? "stat.used" : "stat.depleted";
            }
        }
    }

    abstract class StatList extends ScrolledSelectionList {
        protected int pressedColumn = -1;
        protected List<ItemStat> stats;
        protected Comparator comparator;
        protected int sortColumn = -1;
        protected int sortOrder = 0;

        protected StatList() {
            super(StatisticsScreen.this.minecraft, StatisticsScreen.this.width, StatisticsScreen.this.height, 32, StatisticsScreen.this.height - 64, 20);
            this.setRenderSelection(false);
            this.setRenderHeader(true, 20);
        }

        protected void selectItem(int item, boolean doubleClick) {
        }

        protected boolean isSelectedItem(int item) {
            return false;
        }

        protected void renderBackground() {
            StatisticsScreen.this.renderBackground();
        }

        protected void renderHeader(int x, int y, Tesselator t) {
            if (!Mouse.isButtonDown(0)) {
                this.pressedColumn = -1;
            }

            if (this.pressedColumn == 0) {
                StatisticsScreen.this.renderSlot(x + 115 - 18, y + 1, "statistics/slot");
            } else {
                StatisticsScreen.this.renderSlot(x + 115 - 18, y + 1, "statistics/header");
            }

            if (this.pressedColumn == 1) {
                StatisticsScreen.this.renderSlot(x + 165 - 18, y + 1, "statistics/slot");
            } else {
                StatisticsScreen.this.renderSlot(x + 165 - 18, y + 1, "statistics/header");
            }

            if (this.pressedColumn == 2) {
                StatisticsScreen.this.renderSlot(x + 215 - 18, y + 1, "statistics/slot");
            } else {
                StatisticsScreen.this.renderSlot(x + 215 - 18, y + 1, "statistics/header");
            }

            if (this.sortColumn != -1) {
                short xo = 79;
                String sortSprite = "statistics/sort_down";
                if (this.sortColumn == 1) {
                    xo = 129;
                } else if (this.sortColumn == 2) {
                    xo = 179;
                }

                if (this.sortOrder == 1) {
                    sortSprite = "statistics/sort_up";
                }

                StatisticsScreen.this.renderSlot(x + xo, y + 1, sortSprite);
            }
        }

        protected void clickedHeader(int headerMouseX, int headerMouseY) {
            this.pressedColumn = -1;
            if (headerMouseX >= 79 && headerMouseX < 115) {
                this.pressedColumn = 0;
            } else if (headerMouseX >= 129 && headerMouseX < 165) {
                this.pressedColumn = 1;
            } else if (headerMouseX >= 179 && headerMouseX < 215) {
                this.pressedColumn = 2;
            }

            if (this.pressedColumn >= 0) {
                this.sortBy(this.pressedColumn);
                StatisticsScreen.this.minecraft.soundEngine.playUI("random.click", 1.0F, 1.0F);
            }
        }

        protected final int getNumberOfItems() {
            return this.stats.size();
        }

        protected final ItemStat getStat(int i) {
            return this.stats.get(i);
        }

        protected abstract String getColumnName(int face);

        protected void renderValue(ItemStat stat, int x, int y, boolean bright) {
            if (stat != null) {
                String str = stat.formatValue(StatisticsScreen.this.stats.getValue(stat));
                StatisticsScreen.this.drawString(StatisticsScreen.this.font, str, x - StatisticsScreen.this.font.width(str), y + 5, bright ? 16777215 : 9474192);
            } else {
                String str = "-";
                StatisticsScreen.this.drawString(StatisticsScreen.this.font, str, x - StatisticsScreen.this.font.width(str), y + 5, bright ? 16777215 : 9474192);
            }
        }

        protected void renderDecorations(int mouseX, int mouseY) {
            if (mouseY >= this.y0 && mouseY <= this.y1) {
                int i = this.getItemAtPosition(mouseX, mouseY);
                int x0 = StatisticsScreen.this.width / 2 - 92 - 16;
                if (i >= 0) {
                    if (mouseX < x0 + 40 || mouseX > x0 + 40 + 20) {
                        return;
                    }

                    ItemStat stat = this.getStat(i);
                    this.renderItemName(stat, mouseX, mouseY);
                } else {
                    String name = "";
                    if (mouseX >= x0 + 115 - 18 && mouseX <= x0 + 115) {
                        name = this.getColumnName(0);
                    } else if (mouseX >= x0 + 165 - 18 && mouseX <= x0 + 165) {
                        name = this.getColumnName(1);
                    } else {
                        if (mouseX < x0 + 215 - 18 || mouseX > x0 + 215) {
                            return;
                        }

                        name = this.getColumnName(2);
                    }

                    name = ("" + Language.getInstance().getElement(name)).trim();
                    if (name.length() > 0) {
                        int x = mouseX + 12;
                        int y = mouseY - 12;
                        int w = StatisticsScreen.this.font.width(name);
                        StatisticsScreen.this.fillGradient(x - 3, y - 3, x + w + 3, y + 8 + 3, -1073741824, -1073741824);
                        StatisticsScreen.this.font.drawShadow(name, x, y, -1);
                    }
                }
            }
        }

        protected void renderItemName(ItemStat stat, int xm, int ym) {
            if (stat != null) {
                Item item = Item.items[stat.getItemId()];
                String name = ("" + Language.getInstance().getElementName(item.getDescriptionId())).trim();
                if (name.length() > 0) {
                    int x = xm + 12;
                    int y = ym - 12;
                    int w = StatisticsScreen.this.font.width(name);
                    StatisticsScreen.this.fillGradient(x - 3, y - 3, x + w + 3, y + 8 + 3, -1073741824, -1073741824);
                    StatisticsScreen.this.font.drawShadow(name, x, y, -1);
                }
            }
        }

        protected void sortBy(int sortColumn) {
            if (sortColumn != this.sortColumn) {
                this.sortColumn = sortColumn;
                this.sortOrder = -1;
            } else if (this.sortOrder == -1) {
                this.sortOrder = 1;
            } else {
                this.sortColumn = -1;
                this.sortOrder = 0;
            }

            Collections.sort(this.stats, this.comparator);
        }
    }
}
