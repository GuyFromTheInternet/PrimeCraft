package net.minecraft.world.level.chunk;

public class DataLayer {
    public final byte[] data;

    public DataLayer(int length) {
        this.data = new byte[length >> 1];
    }

    public DataLayer(byte[] data) {
        this.data = data;
    }

    public int get(int x, int y, int z) {
        int pos = x << 11 | z << 7 | y;
        int slot = pos >> 1;
        int part = pos & 1;
        return part == 0 ? this.data[slot] & 15 : this.data[slot] >> 4 & 15;
    }

    public void set(int x, int y, int z, int val) {
        int pos = x << 11 | z << 7 | y;
        int slot = pos >> 1;
        int part = pos & 1;
        if (part == 0) {
            this.data[slot] = (byte)(this.data[slot] & 240 | val & 15);
        } else {
            this.data[slot] = (byte)(this.data[slot] & 15 | (val & 15) << 4);
        }
    }

    public boolean isValid() {
        return this.data != null;
    }
}
