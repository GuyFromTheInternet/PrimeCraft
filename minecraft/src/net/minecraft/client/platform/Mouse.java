package net.minecraft.client.platform;

import org.lwjgl.glfw.GLFW;
import org.lwjgl.glfw.GLFWCursorPosCallback;
import org.lwjgl.glfw.GLFWMouseButtonCallback;
import org.lwjgl.glfw.GLFWScrollCallback;

/**
 * The mouse, read from GLFW. Positions are in framebuffer pixels with the origin at the top left, so they match the
 * size the game renders at even where the desktop scales windows. While the mouse is grabbed the cursor is hidden
 * and held by GLFW, and only its movement counts ({@link #getDX()}, {@link #getDY()}), unaccelerated where the
 * platform offers raw motion.
 *
 * <p>Button presses, releases and wheel turns are queued as GLFW delivers them, during {@link Window#update()}, and the
 * game takes them during its tick with {@link #next()}.
 */
public final class Mouse {
    private static final int CAPACITY = 128;
    private static final int[] eventButtons = new int[CAPACITY];
    private static final boolean[] eventStates = new boolean[CAPACITY];
    private static final int[] eventWheels = new int[CAPACITY];
    private static final int[] eventXs = new int[CAPACITY];
    private static final int[] eventYs = new int[CAPACITY];
    private static int head;
    private static int tail;
    private static int current = -1;
    private static final boolean[] buttons = new boolean[GLFW.GLFW_MOUSE_BUTTON_LAST + 1];
    private static Window window;
    private static double x;
    private static double y;
    private static boolean placed;
    private static double moveX;
    private static double moveY;
    private static double wheel;
    private static boolean grabbed;
    private static GLFWCursorPosCallback posCallback;
    private static GLFWMouseButtonCallback buttonCallback;
    private static GLFWScrollCallback scrollCallback;

    private Mouse() {
    }

    static void install(Window owner) {
        window = owner;
        head = tail = 0;
        placed = false;
        long handle = owner.handle();
        posCallback = GLFWCursorPosCallback.create((w, xpos, ypos) -> onMove(xpos, ypos));
        buttonCallback = GLFWMouseButtonCallback.create((w, button, action, mods) -> onButton(button, action));
        scrollCallback = GLFWScrollCallback.create((w, xoffset, yoffset) -> onScroll(yoffset));
        GLFW.glfwSetCursorPosCallback(handle, posCallback);
        GLFW.glfwSetMouseButtonCallback(handle, buttonCallback);
        GLFW.glfwSetScrollCallback(handle, scrollCallback);
    }

    static void uninstall() {
        if (window != null) {
            long handle = window.handle();
            GLFW.glfwSetCursorPosCallback(handle, null);
            GLFW.glfwSetMouseButtonCallback(handle, null);
            GLFW.glfwSetScrollCallback(handle, null);
        }

        if (posCallback != null) {
            posCallback.free();
            buttonCallback.free();
            scrollCallback.free();
            posCallback = null;
        }

        window = null;
    }

    private static void onMove(double windowX, double windowY) {
        double nx = windowX * window.getFramebufferScaleX();
        double ny = windowY * window.getFramebufferScaleY();
        if (placed) {
            moveX += nx - x;
            moveY += ny - y;
        }

        x = nx;
        y = ny;
        placed = true;
    }

    private static void onButton(int button, int action) {
        if (button < 0 || button >= buttons.length) {
            return;
        }

        boolean down = action == GLFW.GLFW_PRESS;
        buttons[button] = down;
        push(button, down, 0);
    }

    private static void onScroll(double amount) {
        wheel += amount;
        int notches = (int)wheel;
        if (notches != 0) {
            // Trackpads scroll in fractions of a notch; the game counts whole notches, so the rest waits for more.
            wheel -= notches;
            push(-1, false, notches);
        }
    }

    private static void push(int button, boolean state, int wheelNotches) {
        int next = (tail + 1) % CAPACITY;
        if (next == head) {
            head = (head + 1) % CAPACITY;
        }

        eventButtons[tail] = button;
        eventStates[tail] = state;
        eventWheels[tail] = wheelNotches;
        eventXs[tail] = (int)x;
        eventYs[tail] = (int)y;
        tail = next;
    }

    /** Moves to the next queued event; false when there is none. */
    public static boolean next() {
        if (head == tail) {
            current = -1;
            return false;
        }

        current = head;
        head = (head + 1) % CAPACITY;
        return true;
    }

    /** The button of the event: 0 left, 1 right, 2 middle; -1 for a wheel turn. */
    public static int getEventButton() {
        return current < 0 ? -1 : eventButtons[current];
    }

    public static boolean getEventButtonState() {
        return current >= 0 && eventStates[current];
    }

    /** Whole wheel notches of the event, positive away from the user; 0 for a button event. */
    public static int getEventDWheel() {
        return current < 0 ? 0 : eventWheels[current];
    }

    public static int getEventX() {
        return current < 0 ? getX() : eventXs[current];
    }

    public static int getEventY() {
        return current < 0 ? getY() : eventYs[current];
    }

    /** The cursor's position in framebuffer pixels from the left. */
    public static int getX() {
        return (int)x;
    }

    /** The cursor's position in framebuffer pixels from the top. */
    public static int getY() {
        return (int)y;
    }

    /** Horizontal movement since the last call, in pixels, positive to the right. */
    public static float getDX() {
        float d = (float)moveX;
        moveX = 0.0;
        return d;
    }

    /** Vertical movement since the last call, in pixels, positive downwards. */
    public static float getDY() {
        float d = (float)moveY;
        moveY = 0.0;
        return d;
    }

    public static boolean isButtonDown(int button) {
        return button >= 0 && button < buttons.length && buttons[button];
    }

    public static boolean isGrabbed() {
        return grabbed;
    }

    /** Hides and holds the cursor for steering the camera, or frees it in the middle of the window. */
    public static void setGrabbed(boolean grab) {
        if (window == null || grab == grabbed) {
            return;
        }

        grabbed = grab;
        long handle = window.handle();
        if (grab) {
            GLFW.glfwSetInputMode(handle, GLFW.GLFW_CURSOR, GLFW.GLFW_CURSOR_DISABLED);
            if (GLFW.glfwRawMouseMotionSupported()) {
                GLFW.glfwSetInputMode(handle, GLFW.GLFW_RAW_MOUSE_MOTION, GLFW.GLFW_TRUE);
            }
        } else {
            GLFW.glfwSetInputMode(handle, GLFW.GLFW_CURSOR, GLFW.GLFW_CURSOR_NORMAL);
            int[] w = new int[1];
            int[] h = new int[1];
            GLFW.glfwGetWindowSize(handle, w, h);
            GLFW.glfwSetCursorPos(handle, w[0] / 2.0, h[0] / 2.0);
        }

        // Switching modes moves the cursor; that jump is not the player's movement.
        placed = false;
        moveX = 0.0;
        moveY = 0.0;
    }

    /** Drops every queued event and forgets held buttons, as when the window loses focus. */
    public static void clearEvents() {
        head = tail;
        current = -1;
    }
}
