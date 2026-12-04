package net.minecraft.client;

import java.io.BufferedReader;
import java.io.File;
import java.io.FileReader;
import java.io.FileWriter;
import java.io.PrintWriter;
import net.minecraft.client.locale.Language;
import net.minecraft.locale.I18n;
import org.lwjgl.input.Keyboard;

public class Options {
    private static final String[] RENDER_DISTANCE_NAMES = new String[]{
        "options.renderDistance.far", "options.renderDistance.normal", "options.renderDistance.short", "options.renderDistance.tiny"
    };
    private static final String[] DIFFICULTY_NAMES = new String[]{
        "options.difficulty.peaceful", "options.difficulty.easy", "options.difficulty.normal", "options.difficulty.hard"
    };
    private static final String[] GUI_SCALE_NAMES = new String[]{
        "options.guiScale.auto", "options.guiScale.small", "options.guiScale.normal", "options.guiScale.large"
    };
    private static final String[] FRAMERATE_LIMIT_NAMES = new String[]{"performance.max", "performance.balanced", "performance.powersaver"};
    public float music = 1.0F;
    public float sound = 1.0F;
    public float sensitivity = 0.5F;
    public boolean invertYMouse = false;
    public int viewDistance = 0;
    public boolean bobView = true;
    public boolean anaglyph3d = false;
    public boolean advancedOpengl = false;
    public int fpsLimit = 1;
    public boolean fancyGraphics = true;
    public boolean ambientOcclusion = true;
    public String skin = "Default";
    public KeyMapping keyUp = new KeyMapping("key.forward", 17);
    public KeyMapping keyLeft = new KeyMapping("key.left", 30);
    public KeyMapping keyDown = new KeyMapping("key.back", 31);
    public KeyMapping keyRight = new KeyMapping("key.right", 32);
    public KeyMapping keyJump = new KeyMapping("key.jump", 57);
    public KeyMapping keyInventory = new KeyMapping("key.inventory", 18);
    public KeyMapping keyDrop = new KeyMapping("key.drop", 16);
    public KeyMapping keyChat = new KeyMapping("key.chat", 20);
    public KeyMapping keyFog = new KeyMapping("key.fog", 33);
    public KeyMapping keySneak = new KeyMapping("key.sneak", 42);
    public KeyMapping[] keyMappings = new KeyMapping[]{
        this.keyUp, this.keyLeft, this.keyDown, this.keyRight, this.keyJump, this.keySneak, this.keyDrop, this.keyInventory, this.keyChat, this.keyFog
    };
    protected Minecraft minecraft;
    private File optionsFile;
    public int difficulty = 2;
    public boolean hideGui = false;
    public boolean thirdPersonView = false;
    public boolean renderDebug = false;
    public String lastMpIp = "";
    public boolean isFlying = false;
    public boolean smoothCamera = false;
    public boolean fixedCamera = false;
    public float flySpeed = 1.0F;
    public float cameraSpeed = 1.0F;
    public int guiScale = 0;

    public Options(Minecraft minecraft, File workingDirectory) {
        this.minecraft = minecraft;
        this.optionsFile = new File(workingDirectory, "options.txt");
        this.load();
    }

    public Options() {
    }

    public String getKeyDescription(int i) {
        Language language = Language.getInstance();
        return language.getElement(this.keyMappings[i].name);
    }

    public String getKeyMessage(int i) {
        return Keyboard.getKeyName(this.keyMappings[i].key);
    }

    public void setKey(int i, int key) {
        this.keyMappings[i].key = key;
        this.save();
    }

    public void set(Options.Option item, float value) {
        if (item == Options.Option.MUSIC) {
            this.music = value;
            this.minecraft.soundEngine.updateOptions();
        }

        if (item == Options.Option.SOUND) {
            this.sound = value;
            this.minecraft.soundEngine.updateOptions();
        }

        if (item == Options.Option.SENSITIVITY) {
            this.sensitivity = value;
        }
    }

