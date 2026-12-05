package net.minecraft.client;

import java.io.BufferedReader;
import java.io.File;
import java.io.FileReader;
import java.io.FileWriter;
import java.io.PrintWriter;
import net.minecraft.client.locale.Language;
import net.minecraft.client.platform.Keyboard;
import net.minecraft.locale.I18n;
import org.lwjgl.glfw.GLFW;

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
    public int fpsLimit = 1;
    public boolean fancyGraphics = true;
    public boolean ambientOcclusion = true;
    /** The Brightness option: 0 is the game's own light, 1 lifts the dark as far as it goes. */
    public float gamma = 0.0F;
    /** The Bloom option: whether bright light sources (torches, lava, glowstone, the sun) glow softly into the air. */
    public boolean bloom = true;
    /**
     * The Anisotropic Filtering option: 0 off, the blocks drawn texel for texel as the game always drew them; 1 to 3
     * for 2x, 4x and 8x, the blocks read smoothly at a distance and along a slant, sharp up close (see Textures).
     */
    public int anisotropy = 0;
    /**
     * The Light Pollution option: how much the light of towns brightens the night sky, as the Bortle scale has it, from
     * 1 (the darkest sky there is, every star and the whole Milky Way out) to 9 (the middle of a city). See
     * LightPollution.
     */
    public int lightPollution = 1;
    /**
     * The VSync option: each frame waits for the screen's next refresh to be shown, so the picture never tears and no
     * frame is drawn that the screen cannot show (Window#setVsync). On by default, as in later versions.
     */
    public boolean vsync = true;
    public String skin = "Default";
    public KeyMapping keyUp = new KeyMapping("key.forward", GLFW.GLFW_KEY_W);
    public KeyMapping keyLeft = new KeyMapping("key.left", GLFW.GLFW_KEY_A);
    public KeyMapping keyDown = new KeyMapping("key.back", GLFW.GLFW_KEY_S);
    public KeyMapping keyRight = new KeyMapping("key.right", GLFW.GLFW_KEY_D);
    public KeyMapping keyJump = new KeyMapping("key.jump", GLFW.GLFW_KEY_SPACE);
    public KeyMapping keyInventory = new KeyMapping("key.inventory", GLFW.GLFW_KEY_E);
    public KeyMapping keyDrop = new KeyMapping("key.drop", GLFW.GLFW_KEY_Q);
    public KeyMapping keyChat = new KeyMapping("key.chat", GLFW.GLFW_KEY_T);
    public KeyMapping keyFog = new KeyMapping("key.fog", GLFW.GLFW_KEY_F);
    public KeyMapping keySneak = new KeyMapping("key.sneak", GLFW.GLFW_KEY_LEFT_SHIFT);
    /** Opens the effects screen, for trying out the weather and the light and taking any item (EffectsScreen). */
    public KeyMapping keyEffects = new KeyMapping("key.effects", GLFW.GLFW_KEY_P);
    public KeyMapping[] keyMappings = new KeyMapping[]{
        this.keyUp, this.keyLeft, this.keyDown, this.keyRight, this.keyJump, this.keySneak, this.keyDrop, this.keyInventory, this.keyChat, this.keyFog,
        this.keyEffects
    };
    protected Minecraft minecraft;
    private File optionsFile;
    public int difficulty = 2;
    public boolean hideGui = false;
    public boolean thirdPersonView = false;
    public boolean renderDebug = false;
    public String lastMpIp = "";
    /** The language code, one of {@link Language#getLanguages()}. */
    public String language = Language.DEFAULT;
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
        // LWJGL names keys in English capitals; a language may give a key its own name as key.lwjgl.<NAME>.
        String name = Keyboard.getKeyName(this.keyMappings[i].key);
        Language language = Language.getInstance();
        return name != null && language.has("key.lwjgl." + name) ? language.getElement("key.lwjgl." + name) : name;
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

        if (item == Options.Option.GAMMA) {
            this.gamma = value;
        }

        if (item == Options.Option.LIGHT_POLLUTION) {
            this.lightPollution = 1 + Math.round(Math.max(0.0F, Math.min(value, 1.0F)) * 8.0F);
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

        if (option == Options.Option.BLOOM) {
            this.bloom = !this.bloom;
        }

        if (option == Options.Option.ANISOTROPY) {
            this.anisotropy = (this.anisotropy + dir + 4) % 4;
            this.minecraft.textures.reloadBlockAtlas();
        }

        if (option == Options.Option.VSYNC) {
            this.vsync = !this.vsync;
        }

        this.save();
    }

    public float getProgressValue(Options.Option item) {
        if (item == Options.Option.MUSIC) {
            return this.music;
        } else if (item == Options.Option.SOUND) {
            return this.sound;
        } else {
            if (item == Options.Option.SENSITIVITY) {
                return this.sensitivity;
            } else if (item == Options.Option.LIGHT_POLLUTION) {
                return (this.lightPollution - 1) / 8.0F;
            } else {
                return item == Options.Option.GAMMA ? this.gamma : 0.0F;
            }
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
            case BLOOM:
                return this.bloom;
            case AMBIENT_OCCLUSION:
                return this.ambientOcclusion;
            case VSYNC:
                return this.vsync;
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
            } else if (item == Options.Option.LIGHT_POLLUTION) {
                return caption + language.getElement("options.lightPollution." + this.lightPollution);
            } else if (item == Options.Option.GAMMA) {
                if (value == 0.0F) {
                    return caption + language.getElement("options.gamma.min");
                } else {
                    return value == 1.0F ? caption + language.getElement("options.gamma.max") : caption + "+" + (int)(value * 100.0F) + "%";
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
        } else if (item == Options.Option.ANISOTROPY) {
            return this.anisotropy == 0
                ? caption + language.getElement("options.off")
                : caption + String.format(language.getElement("options.multiplier"), Integer.toString(1 << this.anisotropy));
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
            // Files from before LWJGL 3 hold LWJGL 2 key codes; "keyCodes:glfw" comes before the keys in newer ones.
            boolean glfwKeyCodes = false;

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

                    if (parts[0].equals("gamma")) {
                        this.gamma = Math.max(0.0F, Math.min(this.readFloat(parts[1]), 1.0F));
                    }

                    if (parts[0].equals("bloom")) {
                        this.bloom = parts[1].equals("true");
                    }

                    if (parts[0].equals("anisotropy")) {
                        this.anisotropy = Math.max(0, Math.min(Integer.parseInt(parts[1]), 3));
                    }

                    if (parts[0].equals("lightPollution")) {
                        this.lightPollution = Math.max(1, Math.min(Integer.parseInt(parts[1]), 9));
                    }

                    if (parts[0].equals("enableVsync")) {
                        this.vsync = parts[1].equals("true");
                    }

                    if (parts[0].equals("skin")) {
                        this.skin = parts[1];
                    }

                    if (parts[0].equals("lastServer") && parts.length >= 2) {
                        this.lastMpIp = parts[1];
                    }

                    if (parts[0].equals("lang")) {
                        this.language = parts[1];
                    }

                    if (parts[0].equals("keyCodes")) {
                        glfwKeyCodes = parts[1].equals("glfw");
                    }

                    for (int i = 0; i < this.keyMappings.length; i++) {
                        if (parts[0].equals("key_" + this.keyMappings[i].name)) {
                            int key = Integer.parseInt(parts[1]);
                            if (!glfwKeyCodes) {
                                key = Keyboard.fromLwjgl2(key);
                            }

                            if (key != Keyboard.KEY_NONE) {
                                this.keyMappings[i].key = key;
                            }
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

        Language.getInstance().setLanguage(this.language);
        this.language = Language.getInstance().getLanguage();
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
            printWriter.println("fpsLimit:" + this.fpsLimit);
            printWriter.println("difficulty:" + this.difficulty);
            printWriter.println("fancyGraphics:" + this.fancyGraphics);
            printWriter.println("ao:" + this.ambientOcclusion);
            printWriter.println("gamma:" + this.gamma);
            printWriter.println("bloom:" + this.bloom);
            printWriter.println("anisotropy:" + this.anisotropy);
            printWriter.println("lightPollution:" + this.lightPollution);
            printWriter.println("enableVsync:" + this.vsync);
            printWriter.println("skin:" + this.skin);
            printWriter.println("lastServer:" + this.lastMpIp);
            printWriter.println("lang:" + this.language);
            printWriter.println("keyCodes:glfw");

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
        FRAMERATE_LIMIT("options.framerateLimit", false, false),
        DIFFICULTY("options.difficulty", false, false),
        GRAPHICS("options.graphics", false, false),
        AMBIENT_OCCLUSION("options.ao", false, true),
        GUI_SCALE("options.guiScale", false, false),
        GAMMA("options.gamma", true, false),
        BLOOM("options.bloom", false, true),
        ANISOTROPY("options.maxAnisotropy", false, false),
        LIGHT_POLLUTION("options.lightPollution", true, false),
        VSYNC("options.vsync", false, true);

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
