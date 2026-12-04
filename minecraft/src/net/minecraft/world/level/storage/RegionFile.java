package net.minecraft.world.level.storage;

import java.io.ByteArrayInputStream;
import java.io.ByteArrayOutputStream;
import java.io.DataInputStream;
import java.io.DataOutputStream;
import java.io.File;
import java.io.IOException;
import java.io.RandomAccessFile;
import java.util.ArrayList;
import java.util.zip.DeflaterOutputStream;
import java.util.zip.GZIPInputStream;
import java.util.zip.InflaterInputStream;

public class RegionFile {
    private static final byte[] emptyChunk = new byte[4096];
    private final File filename;
    private RandomAccessFile file;
    private final int[] offsets;
    private final int[] chunkTimes;
    private ArrayList<Boolean> sectorFree;
    private int addedBytes;
    private long lastModified = 0L;

    public RegionFile(File filename) {
        this.offsets = new int[1024];
        this.chunkTimes = new int[1024];
        this.filename = filename;
        this.logLine("REGION LOAD " + this.filename);
        this.addedBytes = 0;

        try {
            if (filename.exists()) {
                this.lastModified = filename.lastModified();
            }

            this.file = new RandomAccessFile(filename, "rw");
            if (this.file.length() < 4096L) {
                for (int i = 0; i < 1024; i++) {
                    this.file.writeInt(0);
                }

                for (int i = 0; i < 1024; i++) {
                    this.file.writeInt(0);
                }

                this.addedBytes += 8192;
            }

            if ((this.file.length() & 4095L) != 0L) {
                for (int i = 0; i < (this.file.length() & 4095L); i++) {
                    this.file.write(0);
                }
            }

            int sectors = (int)this.file.length() / 4096;
            this.sectorFree = new ArrayList<>(sectors);

            for (int i = 0; i < sectors; i++) {
                this.sectorFree.add(true);
            }

            this.sectorFree.set(0, false);
            this.sectorFree.set(1, false);
            this.file.seek(0L);

            for (int i = 0; i < 1024; i++) {
                int offset = this.file.readInt();
                this.offsets[i] = offset;
                if (offset != 0 && (offset >> 8) + (offset & 0xFF) <= this.sectorFree.size()) {
                    for (int j = 0; j < (offset & 0xFF); j++) {
                        this.sectorFree.set((offset >> 8) + j, false);
                    }
                }
            }

            for (int i = 0; i < 1024; i++) {
                int time = this.file.readInt();
                this.chunkTimes[i] = time;
            }
        } catch (IOException e) {
            e.printStackTrace();
        }
    }

    public synchronized int takeAddedBytes() {
        int bytes = this.addedBytes;
        this.addedBytes = 0;
        return bytes;
    }

    private void log(String msg) {
    }

    private void logLine(String msg) {
        this.log(msg + "\n");
    }

    private void logChunk(String type, int x, int z, String msg) {
        this.log("REGION " + type + " " + this.filename.getName() + "[" + x + "," + z + "] = " + msg);
    }

    private void logChunk(String type, int x, int z, int size, String msg) {
        this.log("REGION " + type + " " + this.filename.getName() + "[" + x + "," + z + "] " + size + "B = " + msg);
    }

    private void logChunkLine(String type, int x, int y, String msg) {
        this.logChunk(type, x, y, msg + "\n");
    }

    public synchronized DataInputStream readChunk(int x, int z) {
        if (this.isOutOfBounds(x, z)) {
            this.logChunkLine("READ", x, z, "out of bounds");
            return null;
        }

        try {
            int offset = this.getOffset(x, z);
            if (offset == 0) {
                return null;
            } else {
                int sectorNum = offset >> 8;
                int sectors = offset & 0xFF;
                if (sectorNum + sectors > this.sectorFree.size()) {
                    this.logChunkLine("READ", x, z, "invalid sector");
                    return null;
                } else {
                    this.file.seek(sectorNum * 4096);
                    int length = this.file.readInt();
                    if (length > 4096 * sectors) {
                        this.logChunkLine("READ", x, z, "invalid length: " + length + " > 4096 * " + sectors);
                        return null;
                    } else {
                        byte version = this.file.readByte();
                        if (version == 1) {
                            byte[] data = new byte[length - 1];
                            this.file.read(data);
                            return new DataInputStream(new GZIPInputStream(new ByteArrayInputStream(data)));
                        } else if (version == 2) {
                            byte[] data = new byte[length - 1];
                            this.file.read(data);
                            return new DataInputStream(new InflaterInputStream(new ByteArrayInputStream(data)));
                        } else {
                            this.logChunkLine("READ", x, z, "unknown version " + version);
                            return null;
                        }
                    }
                }
            }
        } catch (IOException e) {
            this.logChunkLine("READ", x, z, "exception");
            return null;
        }
    }