    public void toggle(Options.Option option, int dir) {
        if (option == Options.Option.INVERT_MOUSE) {
            this.invertYMouse = !this.invertYMouse;
        }

        if (option == Options.Option.RENDER_DISTANCE) {
            this.viewDistance = this.viewDistance + dir & 3;
        }

        if (option == Options.Option.GUI_SCALE) {
            this.guiScale = this.guiScale + dir & 3;
        }

        if (option == Options.Option.VIEW_BOBBING) {
            this.bobView = !this.bobView;
        }

        if (option == Options.Option.ADVANCED_OPENGL) {
            this.advancedOpengl = !this.advancedOpengl;
            this.minecraft.levelRenderer.allChanged();
        }

        if (option == Options.Option.ANAGLYPH) {
            this.anaglyph3d = !this.anaglyph3d;
            this.minecraft.textures.reloadAll();
        }

        if (option == Options.Option.FRAMERATE_LIMIT) {
            this.fpsLimit = (this.fpsLimit + dir + 3) % 3;
        }

        if (option == Options.Option.DIFFICULTY) {
            this.difficulty = this.difficulty + dir & 3;
        }

        if (option == Options.Option.GRAPHICS) {
            this.fancyGraphics = !this.fancyGraphics;
            this.minecraft.levelRenderer.allChanged();
        }

        if (option == Options.Option.AMBIENT_OCCLUSION) {
            this.ambientOcclusion = !this.ambientOcclusion;
            this.minecraft.levelRenderer.allChanged();
        }

        this.save();
    }

    public float getProgressValue(Options.Option item) {
        if (item == Options.Option.MUSIC) {
            return this.music;
        } else if (item == Options.Option.SOUND) {
            return this.sound;
        } else {
            return item == Options.Option.SENSITIVITY ? this.sensitivity : 0.0F;
        }
    }

    public boolean getBooleanValue(Options.Option item) {
        switch (item) {
            case INVERT_MOUSE:
                return this.invertYMouse;
            case VIEW_BOBBING:
                return this.bobView;
            case ANAGLYPH:
                return this.anaglyph3d;
            case ADVANCED_OPENGL:
                return this.advancedOpengl;
            case AMBIENT_OCCLUSION:
                return this.ambientOcclusion;
            default:
                return false;
        }
    }

    public String getMessage(Options.Option item) {
        Language language = Language.getInstance();
        String caption = language.getElement(item.getCaptionId()) + ": ";
        if (item.isProgress()) {
            float value = this.getProgressValue(item);
            if (item == Options.Option.SENSITIVITY) {
                if (value == 0.0F) {
                    return caption + language.getElement("options.sensitivity.min");
                } else {
                    return value == 1.0F ? caption + language.getElement("options.sensitivity.max") : caption + (int)(value * 200.0F) + "%";
                }
            } else {
                return value == 0.0F ? caption + language.getElement("options.off") : caption + (int)(value * 100.0F) + "%";
            }
        } else if (item.isBoolean()) {
            boolean value = this.getBooleanValue(item);
            return value ? caption + language.getElement("options.on") : caption + language.getElement("options.off");
        } else if (item == Options.Option.RENDER_DISTANCE) {
            return caption + language.getElement(RENDER_DISTANCE_NAMES[this.viewDistance]);
        } else if (item == Options.Option.DIFFICULTY) {
            return caption + language.getElement(DIFFICULTY_NAMES[this.difficulty]);
        } else if (item == Options.Option.GUI_SCALE) {
            return caption + language.getElement(GUI_SCALE_NAMES[this.guiScale]);
        } else if (item == Options.Option.FRAMERATE_LIMIT) {
            return caption + I18n.get(FRAMERATE_LIMIT_NAMES[this.fpsLimit]);
        } else if (item == Options.Option.GRAPHICS) {
            return this.fancyGraphics ? caption + language.getElement("options.graphics.fancy") : caption + language.getElement("options.graphics.fast");
        } else {
            return caption;
        }
    }

