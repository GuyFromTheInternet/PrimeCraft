import com.mojang.nbt.CompoundTag;
import com.mojang.nbt.NbtIo;
import java.io.File;
import java.io.FileOutputStream;
import java.io.PrintStream;
import java.lang.reflect.Field;
import java.nio.charset.StandardCharsets;
import java.util.ArrayList;
import java.util.LinkedHashSet;
import java.util.List;
import java.util.Set;
import net.minecraft.SharedConstants;
import net.minecraft.client.CrashReport;
import net.minecraft.client.Minecraft;
import net.minecraft.client.Options;
import net.minecraft.client.User;
import net.minecraft.client.gui.Button;
import net.minecraft.client.gui.ConfirmScreen;
import net.minecraft.client.gui.ControlsScreen;
import net.minecraft.client.gui.CreateWorldScreen;
import net.minecraft.client.gui.ErrorScreen;
import net.minecraft.client.gui.JoinMultiplayerScreen;
import net.minecraft.client.gui.LanguageSelectScreen;
import net.minecraft.client.gui.LevelConflictScreen;
import net.minecraft.client.gui.OptionsScreen;
import net.minecraft.client.gui.OutOfMemoryScreen;
import net.minecraft.client.gui.RenameWorldScreen;
import net.minecraft.client.gui.Screen;
import net.minecraft.client.gui.ScreenSizeCalculator;
import net.minecraft.client.gui.ScrolledSelectionList;
import net.minecraft.client.gui.SelectWorldScreen;
import net.minecraft.client.gui.SlideButton;
import net.minecraft.client.gui.SmallButton;
import net.minecraft.client.gui.TextBox;
import net.minecraft.client.gui.VideoSettingsScreen;
import net.minecraft.client.locale.Language;
import net.minecraft.client.multiplayer.ConnectScreen;
import net.minecraft.client.multiplayer.DisconnectedScreen;
import net.minecraft.client.skins.TexturePackRepository;
import net.minecraft.client.skins.TexturePackSelectScreen;
import net.minecraft.client.title.TitleScreen;
import net.minecraft.world.level.storage.McRegionLevelStorageSource;

/**
 * Prints reference data for WP19b's menu layout test (crates/client/tests/menu_layout.rs): the characters
 * SharedConstants reads, the GUI size at a spread of window sizes and GUI scales, and the widgets each menu screen's
 * init makes at every one of those GUI sizes, from the Java game's own classes.
 *
 * The screens are given a Minecraft made with Unsafe.allocateInstance (no window, no constructor run), with only what
 * their init reads: the options, a user, the texture packs and a level source over a scratch folder holding one world,
 * "World1", named "My World" (a level.dat whose Data holds only LevelName). ConnectScreen is also allocated without
 * its constructor, which would start connecting.
 *
 * Run (the LWJGL jars are only there to load Minecraft):
 *   JAVA="C:/Program Files/Java/jdk-25/bin/java.exe"
 *   L=D:/Downoloads/MinecraftMod/libraries/org/lwjgl
 *   CP="D:/Downoloads/MinecraftMod/minecraft/bin;D:/Downoloads/MinecraftMod/minecraft/jars/deobfuscated.jar;$L/lwjgl/3.4.3/lwjgl-3.4.3.jar;$L/lwjgl-glfw/3.4.3/lwjgl-glfw-3.4.3.jar"
 *   "$JAVA" -Duser.language=en -Duser.country=US -cp "$CP" tools/java-ref/MenuRef.java target/menuref | gzip -9n > crates/client/tests/data/menu_layout.txt.gz
 *
 * The argument is a scratch folder, emptied and removed at the end. Lines, tab-separated, with \t, \n, \r and \\
 * escaped:
 *   letters <name> <the characters as hex UTF-16 units, space-separated>   fontLetters, extraLetters, illegal
 *   size <window width> <window height> <guiScale> <GUI width> <GUI height>
 *   screen <name> <language> <GUI width> <GUI height>                     then the widgets init made:
 *   button <id> <x> <y> <w> <h> <active> <visible> <kind> <msg>            kind: plain, small <option|->, slide <option> <value>
 *   box <x> <y> <w> <h> <focused> <maxLength> <text>                       the screen's TextBox fields, in declaration order
 *   list <x0> <y0> <x1> <y1> <itemHeight>                                  its ScrolledSelectionList
 * Options are named by ordinal, slider values by Float.toString.
 */
