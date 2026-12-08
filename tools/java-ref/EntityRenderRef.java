import java.io.FileOutputStream;
import java.io.OutputStreamWriter;
import java.io.PrintWriter;
import java.nio.ByteBuffer;
import java.nio.ByteOrder;
import java.nio.charset.StandardCharsets;
import java.util.IdentityHashMap;
import java.util.LinkedHashMap;
import java.util.Map;
import java.util.Random;
import java.util.function.Supplier;
import java.util.zip.GZIPOutputStream;
import net.minecraft.client.model.BoatModel;
import net.minecraft.client.model.ChickenModel;
import net.minecraft.client.model.CowModel;
import net.minecraft.client.model.CreeperModel;
import net.minecraft.client.model.GhastModel;
import net.minecraft.client.model.HumanoidModel;
import net.minecraft.client.model.MinecartModel;
import net.minecraft.client.model.Model;
import net.minecraft.client.model.PigModel;
import net.minecraft.client.model.SheepFurModel;
import net.minecraft.client.model.SheepModel;
import net.minecraft.client.model.SignModel;
import net.minecraft.client.model.SkeletonModel;
import net.minecraft.client.model.SlimeModel;
import net.minecraft.client.model.SpiderModel;
import net.minecraft.client.model.SquidModel;
import net.minecraft.client.model.WolfModel;
import net.minecraft.client.model.ZombieModel;
import net.minecraft.client.renderer.gpu.Matrix4f;
import net.minecraft.client.renderer.gpu.RenderSystem;

/**
 * Reference data from the Java PrimeCraft for WP17's parity tests (crates/render/tests/entity_parity.rs): how its
 * models are posed and built, drawn with no OpenGL context through GlStubAgent.
 *
 *   JDK="C:/Program Files/Java/jdk-25/bin"
 *   "$JDK/javac" -d target/glstub/agent tools/java-ref/agent/GlStubAgent.java
 *   printf 'Premain-Class: GlStubAgent\n' > target/glstub/manifest.txt
 *   "$JDK/jar" cfm target/glstub/agent.jar target/glstub/manifest.txt -C target/glstub/agent .
 *   L=D:/Downoloads/MinecraftMod/libraries/org/lwjgl/lwjgl/3.4.3
 *   CP="D:/Downoloads/MinecraftMod/minecraft/bin;$L/lwjgl-3.4.3.jar;$L/lwjgl-3.4.3-natives-windows.jar;target/glstub/agent.jar"
 *   "$JDK/java" -javaagent:target/glstub/agent.jar -cp "$CP" tools/java-ref/EntityRenderRef.java models \
 *     crates/render/tests/data/models.txt.gz
 *
 * "models" renders every model in poses drawn from a seeded generator, with the model-view matrix starting from
 * identity, and writes for each pose its inputs and each part's draw: the mesh drawn and the model-view matrix then.
 * Each mesh's vertices are written once, as built, as hex bytes in the game's vertex layout.
 *
 *   CPF="$CP;D:/Downoloads/MinecraftMod/minecraft/jars/deobfuscated.jar"
 *   "$JDK/java" -javaagent:target/glstub/agent.jar -cp "$CPF" tools/java-ref/EntityRenderRef.java font \
 *     crates/render/tests/data/font.txt.gz
 *
 * "font" builds the Font from b1.7.3's font sheet and PrimeCraft's Cyrillic page (read where they are: nothing of
 * them is written but their glyphs' widths), and writes each glyph's width, the glyph of each character, and the
 * widths, wrapped heights and wrapped lines of test strings. Strings are written as hex UTF-8.
 */
public class EntityRenderRef {
    static PrintWriter out;
    static final Map<Object, Integer> meshIds = new IdentityHashMap<>();
    static final Map<Object, String> meshBytes = new IdentityHashMap<>();

    public static void main(String[] args) throws Exception {
        String what = args[0];
        out = new PrintWriter(new OutputStreamWriter(new GZIPOutputStream(new FileOutputStream(args[1])), StandardCharsets.UTF_8));
        if (what.equals("models")) {
            models();
        } else if (what.equals("font")) {
            font();
        } else {
            throw new IllegalArgumentException(what);
        }
        out.close();
    }

