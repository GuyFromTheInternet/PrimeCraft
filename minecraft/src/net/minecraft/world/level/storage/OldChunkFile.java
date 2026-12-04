package net.minecraft.world.level.storage;

import java.io.File;
import java.util.regex.Matcher;

class OldChunkFile implements Comparable<OldChunkFile> {
    private final File file;
    private final int x;
    private final int z;

    public OldChunkFile(File file) {
        this.file = file;
        Matcher matcher = McRegionLevelStorageSource.ChunkNameFilter.PATTERN.matcher(file.getName());
        if (matcher.matches()) {
            this.x = Integer.parseInt(matcher.group(1), 36);
            this.z = Integer.parseInt(matcher.group(2), 36);
        } else {
            this.x = 0;
            this.z = 0;
        }
    }

    public int compareTo(OldChunkFile that) {
        int rx0 = this.x >> 5;
        int rx1 = that.x >> 5;
        if (rx0 == rx1) {
            int rz0 = this.z >> 5;
            int rz1 = that.z >> 5;
            return rz0 - rz1;
        } else {
            return rx0 - rx1;
        }
    }

    public File getFile() {
        return this.file;
    }

    public int getX() {
        return this.x;
    }

    public int getZ() {
        return this.z;
    }
}
