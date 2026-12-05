package net.minecraft.client.platform;

import org.lwjgl.glfw.GLFW;
import org.lwjgl.glfw.GLFWErrorCallback;
import org.lwjgl.glfw.GLFWVidMode;
import org.lwjgl.opengl.GL;
import org.lwjgl.opengl.GLUtil;
import org.lwjgl.system.Callback;
import org.lwjgl.system.MemoryUtil;

/**
 * The game window and its OpenGL context, made with GLFW.
 *
 * <p>Everything here runs on the thread that called {@link #initPlatform()}, which is the game's own thread: GLFW
 * wants its windows made and its events handled on one thread, and on macOS that thread must be the first one.
 *
 * <p>Set the system property {@code primecraft.glDebug} to get a debug context whose messages go to standard error.
 */
public final class Window {
    private static GLFWErrorCallback errorCallback;
    private final long handle;
    private int framebufferWidth;
    private int framebufferHeight;
    private int windowWidth;
    private int windowHeight;
    private boolean fullscreen;
    private int windowedX;
    private int windowedY;
    private int windowedWidth;
    private int windowedHeight;
    private Callback debugCallback;
    /** Whether a frame waits for the screen's refresh to be shown (setVsync); the context starts without. */
    private boolean vsync;

    /** Starts GLFW. Call once, before making a window, on the thread that will run the game. */
    public static void initPlatform() {
        errorCallback = GLFWErrorCallback.createPrint(System.err);
        GLFW.glfwSetErrorCallback(errorCallback);
        if (!GLFW.glfwInit()) {
            throw new IllegalStateException("GLFW could not start");
        }
    }

    /** Stops GLFW once every window is gone. */
    public static void terminatePlatform() {
        GLFW.glfwTerminate();
        GLFW.glfwSetErrorCallback(null);
        if (errorCallback != null) {
            errorCallback.free();
            errorCallback = null;
        }
    }

    /**
     * Opens a window of the given size in framebuffer pixels, with an OpenGL 4.6 core context made current on this
     * thread. A window that is not visible still has its context; the test harness draws offscreen through it.
     */
    public Window(String title, int width, int height, boolean visible) {
        boolean debug = System.getProperty("primecraft.glDebug") != null;
        GLFW.glfwDefaultWindowHints();
        GLFW.glfwWindowHint(GLFW.GLFW_VISIBLE, GLFW.GLFW_FALSE);
        GLFW.glfwWindowHint(GLFW.GLFW_RESIZABLE, GLFW.GLFW_TRUE);
        GLFW.glfwWindowHint(GLFW.GLFW_DEPTH_BITS, 24);
        GLFW.glfwWindowHint(GLFW.GLFW_STENCIL_BITS, 8);
        GLFW.glfwWindowHint(GLFW.GLFW_CONTEXT_VERSION_MAJOR, 4);
        GLFW.glfwWindowHint(GLFW.GLFW_CONTEXT_VERSION_MINOR, 6);
        GLFW.glfwWindowHint(GLFW.GLFW_OPENGL_PROFILE, GLFW.GLFW_OPENGL_CORE_PROFILE);
        GLFW.glfwWindowHint(GLFW.GLFW_OPENGL_FORWARD_COMPAT, GLFW.GLFW_TRUE);
        GLFW.glfwWindowHint(GLFW.GLFW_OPENGL_DEBUG_CONTEXT, debug ? GLFW.GLFW_TRUE : GLFW.GLFW_FALSE);
        this.handle = GLFW.glfwCreateWindow(width, height, title, MemoryUtil.NULL, MemoryUtil.NULL);
        if (this.handle == MemoryUtil.NULL) {
            throw new IllegalStateException("Could not open a window with OpenGL; PrimeCraft needs a graphics driver with OpenGL 4.6");
        }

        GLFW.glfwMakeContextCurrent(this.handle);
        GL.createCapabilities();
        if (debug) {
            this.debugCallback = GLUtil.setupDebugMessageCallback(System.err);
        }

        // Frames are shown as soon as they are drawn until the game's options say otherwise (setVsync).
        GLFW.glfwSwapInterval(0);
        GLFWVidMode mode = GLFW.glfwGetVideoMode(GLFW.glfwGetPrimaryMonitor());
        if (mode != null) {
            int[] w = new int[1];
            int[] h = new int[1];
            GLFW.glfwGetWindowSize(this.handle, w, h);
            GLFW.glfwSetWindowPos(this.handle, Math.max(0, (mode.width() - w[0]) / 2), Math.max(0, (mode.height() - h[0]) / 2));
        }

        this.refreshSize();
        Keyboard.install(this.handle);
        Mouse.install(this);
        if (visible) {
            GLFW.glfwShowWindow(this.handle);
            GLFW.glfwFocusWindow(this.handle);
        }
    }

    long handle() {
        return this.handle;
    }

    /** Shows the frame just drawn, then takes in the input that arrived since the last update. */
    public void update() {
        GLFW.glfwSwapBuffers(this.handle);
        this.pollEvents();
    }

    /**
     * Whether a frame, once drawn, waits for the screen's next refresh to be shown (VSync): the picture never tears, and
     * no frame is drawn that the screen has no time to show, for at most one refresh of delay. The driver is told only
     * when it changes, so this can be called every frame.
     */
    public void setVsync(boolean vsync) {
        if (vsync != this.vsync) {
            this.vsync = vsync;
            GLFW.glfwSwapInterval(vsync ? 1 : 0);
        }
    }

