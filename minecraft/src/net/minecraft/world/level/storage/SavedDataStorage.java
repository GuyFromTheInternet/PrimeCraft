package net.minecraft.world.level.storage;

import com.mojang.nbt.CompoundTag;
import com.mojang.nbt.NbtIo;
import com.mojang.nbt.ShortTag;
import com.mojang.nbt.Tag;
import java.io.DataInputStream;
import java.io.DataOutputStream;
import java.io.File;
import java.io.FileInputStream;
import java.io.FileOutputStream;
import java.util.ArrayList;
import java.util.HashMap;
import java.util.List;
import java.util.Map;

public class SavedDataStorage {
    private LevelStorage levelStorage;
    private Map<String, SavedData> dataMap = new HashMap<>();
    private List<SavedData> dataList = new ArrayList<>();
    private Map<String, Short> idCounts = new HashMap<>();

    public SavedDataStorage(LevelStorage levelStorage) {
        this.levelStorage = levelStorage;
        this.loadIdCounts();
    }

    public SavedData get(Class clazz, String id) {
        SavedData data = this.dataMap.get(id);
        if (data != null) {
            return data;
        }

        if (this.levelStorage != null) {
            try {
                File file = this.levelStorage.getDataFile(id);
                if (file != null && file.exists()) {
                    try {
                        data = (SavedData)clazz.getConstructor(String.class).newInstance(id);
                    } catch (Exception e) {
                        throw new RuntimeException("Failed to instantiate " + clazz.toString(), e);
                    }

                    FileInputStream fis = new FileInputStream(file);
                    CompoundTag tag = NbtIo.readCompressed(fis);
                    fis.close();
                    data.load(tag.getCompound("data"));
                }
            } catch (Exception e) {
                e.printStackTrace();
            }
        }

        if (data != null) {
            this.dataMap.put(id, data);
            this.dataList.add(data);
        }

        return data;
    }

    public void set(String id, SavedData savedData) {
        if (savedData == null) {
            throw new RuntimeException("Can't set null data");
        }

        if (this.dataMap.containsKey(id)) {
            this.dataList.remove(this.dataMap.remove(id));
        }

        this.dataMap.put(id, savedData);
        this.dataList.add(savedData);
    }

    public void save() {
        for (int i = 0; i < this.dataList.size(); i++) {
            SavedData savedData = this.dataList.get(i);
            if (savedData.isDirty()) {
                this.save(savedData);
                savedData.setDirty(false);
            }
        }
    }

    private void save(SavedData savedData) {
        if (this.levelStorage != null) {
            try {
                File file = this.levelStorage.getDataFile(savedData.id);
                if (file != null) {
                    CompoundTag tag = new CompoundTag();
                    savedData.save(tag);
                    CompoundTag root = new CompoundTag();
                    root.putCompound("data", tag);
                    FileOutputStream fos = new FileOutputStream(file);
                    NbtIo.writeCompressed(root, fos);
                    fos.close();
                }
            } catch (Exception e) {
                e.printStackTrace();
            }
        }
    }

    private void loadIdCounts() {
        try {
            this.idCounts.clear();
            if (this.levelStorage == null) {
                return;
            }

            File file = this.levelStorage.getDataFile("idcounts");
            if (file != null && file.exists()) {
                DataInputStream dis = new DataInputStream(new FileInputStream(file));
                CompoundTag tag = NbtIo.read(dis);
                dis.close();

                for (Tag allTag : tag.getAllTags()) {
                    if (allTag instanceof ShortTag) {
                        ShortTag shortTag = (ShortTag)allTag;
                        String name = shortTag.getName();
                        short data = shortTag.data;
                        this.idCounts.put(name, data);
                    }
                }
            }
        } catch (Exception e) {
            e.printStackTrace();
        }
    }

    public int getNextId(String id) {
        Short count = this.idCounts.get(id);
        if (count == null) {
            count = (short)0;
        } else {
            count = (short)(count + 1);
        }

        this.idCounts.put(id, count);
        if (this.levelStorage == null) {
            return count;
        }

        try {
            File file = this.levelStorage.getDataFile("idcounts");
            if (file != null) {
                CompoundTag tag = new CompoundTag();

                for (String name : this.idCounts.keySet()) {
                    short value = this.idCounts.get(name);
                    tag.putShort(name, value);
                }

                DataOutputStream dos = new DataOutputStream(new FileOutputStream(file));
                NbtIo.write(tag, dos);
                dos.close();
            }
        } catch (Exception e) {
            e.printStackTrace();
        }

        return count;
    }
}
