package net.minecraft.client.platform;

import java.util.HashMap;
import java.util.Locale;
import java.util.Map;
import org.lwjgl.glfw.GLFW;
import org.lwjgl.glfw.GLFWCharCallback;
import org.lwjgl.glfw.GLFWKeyCallback;

/**
 * The keyboard, read from GLFW. Key codes everywhere in the game are GLFW key codes ({@code GLFW.GLFW_KEY_*}).
 *
 * <p>GLFW reports keys and typed characters through separate callbacks. The game handles both together, as one
 * {@code keyPressed(char, int)} call, so a character that GLFW reports right after the key that typed it is attached
 * to that key's event. A character that arrives without a key (from an input method, say) gets an event of its own
 * with the key {@link #KEY_NONE}. Keys that type control characters (Tab, Enter, Backspace, Escape, Delete, and Ctrl
 * with a letter) carry those characters, since GLFW does not report them as typed text.
 *
 * <p>Events are queued as GLFW delivers them, during {@link Window#update()}, and the game takes them during its tick
 * with {@link #next()}, the same way for every screen and for play.
 */
public final class Keyboard {
    /** The key of an event that only carries a typed character. */
    public static final int KEY_NONE = GLFW.GLFW_KEY_UNKNOWN;
    private static final int CAPACITY = 256;
    private static final int[] eventKeys = new int[CAPACITY];
    private static final byte[] eventStates = new byte[CAPACITY];
    private static final char[] eventChars = new char[CAPACITY];
    private static int head;
    private static int tail;
    /** The newest queued event, while a character typed by its key may still arrive; -1 once none can. */
    private static int lastPress = -1;
    private static int current = -1;
    private static boolean repeatEvents;
    private static long window;
    private static GLFWKeyCallback keyCallback;
    private static GLFWCharCallback charCallback;
    private static final Map<Integer, String> NAMES = new HashMap<>();
    private static final Map<String, Integer> BY_NAME = new HashMap<>();
    private static final Map<Integer, Integer> FROM_LWJGL2 = new HashMap<>();

    private Keyboard() {
    }

    static void install(long handle) {
        window = handle;
        head = tail = 0;
        lastPress = -1;
        keyCallback = GLFWKeyCallback.create((w, key, scancode, action, mods) -> onKey(key, action, mods));
        charCallback = GLFWCharCallback.create((w, codepoint) -> onChar(codepoint));
        GLFW.glfwSetKeyCallback(handle, keyCallback);
        GLFW.glfwSetCharCallback(handle, charCallback);
    }

    static void uninstall() {
        if (window != 0L) {
            GLFW.glfwSetKeyCallback(window, null);
            GLFW.glfwSetCharCallback(window, null);
        }

        if (keyCallback != null) {
            keyCallback.free();
            charCallback.free();
            keyCallback = null;
            charCallback = null;
        }

        window = 0L;
    }

    /** Called before GLFW delivers new events: a character never belongs to a key pressed in an earlier poll. */
    static void beginPoll() {
        lastPress = -1;
    }

    private static void onKey(int key, int action, int mods) {
        if (action == GLFW.GLFW_REPEAT && !repeatEvents) {
            return;
        }

        boolean down = action != GLFW.GLFW_RELEASE;
        int slot = push(key, action == GLFW.GLFW_RELEASE ? 0 : action == GLFW.GLFW_PRESS ? 1 : 2, down ? controlCharacter(key, mods) : 0);
        lastPress = down && slot >= 0 && eventChars[slot] == 0 ? slot : -1;
    }

    private static void onChar(int codepoint) {
        if (codepoint > 0xFFFF) {
            lastPress = -1;
            return;
        }

        if (lastPress >= 0) {
            eventChars[lastPress] = (char)codepoint;
        } else {
            push(KEY_NONE, 1, (char)codepoint);
        }

        lastPress = -1;
    }

    private static int push(int key, int state, char ch) {
        int next = (tail + 1) % CAPACITY;
        if (next == head) {
            // A full queue drops the oldest event rather than the newest; nobody reads 255 keys late anyway.
            head = (head + 1) % CAPACITY;
        }

        int slot = tail;
        eventKeys[slot] = key;
        eventStates[slot] = (byte)state;
        eventChars[slot] = ch;
        tail = next;
        return slot;
    }

    /** The character a key types that GLFW leaves out of its text input, or 0. */
    private static char controlCharacter(int key, int mods) {
        if ((mods & GLFW.GLFW_MOD_CONTROL) != 0 && key >= GLFW.GLFW_KEY_A && key <= GLFW.GLFW_KEY_Z) {
            // Ctrl+V is character 22, which is how the text boxes recognise a paste.
            return (char)(key - GLFW.GLFW_KEY_A + 1);
        }

        switch (key) {
            case GLFW.GLFW_KEY_TAB:
                return '\t';
            case GLFW.GLFW_KEY_ENTER:
            case GLFW.GLFW_KEY_KP_ENTER:
                return '\r';
            case GLFW.GLFW_KEY_BACKSPACE:
                return '\b';
            case GLFW.GLFW_KEY_ESCAPE:
                return (char)27;
            case GLFW.GLFW_KEY_DELETE:
                return (char)127;
            default:
                return 0;
        }
    }

