package net.minecraft.stats;

import java.text.DecimalFormat;
import java.text.NumberFormat;
import java.util.Locale;

public class Stat {
    public final int id;
    public final String name;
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
                return Stat.decimalFormat.format(years) + " y";
            } else if (days > 0.5) {
                return Stat.decimalFormat.format(days) + " d";
            } else if (hours > 0.5) {
                return Stat.decimalFormat.format(hours) + " h";
            } else {
                return minutes > 0.5 ? Stat.decimalFormat.format(minutes) + " m" : seconds + " s";
            }
        }
    };
    public static StatValueFormat distanceFormat = new StatValueFormat() {
        public String format(int value) {
            int cm = value;
            double meters = cm / 100.0;
            double km = meters / 1000.0;
            if (km > 0.5) {
                return Stat.decimalFormat.format(km) + " km";
            } else {
                return meters > 0.5 ? Stat.decimalFormat.format(meters) + " m" : value + " cm";
            }
        }
    };

    public Stat(int id, String name, StatValueFormat valueFormat) {
        this.id = id;
        this.name = name;
        this.valueFormat = valueFormat;
    }

    public Stat(int id, String name) {
        this(id, name, plainFormat);
    }

    public Stat setLocalOnly() {
        this.localOnly = true;
        return this;
    }

    public Stat register() {
        if (Stats.idToStatMap.containsKey(this.id)) {
            throw new RuntimeException("Duplicate stat id: \"" + Stats.idToStatMap.get(this.id).name + "\" and \"" + this.name + "\" at id " + this.id);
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
        return this.name;
    }
}
