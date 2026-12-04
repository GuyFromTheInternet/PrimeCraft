package net.minecraft.world.item;

public class CoalItem extends Item {
    public CoalItem(int id) {
        super(id);
        this.setStackedByData(true);
        this.setMaxDamage(0);
    }

    public String getDescriptionId(ItemInstance instance) {
        return instance.getAuxValue() == 1 ? "item.charcoal" : "item.coal";
    }
}