    /** Moves to the next queued event; false when there is none. */
    public static boolean next() {
        if (head == tail) {
            current = -1;
            return false;
        }

        current = head;
        head = (head + 1) % CAPACITY;
        if (lastPress == current) {
            lastPress = -1;
        }

        return true;
    }

    public static int getEventKey() {
        return current < 0 ? KEY_NONE : eventKeys[current];
    }

    /** True for a press (or a repeat, when repeats are on), false for a release. */
    public static boolean getEventKeyState() {
        return current >= 0 && eventStates[current] != 0;
    }

    public static boolean isRepeatEvent() {
        return current >= 0 && eventStates[current] == 2;
    }

    public static char getEventCharacter() {
        return current < 0 ? 0 : eventChars[current];
    }

    public static boolean isKeyDown(int key) {
        return window != 0L && key > GLFW.GLFW_KEY_UNKNOWN && key <= GLFW.GLFW_KEY_LAST && GLFW.glfwGetKey(window, key) == GLFW.GLFW_PRESS;
    }

    public static boolean isShiftDown() {
        return isKeyDown(GLFW.GLFW_KEY_LEFT_SHIFT) || isKeyDown(GLFW.GLFW_KEY_RIGHT_SHIFT);
    }

    /** Whether a held key keeps producing events, as text boxes want. Off by default. */
    public static void enableRepeatEvents(boolean enable) {
        repeatEvents = enable;
    }

    /** Drops every queued event, such as keys pressed while a screen was being replaced. */
    public static void clearEvents() {
        head = tail;
        lastPress = -1;
        current = -1;
    }

    /** A key's name for the controls screen and the harness, in the style b1.7.3 showed: "W", "LSHIFT", "F3". */
    public static String getKeyName(int key) {
        String name = NAMES.get(key);
        return name != null ? name : "KEY" + key;
    }

    /** The key with the given name (see {@link #getKeyName}), case ignored; {@link #KEY_NONE} if there is none. */
    public static int getKeyIndex(String name) {
        Integer key = BY_NAME.get(name.toUpperCase(Locale.ROOT));
        return key != null ? key : KEY_NONE;
    }

    /**
     * The GLFW key for a key code saved by the game before PrimeCraft moved to LWJGL 3, when options.txt held
     * LWJGL 2 codes; {@link #KEY_NONE} for a code LWJGL 2 never had.
     */
    public static int fromLwjgl2(int code) {
        Integer key = FROM_LWJGL2.get(code);
        return key != null ? key : KEY_NONE;
    }

    private static void key(int glfw, int lwjgl2, String name) {
        NAMES.put(glfw, name);
        BY_NAME.put(name, glfw);
        if (lwjgl2 > 0) {
            FROM_LWJGL2.put(lwjgl2, glfw);
        }
    }

