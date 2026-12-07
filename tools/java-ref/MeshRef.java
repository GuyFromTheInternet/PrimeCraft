import java.io.OutputStream;
import java.io.PrintStream;
import java.util.ArrayList;
import java.util.HashMap;
import java.util.List;
import java.util.Map;
import net.minecraft.client.renderer.texture.Icon;
import net.minecraft.client.renderer.texture.IconRegister;
import net.minecraft.world.item.Item;
import net.minecraft.world.level.tile.Tile;

/**
 * Reference data from the Java PrimeCraft for WP14's parity tests (crates/render/tests/), and its speed.
 *
 *   JAVA="C:/Program Files/Java/jdk-25/bin/java.exe"
 *   L=D:/Downoloads/MinecraftMod/libraries/org/lwjgl/lwjgl/3.4.3
 *   CP="D:/Downoloads/MinecraftMod/minecraft/bin;$L/lwjgl-3.4.3.jar;$L/lwjgl-3.4.3-natives-windows.jar"
 *   "$JAVA" -cp "$CP" tools/java-ref/MeshRef.java icons > crates/render/src/terrain/block_textures.in
 *
 * "icons" prints the names Tile.registerAllIcons registers on the block atlas, in order, as a Rust array's items.
 *
 * Keep this file ASCII. Nothing here starts the game or a window. The Tesselator keeps its vertices in memory from
 * LWJGL, which needs only its jar and natives on the class path, not a GL context.
 */
public class MeshRef {
    /** An icon at its place in a made-up 32 x 32 grid of icons: the n-th name registered is cell n. */
    static class GridIcon implements Icon {
        final String name;
        final float u0;
        final float u1;
        final float v0;
        final float v1;

        GridIcon(String name, int cell) {
            this.name = name;
            float cx = cell % 32;
            float cy = cell / 32;
            this.u0 = cx / 32.0F;
            this.u1 = (cx + 1.0F) / 32.0F;
            this.v0 = cy / 32.0F;
            this.v1 = (cy + 1.0F) / 32.0F;
        }

        public String getName() {
            return this.name;
        }

        public int getWidth() {
            return 16;
        }

        public int getHeight() {
            return 16;
        }

        public float getU0() {
            return this.u0;
        }

        public float getU1() {
            return this.u1;
        }

        public float getV0() {
            return this.v0;
        }

        public float getV1() {
            return this.v1;
        }

        /** As AtlasSprite.getU. */
        public float getU(double offset) {
            return this.u0 + (float)((double)(this.u1 - this.u0) * offset / 16.0);
        }

        public float getV(double offset) {
            return this.v0 + (float)((double)(this.v1 - this.v0) * offset / 16.0);
        }
    }

    static class GridRegister implements IconRegister {
        final Map<String, Icon> icons = new HashMap<>();
        final List<String> order = new ArrayList<>();
        final Icon missing = new GridIcon("<missing>", 32 * 32 - 1);

        public Icon registerIcon(String name) {
            Icon icon = this.icons.get(name);
            if (icon == null) {
                icon = new GridIcon(name, this.order.size());
                this.icons.put(name, icon);
                this.order.add(name);
            }

            return icon;
        }

        public Icon getMissingIcon() {
            return this.missing;
        }
    }

    static GridRegister blockIcons;

    public static void main(String[] args) throws Exception {
        // Class loading prints counts of achievements and recipes; keep them out of the data.
        PrintStream stdout = System.out;
        System.setOut(new PrintStream(OutputStream.nullOutputStream()));
        Tile.tiles[1].getClass();
        Item.items[256].getClass();
        System.setOut(stdout);
        blockIcons = new GridRegister();
        Tile.registerAllIcons(blockIcons);

        String mode = args.length > 0 ? args[0] : "";
        if (mode.equals("icons")) {
            StringBuilder sb = new StringBuilder("[\n");
            for (String name : blockIcons.order) {
                sb.append("    \"").append(name).append("\",\n");
            }

            sb.append("]\n");
            System.out.print(sb);
        } else {
            throw new IllegalArgumentException("mode: icons");
        }
    }
}
