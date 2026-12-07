import com.mojang.nbt.CompoundTag;
import com.mojang.nbt.NbtIo;
import java.io.ByteArrayOutputStream;
import java.io.DataOutputStream;
import java.io.FileInputStream;
import java.io.FileOutputStream;
import java.io.PrintStream;
import net.minecraft.world.level.storage.LevelData;

/**
 * Reference data for pc-storage's LevelData tests (crates/storage/tests/saves.rs), from the Java game's own LevelData
 * on JDK 25, and the test player file written as b1.7.3's server writes one (NbtIo.writeCompressed of an unnamed
 * compound):
 *
 *   "C:/Program Files/Java/jdk-25/bin/java.exe" -cp D:/Downoloads/MinecraftMod/minecraft/bin tools/java-ref/LevelDataRef.java \
 *       crates/storage/tests/data/level.dat crates/storage/tests/data/player.dat > crates/storage/tests/data/level_data_ref.txt
 *
 * LastPlayed is the clock's in createTag; each tag here has it put back to a fixed value (the key keeps its place).
 * ASCII only.
 */
public class LevelDataRef {
    static PrintStream out;

    static String hex(CompoundTag tag) throws Exception {
        ByteArrayOutputStream bos = new ByteArrayOutputStream();
        NbtIo.write(tag, new DataOutputStream(bos));
        StringBuilder sb = new StringBuilder();
        for (byte x : bos.toByteArray()) {
            sb.append(Character.forDigit((x >> 4) & 15, 16)).append(Character.forDigit(x & 15, 16));
        }
        return sb.toString();
    }

    static void getters(String key, LevelData d) {
        out.println(key + " " + d.getSeed() + " " + d.getXSpawn() + " " + d.getYSpawn() + " " + d.getZSpawn() + " "
            + d.getTime() + " " + d.getLastPlayed() + " " + d.getSizeOnDisk() + " " + d.getDimension() + " "
            + d.getStorageVersion() + " " + d.getRainTime() + " " + d.isRaining() + " " + d.getThunderTime() + " "
            + d.isThundering() + " " + (d.getLoadedPlayerTag() != null));
    }

    public static void main(String[] args) throws Exception {
        out = new PrintStream(new java.io.FileOutputStream(java.io.FileDescriptor.out), false, "US-ASCII");

        CompoundTag fresh = new LevelData(-4977390124364893117L, "New World").createTag();
        fresh.putLong("LastPlayed", 1234567890123L);
        out.println("new " + hex(fresh));

        LevelData d = new LevelData(42L, "Mundo \u00f1");
        d.setSpawn(1, 64, -3);
        d.setXSpawn(7);
        d.setTime(24000L);
        d.setSizeOnDisk(123456L);
        d.setRaining(true);
        d.setRainTime(500);
        d.setThundering(true);
        d.setThunderTime(-1);
        d.setStorageVersion(19132);
        d.setLevelName("Renamed \u044f");
        getters("setters-get", d);
        CompoundTag set = d.createTag();
        set.putLong("LastPlayed", 1L);
        out.println("setters " + hex(set));

        CompoundTag root = NbtIo.readCompressed(new FileInputStream(args[0]));
        CompoundTag data = root.getCompound("Data");
        LevelData loaded = new LevelData(data);
        getters("file-get", loaded);
        CompoundTag again = loaded.createTag();
        again.putLong("LastPlayed", loaded.getLastPlayed());
        out.println("file-data " + hex(data));
        out.println("file-again " + hex(again));
        CompoundTag copy = new LevelData(loaded).createTag();
        copy.putLong("LastPlayed", 5L);
        out.println("file-copy " + hex(copy));

        CompoundTag player = loaded.getLoadedPlayerTag();
        String name = player.getName();
        player.setName("");
        NbtIo.writeCompressed(player, new FileOutputStream(args[1]));
        out.println("player " + hex(player));
        player.setName(name);

        CompoundTag empty = new LevelData(new CompoundTag()).createTag();
        empty.putLong("LastPlayed", 0L);
        out.println("empty " + hex(empty));
        out.flush();
    }
}
