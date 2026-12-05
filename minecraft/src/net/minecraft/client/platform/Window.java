package net.minecraft.client.platform;

import org.lwjgl.PointerBuffer;
import org.lwjgl.glfw.GLFW;
import org.lwjgl.glfw.GLFWErrorCallback;
import org.lwjgl.glfw.GLFWVidMode;
import org.lwjgl.opengl.GL;
import org.lwjgl.opengl.GL11C;
import org.lwjgl.opengl.GLUtil;
import org.lwjgl.system.Callback;
import org.lwjgl.system.MemoryStack;
import org.lwjgl.system.MemoryUtil;
import org.lwjgl.system.Platform;

/**
 * The game window and its OpenGL context, made with GLFW.
 *
 * <p>Everything here runs on the thread that called {@link #initPlatform()}, which is the game's own thread: GLFW
 * wants its windows made and its events handled on one thread, and on macOS that thread must be the first one.
 *
 * <p>Set the system property {@code primecraft.glDebug} to get a debug context whose messages go to standard error.
 */
public final class Window {
    /** Begins every error that comes of the computer lacking the OpenGL the game draws with (see CrashInfoPanel). */
    public static final String NEEDS_OPENGL = "PrimeCraft needs OpenGL 4.6";
    private static GLFWErrorCallback errorCallback;
    /**
     * The OpenGL the window was given, as its renderer, version and vendor, and the vendor alone; null until a window is
     * open. Crash reports read these rather than ask OpenGL: with no context current, LWJGL aborts the whole program.
     */
    private static volatile String openGl;
    private static volatile String openGlVendor;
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
        boolean started;
        try {
            started = GLFW.glfwInit();
        } catch (IllegalStateException e) {
            // LWJGL refuses GLFW on macOS off the process's first thread: the JVM was not started with -XstartOnFirstThread.
            throw new IllegalStateException(onMac("GLFW could not start: " + e.getMessage()), e);
        }

        if (!started) {
            throw new IllegalStateException(onMac("GLFW could not start" + lastGlfwError()));
        }
    }

    /**
     * Why the game could not start, said first on a Mac: macOS's own OpenGL stops at 4.1, so the game runs there only on
     * an OpenGL 4.6 the user has put in its place (such as Mesa's Zink over a Vulkan driver), which also needs the JVM
     * started with -XstartOnFirstThread.
     */
    private static String onMac(String why) {
        return Platform.get() == Platform.MACOSX ? NEEDS_OPENGL + ", and macOS's own OpenGL stops at 4.1 (" + why + ")" : why;
    }

    /** What GLFW last said went wrong on this thread, as ": " and its words, or nothing if it said nothing. */
    private static String lastGlfwError() {
        try (MemoryStack stack = MemoryStack.stackPush()) {
            PointerBuffer description = stack.mallocPointer(1);
            if (GLFW.glfwGetError(description) == GLFW.GLFW_NO_ERROR || description.get(0) == MemoryUtil.NULL) {
                return "";
            }

            return ": " + MemoryUtil.memUTF8(description.get(0));
        }
    }

    /**
     * The OpenGL the game's window was given, as its renderer, version and vendor; or null if no window was opened. For
     * crash reports, which must not ask OpenGL themselves.
     */
    public static String describeOpenGl() {
        return openGl;
    }

    /** The vendor of the OpenGL the game's window was given, or "" if no window was opened. */
    public static String openGlVendor() {
        return openGlVendor == null ? "" : openGlVendor;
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
            throw new IllegalStateException(NEEDS_OPENGL + ", and this computer's graphics driver could not open a window with it" + lastGlfwError());
        }

        GLFW.glfwMakeContextCurrent(this.handle);
        GL.createCapabilities();
        openGlVendor = GL11C.glGetString(GL11C.GL_VENDOR);
        openGl = GL11C.glGetString(GL11C.GL_RENDERER) + " version " + GL11C.glGetString(GL11C.GL_VERSION) + ", " + openGlVendor;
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
