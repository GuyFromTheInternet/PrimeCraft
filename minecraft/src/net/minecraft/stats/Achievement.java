package net.minecraft.stats;

import net.minecraft.locale.I18n;
import net.minecraft.world.item.Item;
import net.minecraft.world.item.ItemInstance;
import net.minecraft.world.level.tile.Tile;

public class Achievement extends Stat {
    public final int x;
    public final int y;
    public final Achievement parent;
    private final String descriptionKey;
    private DescriptionFormatter descriptionFormatter;
    public final ItemInstance icon;
    private boolean otherFrame;

    public Achievement(int id, String name, int x, int y, Item item, Achievement achievement) {
        this(id, name, x, y, new ItemInstance(item), achievement);
    }

    public Achievement(int id, String name, int x, int y, Tile tile, Achievement achievement) {
        this(id, name, x, y, new ItemInstance(tile), achievement);
    }

    public Achievement(int id, String name, int x, int y, ItemInstance icon, Achievement parent) {
        super(5242880 + id, Stat.translated("achievement." + name));
        this.icon = icon;
        this.descriptionKey = "achievement." + name + ".desc";
        this.x = x;
        this.y = y;
        if (x < Achievements.minX) {
            Achievements.minX = x;
        }

        if (y < Achievements.minY) {
            Achievements.minY = y;
        }

        if (x > Achievements.maxX) {
            Achievements.maxX = x;
        }

        if (y > Achievements.maxY) {
            Achievements.maxY = y;
        }

        this.parent = parent;
    }

    public Achievement setLocalOnly() {
        this.localOnly = true;
        return this;
    }

    public Achievement setOtherFrame() {
        this.otherFrame = true;
        return this;
    }

    public Achievement register() {
        super.register();
        Achievements.achievements.add(this);
        return this;
    }

    public boolean isAchievement() {
        return true;
    }

    public String getDescription() {
        String description = I18n.get(this.descriptionKey);
        return this.descriptionFormatter != null ? this.descriptionFormatter.format(description) : description;
    }

    public Achievement setDescriptionFormatter(DescriptionFormatter descriptionFormatter) {
        this.descriptionFormatter = descriptionFormatter;
        return this;
    }

    public boolean hasOtherFrame() {
        return this.otherFrame;
    }
}
