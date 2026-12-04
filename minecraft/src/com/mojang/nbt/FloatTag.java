package com.mojang.nbt;

import java.io.DataInput;
import java.io.DataOutput;
import java.io.IOException;

public class FloatTag extends Tag {
    public float data;

    public FloatTag() {
    }

    public FloatTag(float data) {
        this.data = data;
    }

    void write(DataOutput dos) throws IOException {
        dos.writeFloat(this.data);
    }

    void load(DataInput dis) throws IOException {
        this.data = dis.readFloat();
    }

    public byte getId() {
        return 5;
    }

    public String toString() {
        return "" + this.data;
    }
}
