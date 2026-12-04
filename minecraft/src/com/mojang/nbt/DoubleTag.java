package com.mojang.nbt;

import java.io.DataInput;
import java.io.DataOutput;
import java.io.IOException;

public class DoubleTag extends Tag {
    public double data;

    public DoubleTag() {
    }

    public DoubleTag(double data) {
        this.data = data;
    }

    void write(DataOutput dos) throws IOException {
        dos.writeDouble(this.data);
    }

    void load(DataInput dis) throws IOException {
        this.data = dis.readDouble();
    }

    public byte getId() {
        return 6;
    }

    public String toString() {
        return "" + this.data;
    }
}