public class MenuRef {
    static PrintStream out;
    static File work;
    static Minecraft mc;

    static final int[][] WINDOWS = {
        {854, 480}, {320, 240}, {640, 480}, {1280, 720}, {1920, 1080}, {1001, 613}, {3840, 2160}, {300, 200}, {1366, 768}
    };

    public static void main(String[] args) throws Exception {
        out = new PrintStream(new FileOutputStream(java.io.FileDescriptor.out), true, StandardCharsets.UTF_8);
        System.setOut(System.err);
        work = new File(args[0]).getAbsoluteFile();
        delete(work);
        work.mkdirs();

        letters("fontLetters", SharedConstants.fontLetters);
        letters("extraLetters", SharedConstants.extraLetters);
        letters("illegal", new String(SharedConstants.ILLEGAL_FILE_CHARACTERS));

        File saves = new File(work, "saves");
        File world = new File(saves, "World1");
        world.mkdirs();
        CompoundTag data = new CompoundTag();
        data.putString("LevelName", "My World");
        CompoundTag root = new CompoundTag();
        root.putCompound("Data", data);
        try (FileOutputStream f = new FileOutputStream(new File(world, "level.dat"))) {
            NbtIo.writeCompressed(root, f);
        }

        Minecraft.setWorkingDirectory(work);
        sun.misc.Unsafe u = unsafe();
        mc = (Minecraft) u.allocateInstance(RefMinecraft.class);
        Options options = new Options();
        Field optionsFile = Options.class.getDeclaredField("optionsFile");
        optionsFile.setAccessible(true);
        optionsFile.set(options, new File(work, "options.txt"));
        mc.options = options;
        mc.user = new User("tester", "-");
        Field storage = Minecraft.class.getDeclaredField("storageSource");
        storage.setAccessible(true);
        storage.set(mc, new McRegionLevelStorageSource(saves));
        mc.skins = new TexturePackRepository(mc, work);

        Language language = Language.getInstance();
        language.setLanguage("en_US");

        Set<String> sizes = new LinkedHashSet<>();
        for (int[] window : WINDOWS) {
            for (int scale = 0; scale <= 3; scale++) {
                options.guiScale = scale;
                ScreenSizeCalculator ssc = new ScreenSizeCalculator(options, window[0], window[1]);
                print("size", window[0], window[1], scale, ssc.getWidth(), ssc.getHeight());
                sizes.add(ssc.getWidth() + " " + ssc.getHeight());
            }
        }
        options.guiScale = 0;

        for (String size : sizes) {
            String[] wh = size.split(" ");
            screens("en_US", Integer.parseInt(wh[0]), Integer.parseInt(wh[1]));
        }
        language.setLanguage("ru_RU");
        screens("ru_RU", 427, 240);
        language.setLanguage("en_US");

        delete(work);
    }

    static void screens(String lang, int w, int h) throws Exception {
        Options options = mc.options;
        screen("title", lang, w, h, new TitleScreen());
        screen("select_world", lang, w, h, new SelectWorldScreen(null));
        screen("create_world", lang, w, h, new CreateWorldScreen(null));
        screen("rename_world", lang, w, h, new RenameWorldScreen(null, "World1"));
        screen("confirm", lang, w, h, new ConfirmScreen(null, "Question one", "Question two", "Yes please", "No thanks", 7));
        screen("level_conflict", lang, w, h, new LevelConflictScreen());
        Screen connect = (Screen) unsafe().allocateInstance(ConnectScreen.class);
        Field buttons = Screen.class.getDeclaredField("buttons");
        buttons.setAccessible(true);
        buttons.set(connect, new ArrayList<Button>());
        screen("connect", lang, w, h, connect);
        options.lastMpIp = "";
        screen("join_multiplayer", lang, w, h, new JoinMultiplayerScreen(null));
        options.lastMpIp = "example.org_25565";
        screen("join_multiplayer_ip", lang, w, h, new JoinMultiplayerScreen(null));
        options.lastMpIp = "";
        screen("disconnected", lang, w, h, new DisconnectedScreen("connect.failed", "disconnect.genericReason", "Connection refused"));
        screen("error", lang, w, h, new ErrorScreen());
        screen("out_of_memory", lang, w, h, new OutOfMemoryScreen());
        screen("options", lang, w, h, new OptionsScreen(null, options));
        screen("video_settings", lang, w, h, new VideoSettingsScreen(null, options));
        screen("controls", lang, w, h, new ControlsScreen(null, options));
        screen("language_select", lang, w, h, new LanguageSelectScreen(null, options));
        screen("texture_pack_select", lang, w, h, new TexturePackSelectScreen(null));
    }

