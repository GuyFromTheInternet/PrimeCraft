package net.minecraft.stats;

public class GeneralStat extends Stat {
    public GeneralStat(int id, String name, StatValueFormat statValueFormat) {
        super(id, name, statValueFormat);
    }

    public GeneralStat(int id, String name) {
        super(id, name);
    }

    public Stat register() {
        super.register();
        Stats.general.add(this);
        return this;
    }
}