    public DataOutputStream getChunkOutput(int x, int z) {
        return this.isOutOfBounds(x, z) ? null : new DataOutputStream(new DeflaterOutputStream(new RegionFile.ChunkOutput(x, z)));
    }

    protected synchronized void writeChunk(int x, int z, byte[] data, int size) {
        try {
            int offset = this.getOffset(x, z);
            int sectorNum = offset >> 8;
            int sectorCount = offset & 0xFF;
            int sectorsNeeded = (size + 5) / 4096 + 1;
            if (sectorsNeeded >= 256) {
                return;
            }

            if (sectorNum != 0 && sectorCount == sectorsNeeded) {
                this.logChunk("SAVE", x, z, size, "rewrite");
                this.write(sectorNum, data, size);
            } else {
                for (int i = 0; i < sectorCount; i++) {
                    this.sectorFree.set(sectorNum + i, true);
                }

                int index = this.sectorFree.indexOf(true);
                int slot = 0;
                if (index != -1) {
                    for (int i = index; i < this.sectorFree.size(); i++) {
                        if (slot != 0) {
                            if (this.sectorFree.get(i)) {
                                slot++;
                            } else {
                                slot = 0;
                            }
                        } else if (this.sectorFree.get(i)) {
                            index = i;
                            slot = 1;
                        }

                        if (slot >= sectorsNeeded) {
                            break;
                        }
                    }
                }

                if (slot >= sectorsNeeded) {
                    this.logChunk("SAVE", x, z, size, "reuse");
                    sectorNum = index;
                    this.setOffset(x, z, sectorNum << 8 | sectorsNeeded);

                    for (int i = 0; i < sectorsNeeded; i++) {
                        this.sectorFree.set(sectorNum + i, false);
                    }

                    this.write(sectorNum, data, size);
                } else {
                    this.logChunk("SAVE", x, z, size, "grow");
                    this.file.seek(this.file.length());
                    sectorNum = this.sectorFree.size();

                    for (int i = 0; i < sectorsNeeded; i++) {
                        this.file.write(emptyChunk);
                        this.sectorFree.add(false);
                    }

                    this.addedBytes += 4096 * sectorsNeeded;
                    this.write(sectorNum, data, size);
                    this.setOffset(x, z, sectorNum << 8 | sectorsNeeded);
                }
            }

            this.setChunkTime(x, z, (int)(System.currentTimeMillis() / 1000L));
        } catch (IOException e) {
            e.printStackTrace();
        }
    }

    private void write(int sectorNum, byte[] data, int size) throws IOException {
        this.logLine(" " + sectorNum);
        this.file.seek(sectorNum * 4096);
        this.file.writeInt(size + 1);
        this.file.writeByte(2);
        this.file.write(data, 0, size);
    }

    private boolean isOutOfBounds(int x, int z) {
        return x < 0 || x >= 32 || z < 0 || z >= 32;
    }

    private int getOffset(int x, int z) {
        return this.offsets[x + z * 32];
    }

    public boolean hasChunk(int x, int z) {
        return this.getOffset(x, z) != 0;
    }

    private void setOffset(int x, int z, int offset) throws IOException {
        this.offsets[x + z * 32] = offset;
        this.file.seek((x + z * 32) * 4);
        this.file.writeInt(offset);
    }

    private void setChunkTime(int x, int z, int time) throws IOException {
        this.chunkTimes[x + z * 32] = time;
        this.file.seek(4096 + (x + z * 32) * 4);
        this.file.writeInt(time);
    }

    public void close() throws IOException {
        this.file.close();
    }

    class ChunkOutput extends ByteArrayOutputStream {
        private int x;
        private int z;

        public ChunkOutput(int x, int z) {
            super(8096);
            this.x = x;
            this.z = z;
        }

        public void close() {
            RegionFile.this.writeChunk(this.x, this.z, this.buf, this.count);
        }
    }
}
