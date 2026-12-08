import java.util.HashSet;
import java.util.Random;
import net.minecraft.world.level.ChunkPos;
import net.minecraft.world.level.TilePos;

/**
 * Prints reference data for pc-world's JavaHashSet test (crates/world/tests/java_hash_set_parity.rs): java.util.HashSet
 * of b1.7.3's ChunkPos and TilePos, and of Integer, through adds, removes and clears, with the set's iteration order
 * after each step that matters. Run with JDK 25:
 *
 *   JAVA="C:/Program Files/Java/jdk-25/bin/java.exe"
 *   "$JAVA" -cp "D:/Downoloads/MinecraftMod/minecraft/bin" tools/java-ref/HashSetRef.java \
 *     | gzip -9n > crates/world/tests/data/java_hash_set.txt.gz
 *
 * Lines:
 *   new chunk|tile|int    a new, empty set of that key
 *   a k... 0|1            add(key) and what it gave; a chunk is "x z", a tile "x y z", an int one number
 *   r k... 0|1            remove(key) and what it gave
 *   clear                 clear()
 *   o n k...              the set's size and its keys in iteration order
 *
 * The keys are picked to fill buckets: the spawner's squares of chunks, whose hash puts (x ^ z) in the low bits;
 * random chunks and ints added and removed in a small range, so that buckets grow into trees and shrink back; and
 * spheres of blocks as explosions blow them.
 */
public class HashSetRef {
    static final StringBuilder out = new StringBuilder();
    static String kind;
    static HashSet<Object> set;

    static String key(Object k) {
        if (k instanceof ChunkPos c) {
            return c.x + " " + c.z;
        }
        if (k instanceof TilePos t) {
            return t.x + " " + t.y + " " + t.z;
        }
        return k.toString();
    }

    static void fresh(String k) {
        kind = k;
        set = new HashSet<>();
        out.append("new ").append(k).append('\n');
    }

    static void add(Object k) {
        out.append("a ").append(key(k)).append(set.add(k) ? " 1" : " 0").append('\n');
    }

    static void remove(Object k) {
        out.append("r ").append(key(k)).append(set.remove(k) ? " 1" : " 0").append('\n');
    }

    static void order() {
        out.append("o ").append(set.size());
        for (Object k : set) {
            out.append(' ').append(key(k));
        }
        out.append('\n');
    }

    public static void main(String[] args) {
        out.append("# java.util.HashSet orders from tools/java-ref/HashSetRef.java; its comment says how to make this file").append('\n');
        Random r = new Random(11L);

        // The spawner: a 17 x 17 square of chunks round each player, cleared and filled again each tick.
        fresh("chunk");
        for (int round = 0; round < 4; round++) {
            out.append("clear\n");
            set.clear();
            int players = 1 + r.nextInt(3);
            for (int p = 0; p < players; p++) {
                int px = r.nextInt(200) - 100;
                int pz = r.nextInt(200) - 100;
                for (int x = -8; x <= 8; x++) {
                    for (int z = -8; z <= 8; z++) {
                        add(new ChunkPos(px + x, pz + z));
                    }
                }
            }
            order();
        }

        // Chunks added and removed at random in a small square.
        fresh("chunk");
        for (int i = 0; i < 3000; i++) {
            ChunkPos c = new ChunkPos(r.nextInt(40) - 20, r.nextInt(40) - 20);
            if (r.nextInt(10) < 6) {
                add(c);
            } else {
                remove(c);
            }
            if (i % 250 == 249) {
                order();
            }
        }

        // Ints crowded into four buckets: trees made, split, shrunk and untreeified.
        fresh("int");
        for (int i = 0; i < 4000; i++) {
            int k = (r.nextInt(60) - 30) * 1024 + r.nextInt(4);
            if (r.nextInt(10) < 6) {
                add(k);
            } else {
                remove(k);
            }
            if (i % 200 == 199) {
                order();
            }
        }
        for (int i = 0; i < 400; i++) {
            remove((r.nextInt(60) - 30) * 1024 + r.nextInt(4));
            if (i % 50 == 49) {
                order();
            }
        }

        // Explosions: the blocks of a ball, some left out, each blast a new set.
        for (int blast = 0; blast < 4; blast++) {
            fresh("tile");
            int cx = r.nextInt(64) - 32;
            int cy = 20 + r.nextInt(80);
            int cz = r.nextInt(64) - 32;
            int rad = 2 + r.nextInt(6);
            for (int x = -rad; x <= rad; x++) {
                for (int y = -rad; y <= rad; y++) {
                    for (int z = -rad; z <= rad; z++) {
                        if (x * x + y * y + z * z <= rad * rad && r.nextInt(4) != 0) {
                            add(new TilePos(cx + x, cy + y, cz + z));
                        }
                    }
                }
            }
            order();
        }

        System.out.print(out);
    }
}