    /** Takes in the input that arrived since the last poll, without showing a frame. */
    public void pollEvents() {
        Keyboard.beginPoll();
        GLFW.glfwPollEvents();
        this.refreshSize();
    }

    private void refreshSize() {
        int[] w = new int[1];
        int[] h = new int[1];
        GLFW.glfwGetFramebufferSize(this.handle, w, h);
        this.framebufferWidth = w[0];
        this.framebufferHeight = h[0];
        GLFW.glfwGetWindowSize(this.handle, w, h);
        this.windowWidth = w[0];
        this.windowHeight = h[0];
    }

    /** Whether the user asked to close the window. */
    public boolean shouldClose() {
        return GLFW.glfwWindowShouldClose(this.handle);
    }

    public boolean isFocused() {
        return GLFW.glfwGetWindowAttrib(this.handle, GLFW.GLFW_FOCUSED) == GLFW.GLFW_TRUE;
    }

    /** Whether the window is minimised, when its framebuffer has no pixels to draw. */
    public boolean isIconified() {
        return GLFW.glfwGetWindowAttrib(this.handle, GLFW.GLFW_ICONIFIED) == GLFW.GLFW_TRUE;
    }

    /** The drawable width in pixels; 0 while minimised. */
    public int getFramebufferWidth() {
        return this.framebufferWidth;
    }

    /** The drawable height in pixels; 0 while minimised. */
    public int getFramebufferHeight() {
        return this.framebufferHeight;
    }

    /** Framebuffer pixels per window unit across: more than 1 where the desktop scales windows, as on Retina screens. */
    double getFramebufferScaleX() {
        return this.windowWidth > 0 ? (double)this.framebufferWidth / this.windowWidth : 1.0;
    }

    double getFramebufferScaleY() {
        return this.windowHeight > 0 ? (double)this.framebufferHeight / this.windowHeight : 1.0;
    }

    public boolean isFullscreen() {
        return this.fullscreen;
    }

    /** Fills the monitor the window is mostly on, at its desktop resolution, or returns to the window as it was. */
    public void setFullscreen(boolean fullscreen) {
        if (fullscreen == this.fullscreen) {
            return;
        }

        if (fullscreen) {
            int[] x = new int[1];
            int[] y = new int[1];
            int[] w = new int[1];
            int[] h = new int[1];
            GLFW.glfwGetWindowPos(this.handle, x, y);
            GLFW.glfwGetWindowSize(this.handle, w, h);
            this.windowedX = x[0];
            this.windowedY = y[0];
            this.windowedWidth = w[0];
            this.windowedHeight = h[0];
            long monitor = this.monitorUnderWindow();
            GLFWVidMode mode = GLFW.glfwGetVideoMode(monitor);
            if (mode == null) {
                return;
            }

            GLFW.glfwSetWindowMonitor(this.handle, monitor, 0, 0, mode.width(), mode.height(), mode.refreshRate());
        } else {
            GLFW.glfwSetWindowMonitor(
                this.handle, MemoryUtil.NULL, this.windowedX, this.windowedY, this.windowedWidth, this.windowedHeight, GLFW.GLFW_DONT_CARE
            );
        }

        this.fullscreen = fullscreen;
        this.refreshSize();
        // A driver may drop the swap interval with the old mode, so it is set again, as later versions of the game do.
        GLFW.glfwSwapInterval(this.vsync ? 1 : 0);
    }

    private long monitorUnderWindow() {
        int[] x = new int[1];
        int[] y = new int[1];
        GLFW.glfwGetWindowPos(this.handle, x, y);
        int cx = x[0] + this.windowWidth / 2;
        int cy = y[0] + this.windowHeight / 2;
        org.lwjgl.PointerBuffer monitors = GLFW.glfwGetMonitors();
        if (monitors != null) {
            for (int i = 0; i < monitors.limit(); i++) {
                long monitor = monitors.get(i);
                GLFWVidMode mode = GLFW.glfwGetVideoMode(monitor);
                int[] mx = new int[1];
                int[] my = new int[1];
                GLFW.glfwGetMonitorPos(monitor, mx, my);
                if (mode != null && cx >= mx[0] && cx < mx[0] + mode.width() && cy >= my[0] && cy < my[0] + mode.height()) {
                    return monitor;
                }
            }
        }

        return GLFW.glfwGetPrimaryMonitor();
    }

    /** Resizes the window so its framebuffer has the given size, as near as the desktop scaling allows. */
    public void setFramebufferSize(int width, int height) {
        GLFW.glfwSetWindowSize(this.handle, (int)Math.round(width / this.getFramebufferScaleX()), (int)Math.round(height / this.getFramebufferScaleY()));
        this.refreshSize();
    }

    public void setTitle(String title) {
        GLFW.glfwSetWindowTitle(this.handle, title);
    }

    /** Closes the window and frees its context; nothing may draw afterwards. */
    public void destroy() {
        Keyboard.uninstall();
        Mouse.uninstall();
        if (this.debugCallback != null) {
            this.debugCallback.free();
            this.debugCallback = null;
        }

        GL.setCapabilities(null);
        GLFW.glfwDestroyWindow(this.handle);
    }
}
