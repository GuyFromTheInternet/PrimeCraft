package net.minecraft.world.level.storage;

import com.mojang.nbt.CompoundTag;

public abstract class SavedData {
    public final String id;
    private boolean dirty;

    public SavedData(String id) {
        this.id = id;
    }

    public abstract void load(CompoundTag tag);

    public abstract void save(CompoundTag tag);

    public void setDirty() {
        this.setDirty(true);
    }

    public void setDirty(boolean dirty) {
        this.dirty = dirty;
    }

    public boolean isDirty() {
        return this.dirty;
    }
}
