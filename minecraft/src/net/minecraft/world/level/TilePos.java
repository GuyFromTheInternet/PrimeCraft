package net.minecraft.world.level;

public class TilePos {
    public final int x;
    public final int y;
    public final int z;

    public TilePos(int x, int y, int z) {
        this.x = x;
        this.y = y;
        this.z = z;
    }

    public boolean equals(Object that) {
        if (!(that instanceof TilePos)) {
            return false;
        }

        TilePos tilePos = (TilePos)that;
        return tilePos.x == this.x && tilePos.y == this.y && tilePos.z == this.z;
    }

    public int hashCode() {
        return this.x * 8976890 + this.y * 981131 + this.z;
    }
}
