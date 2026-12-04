package com.mojang.nbt;

import java.io.DataInput;
import java.io.DataOutput;
import java.io.IOException;

public class StringTag extends Tag {
    public String data;

    public StringTag() {
    }

    public StringTag(String name) {
        this.data = name;
        if (name == null) {
            throw new IllegalArgumentException("Empty string not allowed");
        }
    }

    void write(DataOutput dos) throws IOException {
        dos.writeUTF(this.data);
    }

    void load(DataInput dis) throws IOException {
        this.data = dis.readUTF();
    }

    public byte getId() {
        return 8;
    }

    public String toString() {
        return "" + this.data;
    }
}
