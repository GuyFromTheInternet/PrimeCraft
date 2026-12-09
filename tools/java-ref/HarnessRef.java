import com.mojang.nbt.CompoundTag;
import com.mojang.nbt.ListTag;
import com.mojang.nbt.NbtIo;
import java.io.ByteArrayOutputStream;
import java.io.DataOutputStream;
import java.io.ObjectOutputStream;
import java.util.Random;

/**
 * Prints the bytes the Java harness's worldhash feeds its digests, for pc-harness's hash test
 * (crates/harness/tests/world_hash.rs):
 *
 *   javac -cp D:/Downoloads/MinecraftMod/minecraft/bin -d target/java-ref tools/java-ref/HarnessRef.java
 *   java -cp "D:/Downoloads/MinecraftMod/minecraft/bin;target/java-ref" HarnessRef > crates/harness/tests/data/harness_ref.txt.new
 *
 * then rename the .new file over the old one (with JDK 25). Keep this file ASCII.
 *
 * Lines: "random <seed> <gaussians drawn> <hex of ObjectOutputStream.writeObject(random)>" and
 * "nbt <name> <hex of NbtIo.write(tag)>".
 */
public class HarnessRef {
    public static void main(String[] args) throws Exception {
        StringBuilder out = new StringBuilder();
        for (long seed : new long[]{0L, 42L, -1L, 8675309L, Long.MIN_VALUE}) {
            for (int gaussians = 0; gaussians <= 3; gaussians++) {
                Random r = new Random(seed);
                r.nextInt();
                for (int i = 0; i < gaussians; i++) {
                    r.nextGaussian();
                }
                ByteArrayOutputStream bytes = new ByteArrayOutputStream();
                try (ObjectOutputStream oos = new ObjectOutputStream(bytes)) {
                    oos.writeObject(r);
                }
                out.append("random ").append(seed).append(' ').append(gaussians).append(' ').append(hex(bytes.toByteArray())).append('\n');
            }
        }

        CompoundTag chest = new CompoundTag();
        chest.putString("id", "Chest");
        chest.putInt("x", 4);
        chest.putInt("y", 64);
        chest.putInt("z", -6);
        ListTag items = new ListTag();
        CompoundTag item = new CompoundTag();
        item.putByte("Slot", (byte)3);
        item.putShort("id", (short)280);
        item.putByte("Count", (byte)2);
        item.putShort("Damage", (short)0);
        items.add(item);
        chest.put("Items", items);
        out.append("nbt chest ").append(hex(nbt(chest))).append('\n');

        CompoundTag mob = new CompoundTag();
        ListTag pos = new ListTag();
        pos.add(new com.mojang.nbt.DoubleTag(0.5));
        pos.add(new com.mojang.nbt.DoubleTag(64.0));
        pos.add(new com.mojang.nbt.DoubleTag(-3.25));
        mob.put("Pos", pos);
        mob.putShort("Health", (short)10);
        mob.putFloat("FallDistance", 0.0F);
        mob.putShort("Fire", (short)-1);
        mob.putShort("Air", (short)300);
        mob.putByte("OnGround", (byte)1);
        mob.putBoolean("Saddle", false);
        out.append("nbt mob ").append(hex(nbt(mob))).append('\n');
        System.out.print(out);
    }

    static byte[] nbt(CompoundTag tag) throws Exception {
        ByteArrayOutputStream bytes = new ByteArrayOutputStream();
        try (DataOutputStream dos = new DataOutputStream(bytes)) {
            NbtIo.write(tag, dos);
        }
        return bytes.toByteArray();
    }

    static String hex(byte[] b) {
        StringBuilder sb = new StringBuilder();
        for (byte x : b) {
            sb.append(String.format("%02x", x));
        }
        return sb.toString();
    }
}
