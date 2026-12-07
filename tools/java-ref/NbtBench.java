import com.mojang.nbt.CompoundTag;
import com.mojang.nbt.NbtIo;
import java.io.ByteArrayInputStream;
import java.io.ByteArrayOutputStream;
import java.io.DataInputStream;
import java.io.DataOutputStream;
import java.io.File;
import java.nio.file.Files;
import java.util.ArrayList;
import java.util.List;
import java.util.zip.DeflaterOutputStream;
import java.util.zip.InflaterInputStream;

/**
 * Java's NbtIo on every chunk of every region file under a folder, for comparison with pc-storage's java_saves test.
 * The region files are only read (as bytes; RegionFile itself opens them for writing). Two passes; the second, with
 * the JIT warm, is the one reported.
 *
 *   "C:/Program Files/Java/jdk-25/bin/java.exe" -Xmx2g -cp D:/Downoloads/MinecraftMod/minecraft/bin \
 *       tools/java-ref/NbtBench.java D:/Downoloads/MinecraftMod
 *
 * ASCII only.
 */
public class NbtBench {
    static void find(File dir, List<File> out) {
        File[] files = dir.listFiles();
        if (files == null) {
            return;
        }
        for (File f : files) {
            if (f.isDirectory()) {
                find(f, out);
            } else if (f.getName().endsWith(".mcr")) {
                out.add(f);
            }
        }
    }

    public static void main(String[] args) throws Exception {
        List<File> files = new ArrayList<>();
        find(new File(args[0]), files);
        for (int pass = 0; pass < 2; pass++) {
            long chunks = 0;
            long nbt = 0;
            long tRead = 0;
            long tWrite = 0;
            long tDeflate = 0;
            for (File file : files) {
                byte[] b = Files.readAllBytes(file.toPath());
                for (int i = 0; i < 1024; i++) {
                    int offset = (b[i * 4] & 255) << 24 | (b[i * 4 + 1] & 255) << 16 | (b[i * 4 + 2] & 255) << 8 | (b[i * 4 + 3] & 255);
                    int sector = offset >> 8;
                    if (offset == 0 || (sector + (offset & 255)) * 4096 > b.length) {
                        continue;
                    }
                    int at = sector * 4096;
                    int length = (b[at] & 255) << 24 | (b[at + 1] & 255) << 16 | (b[at + 2] & 255) << 8 | (b[at + 3] & 255);
                    if (b[at + 4] != 2 || length <= 1 || at + 4 + length > b.length) {
                        continue;
                    }
                    long t0 = System.nanoTime();
                    CompoundTag tag = NbtIo.read(new DataInputStream(new InflaterInputStream(new ByteArrayInputStream(b, at + 5, length - 1))));
                    long t1 = System.nanoTime();
                    ByteArrayOutputStream bos = new ByteArrayOutputStream(1 << 17);
                    NbtIo.write(tag, new DataOutputStream(bos));
                    long t2 = System.nanoTime();
                    ByteArrayOutputStream zos = new ByteArrayOutputStream(8096);
                    DeflaterOutputStream d = new DeflaterOutputStream(zos);
                    bos.writeTo(d);
                    d.close();
                    long t3 = System.nanoTime();
                    tRead += t1 - t0;
                    tWrite += t2 - t1;
                    tDeflate += t3 - t2;
                    chunks++;
                    nbt += bos.size();
                }
            }
            System.out.printf("pass %d: %d files, %d chunks, %.1f MB NBT%n", pass, files.size(), chunks, nbt / 1e6);
            System.out.printf("read (inflate + parse) %.0f MB/s, %.0f us a chunk; write %.0f MB/s; deflate %.0f MB/s; "
                + "write + deflate %.0f MB/s, %.0f us a chunk%n",
                nbt / 1e6 / (tRead / 1e9), tRead / 1e3 / chunks, nbt / 1e6 / (tWrite / 1e9), nbt / 1e6 / (tDeflate / 1e9),
                nbt / 1e6 / ((tWrite + tDeflate) / 1e9), (tWrite + tDeflate) / 1e3 / chunks);
        }
    }
}
