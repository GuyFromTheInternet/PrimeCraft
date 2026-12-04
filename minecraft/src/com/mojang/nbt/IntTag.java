package com.mojang.nbt;

import java.io.DataInput;
import java.io.DataOutput;
import java.io.IOException;

public class IntTag extends Tag {
    public int data;

    public IntTag() {
    }

    public IntTag(int data) {
        this.data = data;
    }

    void write(DataOutput dos) throws IOException {
        dos.writeInt(this.data);
    }

    void load(DataInput dis) throws IOException {
        this.data = dis.readInt();
    }

    public byte getId() {
        return 3;
    }

    public String toString() {
        return "" + this.data;
    }
}
