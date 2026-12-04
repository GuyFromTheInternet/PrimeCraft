package com.mojang.nbt;

import java.io.DataInput;
import java.io.DataOutput;
import java.io.IOException;

public class EndTag extends Tag {
    void load(DataInput dis) throws IOException {
    }

    void write(DataOutput dos) throws IOException {
    }

    public byte getId() {
        return 0;
    }

    public String toString() {
        return "END";
    }
}