    static {
        key(GLFW.GLFW_KEY_ESCAPE, 1, "ESCAPE");
        String digits = "1234567890";
        for (int i = 0; i < 10; i++) {
            int glfw = i == 9 ? GLFW.GLFW_KEY_0 : GLFW.GLFW_KEY_1 + i;
            key(glfw, 2 + i, String.valueOf(digits.charAt(i)));
        }

        // Letters by their LWJGL 2 codes, which follow the rows of a US keyboard.
        String rows = "QWERTYUIOP";
        for (int i = 0; i < rows.length(); i++) {
            key(GLFW.GLFW_KEY_A + (rows.charAt(i) - 'A'), 16 + i, String.valueOf(rows.charAt(i)));
        }

        rows = "ASDFGHJKL";
        for (int i = 0; i < rows.length(); i++) {
            key(GLFW.GLFW_KEY_A + (rows.charAt(i) - 'A'), 30 + i, String.valueOf(rows.charAt(i)));
        }

        rows = "ZXCVBNM";
        for (int i = 0; i < rows.length(); i++) {
            key(GLFW.GLFW_KEY_A + (rows.charAt(i) - 'A'), 44 + i, String.valueOf(rows.charAt(i)));
        }

        key(GLFW.GLFW_KEY_MINUS, 12, "MINUS");
        key(GLFW.GLFW_KEY_EQUAL, 13, "EQUALS");
        key(GLFW.GLFW_KEY_BACKSPACE, 14, "BACK");
        key(GLFW.GLFW_KEY_TAB, 15, "TAB");
        key(GLFW.GLFW_KEY_LEFT_BRACKET, 26, "LBRACKET");
        key(GLFW.GLFW_KEY_RIGHT_BRACKET, 27, "RBRACKET");
        key(GLFW.GLFW_KEY_ENTER, 28, "RETURN");
        key(GLFW.GLFW_KEY_LEFT_CONTROL, 29, "LCONTROL");
        key(GLFW.GLFW_KEY_SEMICOLON, 39, "SEMICOLON");
        key(GLFW.GLFW_KEY_APOSTROPHE, 40, "APOSTROPHE");
        key(GLFW.GLFW_KEY_GRAVE_ACCENT, 41, "GRAVE");
        key(GLFW.GLFW_KEY_LEFT_SHIFT, 42, "LSHIFT");
        key(GLFW.GLFW_KEY_BACKSLASH, 43, "BACKSLASH");
        key(GLFW.GLFW_KEY_COMMA, 51, "COMMA");
        key(GLFW.GLFW_KEY_PERIOD, 52, "PERIOD");
        key(GLFW.GLFW_KEY_SLASH, 53, "SLASH");
        key(GLFW.GLFW_KEY_RIGHT_SHIFT, 54, "RSHIFT");
        key(GLFW.GLFW_KEY_KP_MULTIPLY, 55, "MULTIPLY");
        key(GLFW.GLFW_KEY_LEFT_ALT, 56, "LMENU");
        key(GLFW.GLFW_KEY_SPACE, 57, "SPACE");
        key(GLFW.GLFW_KEY_CAPS_LOCK, 58, "CAPITAL");
        for (int i = 0; i < 10; i++) {
            key(GLFW.GLFW_KEY_F1 + i, 59 + i, "F" + (i + 1));
        }

        key(GLFW.GLFW_KEY_NUM_LOCK, 69, "NUMLOCK");
        key(GLFW.GLFW_KEY_SCROLL_LOCK, 70, "SCROLL");
        int[] numpad = {82, 79, 80, 81, 75, 76, 77, 71, 72, 73};
        for (int i = 0; i < 10; i++) {
            key(GLFW.GLFW_KEY_KP_0 + i, numpad[i], "NUMPAD" + i);
        }

        key(GLFW.GLFW_KEY_KP_SUBTRACT, 74, "SUBTRACT");
        key(GLFW.GLFW_KEY_KP_ADD, 78, "ADD");
        key(GLFW.GLFW_KEY_KP_DECIMAL, 83, "DECIMAL");
        key(GLFW.GLFW_KEY_F11, 87, "F11");
        key(GLFW.GLFW_KEY_F12, 88, "F12");
        key(GLFW.GLFW_KEY_F13, 100, "F13");
        key(GLFW.GLFW_KEY_F14, 101, "F14");
        key(GLFW.GLFW_KEY_F15, 102, "F15");
        for (int i = 15; i < 25; i++) {
            key(GLFW.GLFW_KEY_F1 + i, 0, "F" + (i + 1));
        }

        key(GLFW.GLFW_KEY_KP_EQUAL, 141, "NUMPADEQUALS");
        key(GLFW.GLFW_KEY_KP_ENTER, 156, "NUMPADENTER");
        key(GLFW.GLFW_KEY_RIGHT_CONTROL, 157, "RCONTROL");
        key(GLFW.GLFW_KEY_KP_DIVIDE, 181, "DIVIDE");
        key(GLFW.GLFW_KEY_PRINT_SCREEN, 183, "SYSRQ");
        key(GLFW.GLFW_KEY_RIGHT_ALT, 184, "RMENU");
        key(GLFW.GLFW_KEY_PAUSE, 197, "PAUSE");
        key(GLFW.GLFW_KEY_HOME, 199, "HOME");
        key(GLFW.GLFW_KEY_UP, 200, "UP");
        key(GLFW.GLFW_KEY_PAGE_UP, 201, "PRIOR");
        key(GLFW.GLFW_KEY_LEFT, 203, "LEFT");
        key(GLFW.GLFW_KEY_RIGHT, 205, "RIGHT");
        key(GLFW.GLFW_KEY_END, 207, "END");
        key(GLFW.GLFW_KEY_DOWN, 208, "DOWN");
        key(GLFW.GLFW_KEY_PAGE_DOWN, 209, "NEXT");
        key(GLFW.GLFW_KEY_INSERT, 210, "INSERT");
        key(GLFW.GLFW_KEY_DELETE, 211, "DELETE");
        key(GLFW.GLFW_KEY_LEFT_SUPER, 219, "LMETA");
        key(GLFW.GLFW_KEY_RIGHT_SUPER, 220, "RMETA");
        key(GLFW.GLFW_KEY_MENU, 221, "APPS");
        key(GLFW.GLFW_KEY_WORLD_1, 0, "WORLD1");
        key(GLFW.GLFW_KEY_WORLD_2, 0, "WORLD2");
    }
}