    static void screen(String name, String lang, int w, int h, Screen screen) throws Exception {
        screen.init(mc, w, h);
        print("screen", name, lang, w, h);
        Field buttonsField = Screen.class.getDeclaredField("buttons");
        buttonsField.setAccessible(true);
        @SuppressWarnings("unchecked")
        List<Button> buttons = (List<Button>) buttonsField.get(screen);
        for (Button b : buttons) {
            String kind;
            if (b instanceof SlideButton s) {
                Options.Option o = (Options.Option) get(s, SlideButton.class, "option");
                kind = "slide " + o.ordinal() + " " + Float.toString(s.value);
            } else if (b instanceof SmallButton s) {
                kind = "small " + (s.getOption() == null ? "-" : Integer.toString(s.getOption().ordinal()));
            } else {
                kind = "plain";
            }
            print("button", b.id, b.x, b.y, b.getWidth(), b.getHeight(), b.active, b.visible, kind, b.msg);
        }
        for (Field f : screen.getClass().getDeclaredFields()) {
            f.setAccessible(true);
            Object v = f.get(screen);
            if (v instanceof TextBox box) {
                print("box", get(box, TextBox.class, "x"), get(box, TextBox.class, "y"), get(box, TextBox.class, "w"),
                    get(box, TextBox.class, "h"), box.focused, get(box, TextBox.class, "maxLength"), box.getText());
            } else if (v instanceof ScrolledSelectionList list) {
                Class<?> c = ScrolledSelectionList.class;
                print("list", get(list, c, "x0"), get(list, c, "y0"), get(list, c, "x1"), get(list, c, "y1"), get(list, c, "itemHeight"));
            }
        }
    }

    static void letters(String name, String s) {
        StringBuilder sb = new StringBuilder();
        for (int i = 0; i < s.length(); i++) {
            if (i > 0) sb.append(' ');
            sb.append(Integer.toHexString(s.charAt(i)));
        }
        print("letters", name, sb.toString());
    }

    static Object get(Object o, Class<?> c, String name) throws Exception {
        Field f = c.getDeclaredField(name);
        f.setAccessible(true);
        return f.get(o);
    }

    static void print(Object... parts) {
        StringBuilder sb = new StringBuilder();
        for (int i = 0; i < parts.length; i++) {
            if (i > 0) sb.append('\t');
            sb.append(escape(String.valueOf(parts[i])));
        }
        out.print(sb.append('\n'));
    }

    static String escape(String s) {
        return s.replace("\\", "\\\\").replace("\t", "\\t").replace("\n", "\\n").replace("\r", "\\r");
    }

    static void delete(File f) {
        File[] children = f.listFiles();
        if (children != null) {
            for (File c : children) delete(c);
        }
        f.delete();
    }

    static sun.misc.Unsafe unsafe() throws Exception {
        Field f = sun.misc.Unsafe.class.getDeclaredField("theUnsafe");
        f.setAccessible(true);
        return (sun.misc.Unsafe) f.get(null);
    }

    static class RefMinecraft extends Minecraft {
        RefMinecraft() {
            super(0, 0, false);
        }

        public void onCrash(CrashReport report) {
        }
    }
}