    static String hex(ByteBuffer b, int count) {
        StringBuilder s = new StringBuilder();
        ByteBuffer d = b.duplicate();
        d.position(0);
        for (int i = 0; i < count * 32; i++) {
            s.append(String.format("%02x", d.get(i) & 0xFF));
        }
        return s.toString();
    }

    static String bits(float f) {
        return Integer.toHexString(Float.floatToRawIntBits(f));
    }

    static String matrix() {
        Matrix4f m = RenderSystem.getModelView();
        try {
            java.lang.reflect.Field f = Matrix4f.class.getDeclaredField("m");
            f.setAccessible(true);
            float[] a = (float[])f.get(m);
            StringBuilder s = new StringBuilder();
            for (int i = 0; i < 16; i++) {
                if (i > 0) {
                    s.append(',');
                }
                s.append(bits(a[i]));
            }
            return s.toString();
        } catch (ReflectiveOperationException e) {
            throw new RuntimeException(e);
        }
    }

    static String utf8(String s) {
        StringBuilder b = new StringBuilder();
        for (byte x : s.getBytes(StandardCharsets.UTF_8)) {
            b.append(String.format("%02x", x & 0xFF));
        }
        return b.length() == 0 ? "-" : b.toString();
    }

    static void font() throws Exception {
        java.lang.reflect.Field uf = sun.misc.Unsafe.class.getDeclaredField("theUnsafe");
        uf.setAccessible(true);
        sun.misc.Unsafe unsafe = (sun.misc.Unsafe)uf.get(null);
        net.minecraft.client.renderer.Textures textures =
            (net.minecraft.client.renderer.Textures)unsafe.allocateInstance(net.minecraft.client.renderer.Textures.class);
        java.util.List<String> drawn = new java.util.ArrayList<>();
        net.minecraft.client.gui.Font font = new net.minecraft.client.gui.Font(new net.minecraft.client.Options(),
                "/font/default.png", textures) {
            public void draw(String str, int x, int y, int color) {
                drawn.add(y + " " + utf8(str));
            }
        };
        java.lang.reflect.Field fw = net.minecraft.client.gui.Font.class.getDeclaredField("charWidths");
        fw.setAccessible(true);
        int[] widths = (int[])fw.get(font);
        java.lang.reflect.Field fg = net.minecraft.client.gui.Font.class.getDeclaredField("glyphOf");
        fg.setAccessible(true);
        short[] glyphOf = (short[])fg.get(font);
        for (int i = 0; i < widths.length; i++) {
            out.println("glyph " + i + " " + widths[i]);
        }
        for (int c = 0; c < 65536; c++) {
            if (glyphOf[c] >= 0) {
                out.println("char " + c + " " + glyphOf[c]);
            }
        }
        String[] strings = {
            "", " ", "Hello, world!", "\u00a7cRed \u00a7lbold\u00a7r and \u00a7x odd", "Привет, мир! Ёлка — ёж № 5…",
            "The quick brown fox jumps over the lazy dog", "Съешь же ещё этих мягких французских булок, да выпей чаю",
            "iiiiiiiiiiiiiiiiiiiiiiiiiiiiiiiiiiiiiiiiiiiiiiiiiiiiiiiiiiiiiiiiiiiiiiiiiiiiiiiiiiiiiiiiiiiiiiiiiii",
            "WWWWWWWWWWWWWWWWWWWWWWWWWWWWWWWWWWWWWWWWWWWWWWWWWWWWWWWWWWWWWWWWWWWWWWWWWWWWWWWWWWWWWWWWWWWWWWWWW",
            "  leading spaces and trailing   ", "two\nlines\n\nwith a gap", "a  b   c", "\u00a7", "end\u00a7",
            "Ünïcödé ½ ¼ «quotes» ¿qué? £5 ƒ × ®", "日本 emoji \ud83d\ude00 tab\tchar",
            "Это очень длинная строка, которая должна переноситься на несколько строк при узкой ширине",
            "supercalifragilisticexpialidocious-and-even-longer-without-any-space-at-all", "trailing\n", "\n",
        };
        // Narrower than a glyph, drawWordWrap never ends: it cuts nothing off a line it cannot fit.
        int[] wraps = {12, 30, 50, 90, 115, 200, 320};
        for (String s : strings) {
            out.println("width " + utf8(s) + " " + font.width(s));
            for (int w : wraps) {
                drawn.clear();
                font.drawWordWrap(s, 0, 0, w, 0xFFFFFF);
                int h = font.getWordWrapHeight(s, w);
                out.println("wrap " + w + " " + utf8(s) + " " + h + " " + drawn.size() + (drawn.isEmpty() ? "" : " " + String.join(" ", drawn)));
            }
        }
        out.println("end");
    }

