package com.mojang.nbt;

import java.io.DataInput;
import java.io.DataOutput;
import java.io.IOException;

public class ShortTag extends Tag {
    public short data;

    public ShortTag() {
    }

    public ShortTag(short data) {
        this.data = data;
    }

    void write(DataOutput dos) throws IOException {
        dos.writeShort(this.data);
    }

    void load(DataInput dis) throws IOException {
        this.data = dis.readShort();
    }

    public byte getId() {
        return 2;
    }

    public String toString() {
        return "" + this.data;
    }
}