    public void load() {
        try {
            if (!this.optionsFile.exists()) {
                return;
            }

            BufferedReader br = new BufferedReader(new FileReader(this.optionsFile));
            String s = "";

            while ((s = br.readLine()) != null) {
                try {
                    String[] parts = s.split(":");
                    if (parts[0].equals("music")) {
                        this.music = this.readFloat(parts[1]);
                    }

                    if (parts[0].equals("sound")) {
                        this.sound = this.readFloat(parts[1]);
                    }

                    if (parts[0].equals("mouseSensitivity")) {
                        this.sensitivity = this.readFloat(parts[1]);
                    }

                    if (parts[0].equals("invertYMouse")) {
                        this.invertYMouse = parts[1].equals("true");
                    }

                    if (parts[0].equals("viewDistance")) {
                        this.viewDistance = Integer.parseInt(parts[1]);
                    }

                    if (parts[0].equals("guiScale")) {
                        this.guiScale = Integer.parseInt(parts[1]);
                    }

                    if (parts[0].equals("bobView")) {
                        this.bobView = parts[1].equals("true");
                    }

                    if (parts[0].equals("anaglyph3d")) {
                        this.anaglyph3d = parts[1].equals("true");
                    }

                    if (parts[0].equals("advancedOpengl")) {
                        this.advancedOpengl = parts[1].equals("true");
                    }

                    if (parts[0].equals("fpsLimit")) {
                        this.fpsLimit = Integer.parseInt(parts[1]);
                    }

                    if (parts[0].equals("difficulty")) {
                        this.difficulty = Integer.parseInt(parts[1]);
                    }

                    if (parts[0].equals("fancyGraphics")) {
                        this.fancyGraphics = parts[1].equals("true");
                    }

                    if (parts[0].equals("ao")) {
                        this.ambientOcclusion = parts[1].equals("true");
                    }

                    if (parts[0].equals("skin")) {
                        this.skin = parts[1];
                    }

                    if (parts[0].equals("lastServer") && parts.length >= 2) {
                        this.lastMpIp = parts[1];
                    }

                    for (int i = 0; i < this.keyMappings.length; i++) {
                        if (parts[0].equals("key_" + this.keyMappings[i].name)) {
                            this.keyMappings[i].key = Integer.parseInt(parts[1]);
                        }
                    }
                } catch (Exception e) {
                    System.out.println("Skipping bad option: " + s);
                }
            }

            br.close();
        } catch (Exception e) {
            System.out.println("Failed to load options");
            e.printStackTrace();
        }
    }

    private float readFloat(String value) {
        if (value.equals("true")) {
            return 1.0F;
        } else {
            return value.equals("false") ? 0.0F : Float.parseFloat(value);
        }
    }

    public void save() {
        try {
            PrintWriter printWriter = new PrintWriter(new FileWriter(this.optionsFile));
            printWriter.println("music:" + this.music);
            printWriter.println("sound:" + this.sound);
            printWriter.println("invertYMouse:" + this.invertYMouse);
            printWriter.println("mouseSensitivity:" + this.sensitivity);
            printWriter.println("viewDistance:" + this.viewDistance);
            printWriter.println("guiScale:" + this.guiScale);
            printWriter.println("bobView:" + this.bobView);
            printWriter.println("anaglyph3d:" + this.anaglyph3d);
            printWriter.println("advancedOpengl:" + this.advancedOpengl);
            printWriter.println("fpsLimit:" + this.fpsLimit);
            printWriter.println("difficulty:" + this.difficulty);
            printWriter.println("fancyGraphics:" + this.fancyGraphics);
            printWriter.println("ao:" + this.ambientOcclusion);
            printWriter.println("skin:" + this.skin);
            printWriter.println("lastServer:" + this.lastMpIp);

            for (int i = 0; i < this.keyMappings.length; i++) {
                printWriter.println("key_" + this.keyMappings[i].name + ":" + this.keyMappings[i].key);
            }

            printWriter.close();
        } catch (Exception e) {
            System.out.println("Failed to save options");
            e.printStackTrace();
        }
    }

    public enum Option {
        MUSIC("options.music", true, false),
        SOUND("options.sound", true, false),
        INVERT_MOUSE("options.invertMouse", false, true),
        SENSITIVITY("options.sensitivity", true, false),
        RENDER_DISTANCE("options.renderDistance", false, false),
        VIEW_BOBBING("options.viewBobbing", false, true),
        ANAGLYPH("options.anaglyph", false, true),
        ADVANCED_OPENGL("options.advancedOpengl", false, true),
        FRAMERATE_LIMIT("options.framerateLimit", false, false),
        DIFFICULTY("options.difficulty", false, false),
        GRAPHICS("options.graphics", false, false),
        AMBIENT_OCCLUSION("options.ao", false, true),
        GUI_SCALE("options.guiScale", false, false);

        private final boolean isProgress;
        private final boolean isBoolean;
        private final String captionId;

        public static Options.Option getItem(int id) {
            for (Options.Option item : values()) {
                if (item.getId() == id) {
                    return item;
                }
            }

            return null;
        }

        Option(String captionId, boolean isProgress, boolean isBoolean) {
            this.captionId = captionId;
            this.isProgress = isProgress;
            this.isBoolean = isBoolean;
        }

        public boolean isProgress() {
            return this.isProgress;
        }

        public boolean isBoolean() {
            return this.isBoolean;
        }

        public int getId() {
            return this.ordinal();
        }

        public String getCaptionId() {
            return this.captionId;
        }
    }
}
