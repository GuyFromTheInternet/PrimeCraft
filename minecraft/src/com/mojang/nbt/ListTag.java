package com.mojang.nbt;

import java.io.DataInput;
import java.io.DataOutput;
import java.io.IOException;
import java.util.ArrayList;
import java.util.List;

public class ListTag<T extends Tag> extends Tag {
    private List<T> list = new ArrayList<>();
    private byte type;

    void write(DataOutput dos) throws IOException {
        if (this.list.size() > 0) {
            this.type = this.list.get(0).getId();
        } else {
            this.type = 1;
        }

        dos.writeByte(this.type);
        dos.writeInt(this.list.size());

        for (int i = 0; i < this.list.size(); i++) {
            this.list.get(i).write(dos);
        }
    }

    void load(DataInput dis) throws IOException {
        this.type = dis.readByte();
        int size = dis.readInt();
        this.list = new ArrayList<>();

        for (int i = 0; i < size; i++) {
            Tag tag = Tag.newTag(this.type);
            tag.load(dis);
            this.list.add((T)tag);
        }
    }

    public byte getId() {
        return 9;
    }

    public String toString() {
        return "" + this.list.size() + " entries of type " + Tag.getTagName(this.type);
    }

    public void add(T tag) {
        this.type = tag.getId();
        this.list.add(tag);
    }

    public T get(int index) {
        return this.list.get(index);
    }

    /** The tag type id of the elements (as written to disk). */
    public byte getElementType() {
        return this.list.isEmpty() ? this.type : this.list.get(0).getId();
    }

    public int size() {
        return this.list.size();
    }
}
