import java.io.OutputStream;
import java.io.PrintStream;
import java.util.Arrays;
import java.util.Map;
import java.util.TreeMap;

/**
 * Prints the stats the Java game's players were awarded in another reference program's scenes, for pc-world's
 * parity tests (item_parity.rs, block_parity.rs and entity_parity.rs compare them after their scenes). It runs the
 * program as its own main would, with its output thrown away, then prints one line:
 *
 *   awards <program> <args> = <stat id>=<count> ...
 *
 * with the counts summed over the program's players (EntityRef.RefPlayer and BlockRef.RefPlayer), by stat id. Each
 * scene runs in a process of its own, as the programs' data were made. Build the agent as agent/EntityRefAgent.java
 * says, then:
 *
 *   JAVA="C:/Program Files/Java/jdk-25/bin/java.exe"
 *   CP="D:/Downoloads/MinecraftMod/minecraft/bin;target/entityref/agent.jar"
 *   RUN=("$JAVA" -javaagent:target/entityref/agent.jar -cp "$CP" tools/java-ref/AwardsRef.java)
 *   { "${RUN[@]}" ItemRef clicks; "${RUN[@]}" ItemRef uses; "${RUN[@]}" BlockRef scenes tools/java-ref/blockscenes;
 *     "${RUN[@]}" EntityRef scene; "${RUN[@]}" EntityRef fight; } | gzip -9n > crates/world/tests/data/stats_awards.txt.gz.new
 *
 * (then rename the .new file over the old one). Keep this file ASCII.
 */
public class AwardsRef {
    public static void main(String[] args) throws Exception {
        PrintStream stdout = System.out;
        System.setOut(new PrintStream(OutputStream.nullOutputStream()));
        String[] rest = Arrays.copyOfRange(args, 1, args.length);
        switch (args[0]) {
            case "ItemRef" -> ItemRef.main(rest);
            case "BlockRef" -> BlockRef.main(rest);
            case "EntityRef" -> EntityRef.main(rest);
            default -> throw new IllegalArgumentException("program: ItemRef, BlockRef or EntityRef");
        }
        TreeMap<Integer, Integer> awards = new TreeMap<>(EntityRef.RefPlayer.AWARDS);
        BlockRef.RefPlayer.AWARDS.forEach((id, count) -> awards.merge(id, count, Integer::sum));
        StringBuilder line = new StringBuilder("awards ").append(String.join(" ", args)).append(" =");
        for (Map.Entry<Integer, Integer> e : awards.entrySet()) {
            line.append(' ').append(e.getKey()).append('=').append(e.getValue());
        }
        stdout.print(line.append('\n'));
        stdout.flush();
    }
}
