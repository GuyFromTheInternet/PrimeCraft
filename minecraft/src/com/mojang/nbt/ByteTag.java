package com.mojang.nbt;

import java.io.DataInput;
import java.io.DataOutput;
import java.io.IOException;

public class ByteTag extends Tag {
    public byte data;

    public ByteTag() {
    }

    public ByteTag(byte data) {
        this.data = data;
    }

    void write(DataOutput dos) throws IOException {
        dos.writeByte(this.data);
    }

    void load(DataInput dis) throws IOException {
        this.data = dis.readByte();
    }

    public byte getId() {
        return 1;
    }

    public String toString() {
        return "" + this.data;
    }
}
