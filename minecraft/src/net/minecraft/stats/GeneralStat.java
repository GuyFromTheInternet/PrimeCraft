package net.minecraft.stats;

import java.util.function.Supplier;

public class GeneralStat extends Stat {
    public GeneralStat(int id, Supplier<String> name, StatValueFormat statValueFormat) {
        super(id, name, statValueFormat);
    }

    public GeneralStat(int id, Supplier<String> name) {
        super(id, name);
    }

    public Stat register() {
        super.register();
        Stats.general.add(this);
        return this;
    }
}
