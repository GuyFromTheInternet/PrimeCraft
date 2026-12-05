package net.minecraft.stats;

public class ItemStat extends Stat {
    private final int itemId;

    public ItemStat(int id, java.util.function.Supplier<String> name, int itemId) {
        super(id, name);
        this.itemId = itemId;
    }

    public int getItemId() {
        return this.itemId;
    }
}
