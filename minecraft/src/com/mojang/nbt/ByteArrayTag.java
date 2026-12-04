package com.mojang.nbt;

import java.io.DataInput;
import java.io.DataOutput;
import java.io.IOException;

public class ByteArrayTag extends Tag {
    public byte[] data;

    public ByteArrayTag() {
    }

    public ByteArrayTag(byte[] data) {
        this.data = data;
    }

    void write(DataOutput dos) throws IOException {
        dos.writeInt(this.data.length);
        dos.write(this.data);
    }

    void load(DataInput dis) throws IOException {
        int length = dis.readInt();
        this.data = new byte[length];
        dis.readFully(this.data);
    }

    public byte getId() {
        return 7;
    }

    public String toString() {
        return "[" + this.data.length + " bytes]";
    }
}
