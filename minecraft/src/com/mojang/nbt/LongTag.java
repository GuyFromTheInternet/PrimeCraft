package com.mojang.nbt;

import java.io.DataInput;
import java.io.DataOutput;
import java.io.IOException;

public class LongTag extends Tag {
    public long data;

    public LongTag() {
    }

    public LongTag(long data) {
        this.data = data;
    }

    void write(DataOutput dos) throws IOException {
        dos.writeLong(this.data);
    }

    void load(DataInput dis) throws IOException {
        this.data = dis.readLong();
    }

    public byte getId() {
        return 4;
    }

    public String toString() {
        return "" + this.data;
    }
}
