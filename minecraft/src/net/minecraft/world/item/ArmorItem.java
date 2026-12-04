package net.minecraft.world.item;

public class ArmorItem extends Item {
    private static final int[] defensePerSlot = new int[]{3, 8, 6, 3};
    private static final int[] healthPerSlot = new int[]{11, 16, 15, 13};
    public final int tier;
    public final int slot;
    public final int defense;
    /** Which /armor/ model texture the item is drawn with when worn. */
    public final int renderIndex;

    public ArmorItem(int id, int tier, int renderIndex, int slot) {
        super(id);
        this.tier = tier;
        this.slot = slot;
        this.renderIndex = renderIndex;
        this.defense = defensePerSlot[slot];
        this.setMaxDamage(healthPerSlot[slot] * 3 << tier);
        this.maxStackSize = 1;
    }
}
