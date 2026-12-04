package net.minecraft.world.level.storage;

import java.io.DataInputStream;
import java.io.DataOutputStream;
import java.io.File;
import java.io.IOException;
import java.lang.ref.Reference;
import java.lang.ref.SoftReference;
import java.util.HashMap;
import java.util.Map;

public class RegionFiles {
    private static final Map<File, Reference> files = new HashMap<>();

    private RegionFiles() {
    }

    public static synchronized RegionFile get(File dir, int x, int z) {
        File regionDir = new File(dir, "region");
        File file = new File(regionDir, "r." + (x >> 5) + "." + (z >> 5) + ".mcr");
        Reference reference = files.get(file);
        if (reference != null) {
            RegionFile regionFile = (RegionFile)reference.get();
            if (regionFile != null) {
                return regionFile;
            }
        }

        if (!regionDir.exists()) {
            regionDir.mkdirs();
        }

        if (files.size() >= 256) {
            closeAll();
        }

        RegionFile regionFile = new RegionFile(file);
        files.put(file, new SoftReference<>(regionFile));
        return regionFile;
    }

    public static synchronized void closeAll() {
        for (Reference value : files.values()) {
            try {
                RegionFile regionFile = (RegionFile)value.get();
                if (regionFile != null) {
                    regionFile.close();
                }
            } catch (IOException e) {
                e.printStackTrace();
            }
        }

        files.clear();
    }

    public static int takeAddedBytes(File dir, int x, int z) {
        RegionFile regionFile = get(dir, x, z);
        return regionFile.takeAddedBytes();
    }

    public static DataInputStream getChunkInput(File dir, int x, int z) {
        RegionFile regionFile = get(dir, x, z);
        return regionFile.readChunk(x & 31, z & 31);
    }

    public static DataOutputStream getChunkOutput(File dir, int x, int z) {
        RegionFile regionFile = get(dir, x, z);
        return regionFile.getChunkOutput(x & 31, z & 31);
    }
}
