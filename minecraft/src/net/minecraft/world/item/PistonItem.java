package net.minecraft.world.item;

public class PistonItem extends TileItem {
    public PistonItem(int id) {
        super(id);
    }

    public int getLevelDataForAuxValue(int auxValue) {
        return 7;
    }
}
