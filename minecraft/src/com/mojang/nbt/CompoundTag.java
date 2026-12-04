package com.mojang.nbt;

import java.io.DataInput;
import java.io.DataOutput;
import java.io.IOException;
import java.util.Collection;
import java.util.HashMap;
import java.util.Map;

public class CompoundTag extends Tag {
    private Map<String, Tag> tags = new HashMap<>();

    void write(DataOutput dos) throws IOException {
        for (Tag it : this.tags.values()) {
            Tag.writeNamedTag(it, dos);
        }

        dos.writeByte(0);
    }

    void load(DataInput dis) throws IOException {
        this.tags.clear();

        Tag tag;
        while ((tag = Tag.readNamedTag(dis)).getId() != 0) {
            this.tags.put(tag.getName(), tag);
        }
    }

    public Collection<Tag> getAllTags() {
        return this.tags.values();
    }

    public byte getId() {
        return 10;
    }

    /** The tag stored under name, or null. */
    public Tag get(String name) {
        return this.tags.get(name);
    }

    public void remove(String name) {
        this.tags.remove(name);
    }

    public void put(String name, Tag tag) {
        this.tags.put(name, tag.setName(name));
    }

    public void putByte(String name, byte value) {
        this.tags.put(name, new ByteTag(value).setName(name));
    }

    public void putShort(String name, short value) {
        this.tags.put(name, new ShortTag(value).setName(name));
    }

    public void putInt(String name, int value) {
        this.tags.put(name, new IntTag(value).setName(name));
    }

    public void putLong(String name, long value) {
        this.tags.put(name, new LongTag(value).setName(name));
    }

    public void putFloat(String name, float value) {
        this.tags.put(name, new FloatTag(value).setName(name));
    }

    public void putDouble(String name, double value) {
        this.tags.put(name, new DoubleTag(value).setName(name));
    }

    public void putString(String name, String value) {
        this.tags.put(name, new StringTag(value).setName(name));
    }

    public void putByteArray(String name, byte[] value) {
        this.tags.put(name, new ByteArrayTag(value).setName(name));
    }

    public void putCompound(String name, CompoundTag value) {
        this.tags.put(name, value.setName(name));
    }

    public void putBoolean(String string, boolean val) {
        this.putByte(string, (byte)(val ? 1 : 0));
    }

    public boolean contains(String name) {
        return this.tags.containsKey(name);
    }

    public byte getByte(String name) {
        return !this.tags.containsKey(name) ? 0 : ((ByteTag)this.tags.get(name)).data;
    }

    public short getShort(String name) {
        return !this.tags.containsKey(name) ? 0 : ((ShortTag)this.tags.get(name)).data;
    }

    public int getInt(String name) {
        return !this.tags.containsKey(name) ? 0 : ((IntTag)this.tags.get(name)).data;
    }

    public long getLong(String name) {
        return !this.tags.containsKey(name) ? 0L : ((LongTag)this.tags.get(name)).data;
    }

    public float getFloat(String name) {
        return !this.tags.containsKey(name) ? 0.0F : ((FloatTag)this.tags.get(name)).data;
    }

    public double getDouble(String name) {
        return !this.tags.containsKey(name) ? 0.0 : ((DoubleTag)this.tags.get(name)).data;
    }

    public String getString(String name) {
        return !this.tags.containsKey(name) ? "" : ((StringTag)this.tags.get(name)).data;
    }

    public byte[] getByteArray(String name) {
        return !this.tags.containsKey(name) ? new byte[0] : ((ByteArrayTag)this.tags.get(name)).data;
    }

    public CompoundTag getCompound(String name) {
        return !this.tags.containsKey(name) ? new CompoundTag() : (CompoundTag)this.tags.get(name);
    }

    public ListTag<? extends Tag> getList(String name) {
        return !this.tags.containsKey(name) ? new ListTag<>() : (ListTag)this.tags.get(name);
    }

    public boolean getBoolean(String string) {
        return this.getByte(string) != 0;
    }

    public String toString() {
        return "" + this.tags.size() + " entries";
    }
}
