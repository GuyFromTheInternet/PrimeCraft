package net.minecraft.stats;

import java.text.DecimalFormat;
import java.text.NumberFormat;
import java.util.Locale;
import java.util.function.Supplier;
import net.minecraft.locale.I18n;
import net.minecraft.world.item.Item;
import net.minecraft.world.level.tile.Tile;

public class Stat {
    public final int id;
    /** Looks the name up in the current language each time, so that it follows a change of language. */
    private final Supplier<String> name;
    public boolean localOnly = false;
    public String mapId;
    private final StatValueFormat valueFormat;
    private static NumberFormat integerFormat = NumberFormat.getIntegerInstance(Locale.US);
    public static StatValueFormat plainFormat = new StatValueFormat() {
        public String format(int value) {
            return Stat.integerFormat.format(value);
        }
    };
    private static DecimalFormat decimalFormat = new DecimalFormat("########0.00");
    public static StatValueFormat timeFormat = new StatValueFormat() {
        public String format(int value) {
            double seconds = value / 20.0;
            double minutes = seconds / 60.0;
            double hours = minutes / 60.0;
            double days = hours / 24.0;
            double years = days / 365.0;
            if (years > 0.5) {
                return I18n.get("stat.unit.years", Stat.decimalFormat.format(years));
            } else if (days > 0.5) {
                return I18n.get("stat.unit.days", Stat.decimalFormat.format(days));
            } else if (hours > 0.5) {
                return I18n.get("stat.unit.hours", Stat.decimalFormat.format(hours));
            } else {
                return minutes > 0.5 ? I18n.get("stat.unit.minutes", Stat.decimalFormat.format(minutes)) : I18n.get("stat.unit.seconds", "" + seconds);
            }
        }
    };
    public static StatValueFormat distanceFormat = new StatValueFormat() {
        public String format(int value) {
            int cm = value;
            double meters = cm / 100.0;
            double km = meters / 1000.0;
            if (km > 0.5) {
                return I18n.get("stat.unit.km", Stat.decimalFormat.format(km));
            } else {
                return meters > 0.5 ? I18n.get("stat.unit.m", Stat.decimalFormat.format(meters)) : I18n.get("stat.unit.cm", "" + value);
            }
        }
    };

    public Stat(int id, Supplier<String> name, StatValueFormat valueFormat) {
        this.id = id;
        this.name = name;
        this.valueFormat = valueFormat;
    }

    public Stat(int id, Supplier<String> name) {
        this(id, name, plainFormat);
    }

    /** A name that is the text of a language key. */
    public static Supplier<String> translated(String key) {
        return () -> I18n.get(key);
    }

    /** A name made from a language key whose text takes the block's name, such as "%1$s Mined". */
    public static Supplier<String> translated(String key, Tile tile) {
        return () -> I18n.get(key, tile.getName());
    }

    /** A name made from a language key whose text takes the item's name, such as "%1$s Crafted". */
    public static Supplier<String> translated(String key, Item item) {
        return () -> I18n.get(key, item.getName());
    }

    /** The name in the current language. */
    public String getName() {
        return this.name.get();
    }

    public Stat setLocalOnly() {
        this.localOnly = true;
        return this;
    }

    public Stat register() {
        if (Stats.idToStatMap.containsKey(this.id)) {
            throw new RuntimeException("Duplicate stat id: \"" + Stats.idToStatMap.get(this.id).getName() + "\" and \"" + this.getName() + "\" at id " + this.id);
        }

        Stats.allStats.add(this);
        Stats.idToStatMap.put(this.id, this);
        this.mapId = AchievementIds.get(this.id);
        return this;
    }

    public boolean isAchievement() {
        return false;
    }

    public String formatValue(int value) {
        return this.valueFormat.format(value);
    }

    public String toString() {
        return this.getName();
    }
}