    static void models() {
        GlStubAgent.sink = new GlStubAgent.Sink() {
            public void upload(Object mesh, ByteBuffer vertices, int count, int mode, int attributes) {
                meshBytes.put(mesh, count + " " + mode + " " + attributes + " " + hex(vertices, count));
            }

            public void drawMesh(Object mesh) {
                Integer id = meshIds.get(mesh);
                if (id == null) {
                    id = meshIds.size();
                    meshIds.put(mesh, id);
                    out.println("mesh " + id + " " + meshBytes.get(mesh));
                }
                out.println("draw " + id + " " + matrix());
            }

            public void draw(int mode, ByteBuffer vertices, int count, int attributes) {
                throw new IllegalStateException("models draw only meshes");
            }
        };

        Map<String, Supplier<Object>> models = new LinkedHashMap<>();
        models.put("humanoid", () -> new HumanoidModel(0.0F));
        models.put("humanoid_armour_1", () -> new HumanoidModel(1.0F));
        models.put("humanoid_armour_05", () -> new HumanoidModel(0.5F));
        models.put("zombie", ZombieModel::new);
        models.put("skeleton", SkeletonModel::new);
        models.put("pig", PigModel::new);
        models.put("pig_saddle", () -> new PigModel(0.5F));
        models.put("cow", CowModel::new);
        models.put("sheep", SheepModel::new);
        models.put("sheep_fur", SheepFurModel::new);
        models.put("chicken", ChickenModel::new);
        models.put("creeper", CreeperModel::new);
        models.put("creeper_armour", () -> new CreeperModel(2.0F));
        models.put("ghast", GhastModel::new);
        models.put("slime_inner", () -> new SlimeModel(16));
        models.put("slime_outer", () -> new SlimeModel(0));
        models.put("spider", SpiderModel::new);
        models.put("squid", SquidModel::new);
        models.put("wolf", WolfModel::new);
        models.put("boat", BoatModel::new);
        models.put("minecart", MinecartModel::new);
        models.put("sign", SignModel::new);

        Random random = new Random(1717L);
        for (Map.Entry<String, Supplier<Object>> e : models.entrySet()) {
            Object model = e.getValue().get();
            for (int pose = 0; pose < 8; pose++) {
                float time = random.nextFloat() * 100.0F;
                float r = random.nextFloat();
                float bob = random.nextFloat() * 60.0F;
                float yRot = random.nextFloat() * 180.0F - 90.0F;
                float xRot = random.nextFloat() * 180.0F - 90.0F;
                float scale = 0.0625F;
                float attack = pose % 2 == 0 ? -9999.0F : random.nextFloat();
                boolean riding = pose == 3 || pose == 6;
                boolean sneaking = pose == 5 || pose == 6;
                boolean holdLeft = pose == 2 || pose == 7;
                boolean holdRight = pose == 4 || pose == 7;
                out.println("case " + e.getKey() + " " + pose + " " + bits(time) + " " + bits(r) + " " + bits(bob) + " "
                    + bits(yRot) + " " + bits(xRot) + " " + bits(scale) + " " + bits(attack) + " " + riding + " "
                    + sneaking + " " + holdLeft + " " + holdRight);
                RenderSystem.matrixMode(RenderSystem.MODELVIEW);
                RenderSystem.loadIdentity();
                if (model instanceof Model m) {
                    m.attackTime = attack;
                    m.riding = riding;
                    if (m instanceof HumanoidModel h) {
                        h.sneaking = sneaking;
                        h.holdingLeftHand = holdLeft;
                        h.holdingRightHand = holdRight;
                    }
                    m.render(time, r, bob, yRot, xRot, scale);
                } else {
                    ((SignModel)model).render();
                }
            }
        }
        out.println("end");
    }
}
