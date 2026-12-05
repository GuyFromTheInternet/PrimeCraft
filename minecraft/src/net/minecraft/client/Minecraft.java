package net.minecraft.client;

import java.awt.BorderLayout;
import java.awt.Frame;
import java.awt.GraphicsEnvironment;
import java.awt.event.WindowAdapter;
import java.awt.event.WindowEvent;
import java.io.File;
import java.io.IOException;
import java.net.HttpURLConnection;
import java.net.URL;
import net.minecraft.Pos;
import net.minecraft.client.gamemode.CreativeMode;
import net.minecraft.client.gamemode.GameMode;
import net.minecraft.client.gui.AchievementPopup;
import net.minecraft.client.gui.ChatScreen;
import net.minecraft.client.gui.DeathScreen;
import net.minecraft.client.gui.EffectsScreen;
import net.minecraft.client.gui.ErrorScreen;
import net.minecraft.client.gui.Font;
import net.minecraft.client.gui.Gui;
import net.minecraft.client.gui.InBedScreen;
import net.minecraft.client.gui.LevelConflictScreen;
import net.minecraft.client.gui.OutOfMemoryScreen;
import net.minecraft.client.gui.PauseScreen;
import net.minecraft.client.gui.Screen;
import net.minecraft.client.gui.ScreenSizeCalculator;
import net.minecraft.client.gui.inventory.InventoryScreen;
import net.minecraft.client.harness.TestHarness;
import net.minecraft.client.model.HumanoidModel;
import net.minecraft.client.multiplayer.ClientConnection;
import net.minecraft.client.multiplayer.ConnectScreen;
import net.minecraft.client.multiplayer.MultiplayerLocalPlayer;
import net.minecraft.client.particle.ParticleEngine;
import net.minecraft.client.platform.Keyboard;
import net.minecraft.client.platform.Mouse;
import net.minecraft.client.platform.Window;
import net.minecraft.client.player.KeyboardInput;
import net.minecraft.client.player.LocalPlayer;
import net.minecraft.client.renderer.GameRenderer;
import net.minecraft.client.renderer.ItemInHandRenderer;
import net.minecraft.client.renderer.LevelRenderer;
import net.minecraft.client.renderer.Tesselator;
import net.minecraft.client.renderer.Textures;
import net.minecraft.client.renderer.TileRenderer;
import net.minecraft.client.renderer.entity.EntityRenderDispatcher;
import net.minecraft.client.renderer.gpu.FrameProfiler;
import net.minecraft.client.renderer.gpu.RenderSystem;
import net.minecraft.client.renderer.terrain.TerrainRenderer;
import net.minecraft.client.renderer.ptexture.ClockTexture;
import net.minecraft.client.renderer.ptexture.CompassTexture;
import net.minecraft.client.renderer.ptexture.FireTexture;
import net.minecraft.client.renderer.ptexture.LavaSideTexture;
import net.minecraft.client.renderer.ptexture.LavaTexture;
import net.minecraft.client.renderer.ptexture.PortalTexture;
import net.minecraft.client.renderer.ptexture.WaterSideTexture;
import net.minecraft.client.renderer.ptexture.WaterTexture;
import net.minecraft.client.skins.TexturePackRepository;
import net.minecraft.client.sound.SoundEngine;
import net.minecraft.client.title.TitleScreen;
import net.minecraft.locale.I18n;
import net.minecraft.stats.Achievements;
import net.minecraft.stats.DescriptionFormatter;
import net.minecraft.stats.PlayerStats;
import net.minecraft.stats.Stats;
import net.minecraft.world.entity.Mob;
import net.minecraft.world.entity.player.Player;
import net.minecraft.world.item.ItemInstance;
import net.minecraft.world.level.FoliageColor;
import net.minecraft.world.level.GrassColor;
import net.minecraft.world.level.Level;
import net.minecraft.world.level.LevelConflictException;
import net.minecraft.world.level.PortalForcer;
import net.minecraft.world.level.WaterColor;
import net.minecraft.world.level.chunk.ChunkCache;
import net.minecraft.world.level.chunk.ChunkSource;
import net.minecraft.world.level.dimension.Dimension;
import net.minecraft.world.level.storage.LevelStorage;
import net.minecraft.world.level.storage.LevelStorageSource;
import net.minecraft.world.level.storage.McRegionLevelStorageSource;
import net.minecraft.world.level.tile.Tile;
import net.minecraft.world.phys.AABB;
import net.minecraft.world.phys.HitResult;
import net.minecraft.world.phys.Vec3;
import org.lwjgl.glfw.GLFW;
import org.lwjgl.opengl.GL11C;
import util.Mth;

public abstract class Minecraft implements Runnable {
    public static byte[] memoryReserve = new byte[10485760];
    private static Minecraft instance;
    public GameMode gameMode;
    private boolean fullscreen = false;
    private boolean onCrashCalled = false;
    public int width;
    public int height;
    private Timer timer = new Timer(20.0F);
    public Level level;
    public LevelRenderer levelRenderer;
    public LocalPlayer player;
    public Mob cameraTargetPlayer;
    public ParticleEngine particleEngine;
    public User user = null;
    public String serverDomain;
    /** The game window; null until {@link #init()} opens it. */
    public Window window;
    public volatile boolean pause = false;
    public Textures textures;
    public Font font;
    public Screen screen = null;
    public ProgressRenderer progressRenderer = new ProgressRenderer(this);
    public GameRenderer gameRenderer;
    private BackgroundDownloader bgLoader;
    private int ticks = 0;
    private int missTime = 0;
    public AchievementPopup achievementPopup = new AchievementPopup(this);
    public Gui gui;
    public boolean noRender = false;
    public HumanoidModel humanoidModel = new HumanoidModel(0.0F);
    public HitResult hitResult = null;
    public Options options;
    public SoundEngine soundEngine = new SoundEngine();
    public MouseHandler mouseHandler;
    public TexturePackRepository skins;
    private File workingDirectory;
    private LevelStorageSource storageSource;
    public static long[] frameTimes = new long[512];
    public static long[] tickTimes = new long[512];
    public static int frameTimePos = 0;
    public static long unlicensedTime = 0L;
    public PlayerStats stats;
    private String connectToIp;
    private int connectToPort;
    private WaterTexture waterTexture = new WaterTexture();
    private LavaTexture lavaTexture = new LavaTexture();
    private static File workDir = null;
    public volatile boolean running = true;
    public String fpsString = "";
    boolean wasDown = false;
    long lastTimer = -1L;
    public boolean mouseGrabbed = false;
    private int lastClickTick = 0;
    public boolean isRaining = false;
    long lastTickTime = System.currentTimeMillis();
    private int recheckPlayerIn = 0;
    /** The automated test harness driving this game, or null in normal play. */
    public TestHarness harness;

    public Minecraft(int width, int height, boolean fullscreen) {
        Stats.init();
        this.fullscreen = fullscreen;
        new Thread("Timer hack thread") {
            {
                this.setDaemon(true);
                this.start();
            }

            public void run() {
                while (Minecraft.this.running) {
                    try {
                        Thread.sleep(2147483647L);
                    } catch (InterruptedException e) {
                    }
                }
            }
        };
        this.width = width;
        this.height = height;
        instance = this;
    }

    public void reportCrash(CrashReport report) {
        this.onCrashCalled = true;
        this.onCrash(report);
    }

    public abstract void onCrash(CrashReport crashReport);

    public void connectTo(String connectToIp, int connectToPort) {
        this.connectToIp = connectToIp;
        this.connectToPort = connectToPort;
    }

    public void init() throws IOException {
        Window.initPlatform();
        this.window = new Window("Minecraft Minecraft Beta 1.7.3", this.width, this.height, this.harness == null || !this.harness.wantsOffscreen());
        RenderSystem.init();
        if (this.fullscreen) {
            this.window.setFullscreen(true);
        }

        if (this.harness == null || !this.harness.wantsOffscreen()) {
            this.width = Math.max(1, this.window.getFramebufferWidth());
            this.height = Math.max(1, this.window.getFramebufferHeight());
        }

        if (this.harness != null) {
            this.harness.onDisplayCreated();
        }

        this.workingDirectory = getWorkingDirectory();
        this.storageSource = new McRegionLevelStorageSource(new File(this.workingDirectory, "saves"));
        this.options = new Options(this, this.workingDirectory);
        this.skins = new TexturePackRepository(this, this.workingDirectory);
        this.textures = new Textures(this.skins, this.options);
        this.font = new Font(this.options, "/font/default.png", this.textures);
        WaterColor.init(this.textures.loadPixels("/misc/watercolor.png"));
        GrassColor.init(this.textures.loadPixels("/misc/grasscolor.png"));
        FoliageColor.init(this.textures.loadPixels("/misc/foliagecolor.png"));
        this.gameRenderer = new GameRenderer(this);
        EntityRenderDispatcher.instance.itemInHandRenderer = new ItemInHandRenderer(this);
        this.stats = new PlayerStats(this.user, this.workingDirectory);
        Achievements.openInventory.setDescriptionFormatter(new DescriptionFormatter() {
            public String format(String description) {
                return String.format(description, Keyboard.getKeyName(Minecraft.this.options.keyInventory.key));
            }
        });
        this.renderLoadingScreen();
        this.mouseHandler = new MouseHandler();
        this.checkGlError("Pre startup");
        RenderSystem.enableTexture();
        RenderSystem.enableDepthTest();
        RenderSystem.depthFunc(515);
        RenderSystem.enableAlphaTest();
        RenderSystem.alphaThreshold(0.1F);
        RenderSystem.matrixMode(RenderSystem.PROJECTION);
        RenderSystem.loadIdentity();
        RenderSystem.matrixMode(RenderSystem.MODELVIEW);
        this.checkGlError("Startup");
        this.soundEngine.init(this.options);
        this.textures.addDynamicTexture(this.lavaTexture);
        this.textures.addDynamicTexture(this.waterTexture);
        this.textures.addDynamicTexture(new PortalTexture());
        this.textures.addDynamicTexture(new CompassTexture(this));
        this.textures.addDynamicTexture(new ClockTexture(this));
        this.textures.addDynamicTexture(new WaterSideTexture());
        this.textures.addDynamicTexture(new LavaSideTexture());
        this.textures.addDynamicTexture(new FireTexture(0));
        this.textures.addDynamicTexture(new FireTexture(1));
        this.levelRenderer = new LevelRenderer(this, this.textures);
        this.textures.reloadAtlases();
        RenderSystem.viewport(0, 0, this.width, this.height);
        this.particleEngine = new ParticleEngine(this.level, this.textures, this.gameRenderer.atmosphere.air);

        if (this.harness == null) {
            try {
                this.bgLoader = new BackgroundDownloader(this.workingDirectory, this);
                this.bgLoader.start();
            } catch (Exception e) {
            }
        }

        this.checkGlError("Post startup");
        this.gui = new Gui(this);
        if (this.harness != null) {
            this.harness.onStartup();
        } else if (this.connectToIp != null) {
            this.setScreen(new ConnectScreen(this, this.connectToIp, this.connectToPort));
        } else {
            this.setScreen(new TitleScreen());
        }
    }

    private void renderLoadingScreen() {
        ScreenSizeCalculator ssc = new ScreenSizeCalculator(this.options, this.width, this.height);
        RenderSystem.clear(16640);
        RenderSystem.matrixMode(RenderSystem.PROJECTION);
        RenderSystem.loadIdentity();
        RenderSystem.ortho(0.0, ssc.exactWidth, ssc.exactHeight, 0.0, 1000.0, 3000.0);
        RenderSystem.matrixMode(RenderSystem.MODELVIEW);
        RenderSystem.loadIdentity();
        RenderSystem.translate(0.0F, 0.0F, -2000.0F);
        RenderSystem.viewport(0, 0, this.width, this.height);
        RenderSystem.clearColor(0.0F, 0.0F, 0.0F, 0.0F);
        Tesselator t = Tesselator.instance;
        RenderSystem.disableLighting();
        RenderSystem.enableTexture();
        RenderSystem.disableFog();
        RenderSystem.bindTexture(this.textures.loadTexture("/title/mojang.png"));
        t.begin();
        t.color(16777215);
        t.vertexUV(0.0, this.height, 0.0, 0.0, 0.0);
        t.vertexUV(this.width, this.height, 0.0, 0.0, 0.0);
        t.vertexUV(this.width, 0.0, 0.0, 0.0, 0.0);
        t.vertexUV(0.0, 0.0, 0.0, 0.0, 0.0);
        t.end();
        short w = 256;
        short h = 256;
        RenderSystem.color(1.0F, 1.0F, 1.0F, 1.0F);
        t.color(16777215);
        this.blit((ssc.getWidth() - w) / 2, (ssc.getHeight() - h) / 2, 0, 0, w, h);
        RenderSystem.disableLighting();
        RenderSystem.disableFog();
        RenderSystem.enableAlphaTest();
        RenderSystem.alphaThreshold(0.1F);
        this.window.update();
    }

    public void blit(int x, int y, int sx, int sy, int w, int h) {
        float us = 0.00390625F;
        float vs = 0.00390625F;
        Tesselator t = Tesselator.instance;
        t.begin();
        t.vertexUV(x + 0, y + h, 0.0, (sx + 0) * us, (sy + h) * vs);
        t.vertexUV(x + w, y + h, 0.0, (sx + w) * us, (sy + h) * vs);
        t.vertexUV(x + w, y + 0, 0.0, (sx + w) * us, (sy + 0) * vs);
        t.vertexUV(x + 0, y + 0, 0.0, (sx + 0) * us, (sy + 0) * vs);
        t.end();
    }

    public static File getWorkingDirectory() {
        if (workDir == null) {
            workDir = getWorkingDirectory("minecraft");
        }

        return workDir;
    }

    /** Points the game at a working directory (saves, options, stats) before it starts, instead of the per-user default. */
    public static void setWorkingDirectory(File dir) {
        workDir = dir;
    }

    public static File getWorkingDirectory(String applicationName) {
        String userHome = System.getProperty("user.home", ".");
        File workingDirectory;
        switch (getPlatform()) {
            case linux:
            case solaris:
                workingDirectory = new File(userHome, '.' + applicationName + '/');
                break;
            case windows:
                String applicationData = System.getenv("APPDATA");
                if (applicationData != null) {
                    workingDirectory = new File(applicationData, "." + applicationName + '/');
                } else {
                    workingDirectory = new File(userHome, '.' + applicationName + '/');
                }
                break;
            case macos:
                workingDirectory = new File(userHome, "Library/Application Support/" + applicationName);
                break;
            default:
                workingDirectory = new File(userHome, applicationName + '/');
        }

        if (!workingDirectory.exists() && !workingDirectory.mkdirs()) {
            throw new RuntimeException("The working directory could not be created: " + workingDirectory);
        } else {
            return workingDirectory;
        }
    }

    private static Minecraft.OS getPlatform() {
        String osName = System.getProperty("os.name").toLowerCase();
        if (osName.contains("win")) {
            return Minecraft.OS.windows;
        } else if (osName.contains("mac")) {
            return Minecraft.OS.macos;
        } else if (osName.contains("solaris")) {
            return Minecraft.OS.solaris;
        } else if (osName.contains("sunos")) {
            return Minecraft.OS.solaris;
        } else if (osName.contains("linux")) {
            return Minecraft.OS.linux;
        } else {
            return osName.contains("unix") ? Minecraft.OS.linux : Minecraft.OS.unknown;
        }
    }

    public LevelStorageSource getLevelSource() {
        return this.storageSource;
    }

    public void setScreen(Screen screen) {
        if (!(this.screen instanceof ErrorScreen)) {
            if (this.screen != null) {
                this.screen.removed();
            }

            if (screen instanceof TitleScreen) {
                this.stats.beforeSave();
            }

            this.stats.saveNow();
            if (screen == null && this.level == null) {
                screen = new TitleScreen();
            } else if (screen == null && this.player.health <= 0) {
                screen = new DeathScreen();
            }

            if (screen instanceof TitleScreen) {
                this.gui.clearMessages();
            }

            this.screen = screen;
            if (screen != null) {
                this.releaseMouse();
                ScreenSizeCalculator ssc = new ScreenSizeCalculator(this.options, this.width, this.height);
                int screenWidth = ssc.getWidth();
                int screenHeight = ssc.getHeight();
                screen.init(this, screenWidth, screenHeight);
                this.noRender = false;
            } else {
                this.grabMouse();
            }
        }
    }

    private void checkGlError(String s) {
        int err = GL11C.glGetError();
        if (err != 0) {
            System.out.println("########## GL ERROR ##########");
            System.out.println("@ " + s);
            System.out.println(err + ": 0x" + Integer.toHexString(err));
        }
    }

    public void destroy() {
        try {
            this.stats.beforeSave();
            this.stats.saveNow();

            try {
                if (this.bgLoader != null) {
                    this.bgLoader.halt();
                }
            } catch (Exception e) {
            }

            System.out.println("Stopping!");

            try {
                this.setLevel(null);
            } catch (Throwable e) {
            }

            try {
                MemoryTracker.release();
            } catch (Throwable e) {
            }

            this.soundEngine.destroy();
        } finally {
            if (this.window != null) {
                this.window.destroy();
                Window.terminatePlatform();
            }

            if (this.harness != null) {
                this.harness.onShutdown();
            }

            if (!this.onCrashCalled) {
                System.exit(this.harness != null ? this.harness.getExitCode() : 0);
            }
        }

        System.gc();
    }

    public void run() {
        this.running = true;

        try {
            this.init();
        } catch (Exception e) {
            e.printStackTrace();
            this.reportCrash(new CrashReport("Failed to start game", e));
            return;
        }

        try {
            long now = System.currentTimeMillis();
            int frames = 0;

            while (this.running) {
                try {
                    AABB.resetPool();
                    Vec3.resetPool();
                    if (this.window.shouldClose()) {
                        this.stop();
                    }

                    if (this.pause && this.level != null) {
                        float a = this.timer.a;
                        this.timer.advanceTime();
                        this.timer.a = a;
                    } else {
                        this.timer.advanceTime();
                    }

                    if (this.harness != null && this.harness.isWorldFrozen()) {
                        // A world held still by the test harness is drawn exactly as of its last tick, so frames repeat.
                        this.timer.a = 1.0F;
                    }

                    if (this.harness != null) {
                        this.harness.beginFrame();
                    }

                    FrameProfiler.beginFrame();
                    long now2 = System.nanoTime();
                    FrameProfiler.begin(FrameProfiler.TICK);

                    for (int i = 0; i < this.timer.ticks; i++) {
                        this.ticks++;

                        try {
                            this.tick();
                        } catch (LevelConflictException e) {
                            this.level = null;
                            this.setLevel(null);
                            this.setScreen(new LevelConflictScreen());
                        }
                    }

                    FrameProfiler.end(FrameProfiler.TICK);
                    long elapsed = System.nanoTime() - now2;
                    this.checkGlError("Pre render");
                    TileRenderer.fancyGraphics = this.options.fancyGraphics;
                    this.soundEngine.update(this.player, this.timer.a);
                    RenderSystem.enableTexture();
                    if (this.level != null) {
                        FrameProfiler.begin(FrameProfiler.LIGHT_ENGINE);
                        this.level.updateLights();
                        FrameProfiler.end(FrameProfiler.LIGHT_ENGINE);
                    }

                    FrameProfiler.begin(FrameProfiler.SWAP);
                    this.window.setVsync(this.options.vsync);
                    this.window.update();
                    FrameProfiler.end(FrameProfiler.SWAP);

                    if (this.player != null && this.player.isInWall()) {
                        this.options.thirdPersonView = false;
                    }

                    if (!this.noRender) {
                        if (this.gameMode != null) {
                            this.gameMode.render(this.timer.a);
                        }

                        this.gameRenderer.render(this.timer.a);
                    }

                    if (!this.isWindowActive()) {
                        if (this.fullscreen) {
                            this.toggleFullScreen();
                        }

                        Thread.sleep(10L);
                    }

                    if (this.options.renderDebug) {
                        this.renderFpsMeter(elapsed);
                    } else {
                        this.lastTimer = System.nanoTime();
                    }

                    if (this.harness == null || this.harness.showToasts()) {
                        this.achievementPopup.render();
                    }

                    Thread.yield();
                    this.checkScreenshot();
                    FrameProfiler.endFrame();
                    if (this.harness != null) {
                        this.harness.endFrame();
                    }

                    // A minimised window has no pixels; the game keeps its last size until it is restored.
                    if ((this.harness == null || !this.harness.isOffscreen())
                        && this.window.getFramebufferWidth() > 0
                        && this.window.getFramebufferHeight() > 0
                        && (this.window.getFramebufferWidth() != this.width || this.window.getFramebufferHeight() != this.height)) {
                        this.resize(this.window.getFramebufferWidth(), this.window.getFramebufferHeight());
                    }

                    this.checkGlError("Post render");
                    frames++;

                    for (this.pause = !this.isOnline() && this.screen != null && this.screen.isPauseScreen();
                        System.currentTimeMillis() >= now + 1000L;
                        frames = 0
                    ) {
                        this.fpsString = frames + " fps, " + TerrainRenderer.updates + " chunk updates";
                        TerrainRenderer.updates = 0;
                        now += 1000L;
                    }
                } catch (LevelConflictException e) {
                    this.level = null;
                    this.setLevel(null);
                    this.setScreen(new LevelConflictScreen());
                } catch (OutOfMemoryError e) {
                    this.onOutOfMemory();
                    this.setScreen(new OutOfMemoryScreen());
                    System.gc();
                }
            }
        } catch (StopGameException e) {
        } catch (Throwable e) {
            this.onOutOfMemory();
            e.printStackTrace();
            this.reportCrash(new CrashReport("Unexpected error", e));
        } finally {
            this.destroy();
        }
    }

    public void onOutOfMemory() {
        try {
            memoryReserve = new byte[0];
            this.levelRenderer.deleteChunks();
        } catch (Throwable e) {
        }

        try {
            System.gc();
            AABB.clearPool();
            Vec3.clearPool();
        } catch (Throwable e) {
        }

        try {
            System.gc();
            this.setLevel(null);
        } catch (Throwable e) {
        }

        System.gc();
    }

    private void checkScreenshot() {
        if (Keyboard.isKeyDown(GLFW.GLFW_KEY_F2)) {
            if (!this.wasDown) {
                this.wasDown = true;
                this.gui.addMessage(Screenshot.grab(workDir, this.width, this.height));
            }
        } else {
            this.wasDown = false;
        }
    }

    private void renderFpsMeter(long tickTime) {
        long nsPerFrame = 16666666L;
        if (this.lastTimer == -1L) {
            this.lastTimer = System.nanoTime();
        }

        long now = System.nanoTime();
        tickTimes[frameTimePos & frameTimes.length - 1] = tickTime;
        frameTimes[frameTimePos++ & frameTimes.length - 1] = now - this.lastTimer;
        this.lastTimer = now;
        RenderSystem.clear(256);
        RenderSystem.matrixMode(RenderSystem.PROJECTION);
        RenderSystem.loadIdentity();
        RenderSystem.ortho(0.0, this.width, this.height, 0.0, 1000.0, 3000.0);
        RenderSystem.matrixMode(RenderSystem.MODELVIEW);
        RenderSystem.loadIdentity();
        RenderSystem.translate(0.0F, 0.0F, -2000.0F);
        RenderSystem.lineWidth(1.0F);
        RenderSystem.disableTexture();
        Tesselator t = Tesselator.instance;
        t.begin(7);
        int hh = (int)(nsPerFrame / 200000L);
        t.color(536870912);
        t.vertex(0.0, this.height - hh, 0.0);
        t.vertex(0.0, this.height, 0.0);
        t.vertex(frameTimes.length, this.height, 0.0);
        t.vertex(frameTimes.length, this.height - hh, 0.0);
        t.color(538968064);
        t.vertex(0.0, this.height - hh * 2, 0.0);
        t.vertex(0.0, this.height - hh, 0.0);
        t.vertex(frameTimes.length, this.height - hh, 0.0);
        t.vertex(frameTimes.length, this.height - hh * 2, 0.0);
        t.end();
        long total = 0L;

        for (int i = 0; i < frameTimes.length; i++) {
            total += frameTimes[i];
        }

        int hh2 = (int)(total / 200000L / frameTimes.length);
        t.begin(7);
        t.color(541065216);
        t.vertex(0.0, this.height - hh2, 0.0);
        t.vertex(0.0, this.height, 0.0);
        t.vertex(frameTimes.length, this.height, 0.0);
        t.vertex(frameTimes.length, this.height - hh2, 0.0);
        t.end();
        t.begin(1);

        for (int i = 0; i < frameTimes.length; i++) {
            int age = (i - frameTimePos & frameTimes.length - 1) * 255 / frameTimes.length;
            int cc = age * age / 255;
            cc = cc * cc / 255;
            int cc2 = cc * cc / 255;
            cc2 = cc2 * cc2 / 255;
            if (frameTimes[i] > nsPerFrame) {
                t.color(-16777216 + cc * 65536);
            } else {
                t.color(-16777216 + cc * 256);
            }

            long time = frameTimes[i] / 200000L;
            long time2 = tickTimes[i] / 200000L;
            t.vertex(i + 0.5F, (float)(this.height - time) + 0.5F, 0.0);
            t.vertex(i + 0.5F, this.height + 0.5F, 0.0);
            t.color(-16777216 + cc * 65536 + cc * 256 + cc * 1);
            t.vertex(i + 0.5F, (float)(this.height - time) + 0.5F, 0.0);
            t.vertex(i + 0.5F, (float)(this.height - (time - time2)) + 0.5F, 0.0);
        }

        t.end();
        RenderSystem.enableTexture();
    }

    public void stop() {
        this.running = false;
    }

    public void grabMouse() {
        if (this.harness != null) {
            // The harness drives the camera itself; real mouse movement must never turn the player.
            return;
        }

        if (this.window.isFocused()) {
            if (!this.mouseGrabbed) {
                this.mouseGrabbed = true;
                this.mouseHandler.grab();
                this.setScreen(null);
                this.missTime = 10000;
                this.lastClickTick = this.ticks + 10000;
            }
        }
    }

    public void releaseMouse() {
        if (this.mouseGrabbed) {
            if (this.player != null) {
                this.player.releaseAllKeys();
            }

            this.mouseGrabbed = false;
            this.mouseHandler.release();
        }
    }

    /** Whether the game should behave as focused. Always true under the test harness, whose window may be hidden. */
    public boolean isWindowActive() {
        return this.harness != null || this.window.isFocused();
    }

    public void pauseGame() {
        if (this.screen == null) {
            this.setScreen(new PauseScreen());
        }
    }

    public void handleMouseDown(int button, boolean down) {
        if (!this.gameMode.instaBuild) {
            if (!down) {
                this.missTime = 0;
            }

            if (button != 0 || this.missTime <= 0) {
                if (down && this.hitResult != null && this.hitResult.type == HitResult.Type.TILE && button == 0) {
                    int x = this.hitResult.x;
                    int y = this.hitResult.y;
                    int z = this.hitResult.z;
                    this.gameMode.continueDestroyBlock(x, y, z, this.hitResult.f);
                    // The chip flies from where the blow lands, under the crosshair.
                    this.particleEngine.crack(x, y, z, this.hitResult.f, this.hitResult.pos);
                } else {
                    this.gameMode.stopDestroyBlock();
                }
            }
        }
    }

    public void handleMouseClick(int button) {
        if (button != 0 || this.missTime <= 0) {
            if (button == 0) {
                this.player.swing();
            }

            boolean mayUse = true;
            if (this.hitResult == null) {
                if (button == 0 && !(this.gameMode instanceof CreativeMode)) {
                    this.missTime = 10;
                }
            } else if (this.hitResult.type == HitResult.Type.ENTITY) {
                if (button == 0) {
                    this.gameMode.attack(this.player, this.hitResult.entity);
                }

                if (button == 1) {
                    this.gameMode.interact(this.player, this.hitResult.entity);
                }
            } else if (this.hitResult.type == HitResult.Type.TILE) {
                int x = this.hitResult.x;
                int y = this.hitResult.y;
                int z = this.hitResult.z;
                int face = this.hitResult.f;
                if (button == 0) {
                    this.gameMode.startDestroyBlock(x, y, z, this.hitResult.f);
                } else {
                    ItemInstance item = this.player.inventory.getSelected();
                    int oldCount = item != null ? item.count : 0;
                    if (this.gameMode.useItemOn(this.player, this.level, item, x, y, z, face)) {
                        mayUse = false;
                        this.player.swing();
                    }

                    if (item == null) {
                        return;
                    }

                    if (item.count == 0) {
                        this.player.inventory.items[this.player.inventory.selected] = null;
                    } else if (item.count != oldCount) {
                        this.gameRenderer.itemInHandRenderer.itemPlaced();
                    }
                }
            }

            if (mayUse && button == 1) {
                ItemInstance item = this.player.inventory.getSelected();
                if (item != null && this.gameMode.useItem(this.player, this.level, item)) {
                    this.gameRenderer.itemInHandRenderer.itemUsed();
                }
            }
        }
    }

    public void toggleFullScreen() {
        if (this.harness != null && this.harness.isOffscreen()) {
            return;
        }

        this.fullscreen = !this.fullscreen;
        this.window.setFullscreen(this.fullscreen);
        if (this.window.getFramebufferWidth() > 0 && this.window.getFramebufferHeight() > 0) {
            this.resize(this.window.getFramebufferWidth(), this.window.getFramebufferHeight());
        }
    }

    public void resize(int width, int height) {
        if (width <= 0) {
            width = 1;
        }

        if (height <= 0) {
            height = 1;
        }

        this.width = width;
        this.height = height;
        if (this.screen != null) {
            ScreenSizeCalculator ssc = new ScreenSizeCalculator(this.options, width, height);
            int width2 = ssc.getWidth();
            int height2 = ssc.getHeight();
            this.screen.init(this, width2, height2);
        }
    }

    private void handleGrabTexture() {
        if (this.hitResult != null) {
            int tile = this.level.getTile(this.hitResult.x, this.hitResult.y, this.hitResult.z);
            if (tile == Tile.grass.id) {
                tile = Tile.dirt.id;
            }

            if (tile == Tile.stoneSlab.id) {
                tile = Tile.stoneSlabHalf.id;
            }

            if (tile == Tile.unbreakable.id) {
                tile = Tile.rock.id;
            }

            this.player.inventory.grabTexture(tile, this.gameMode instanceof CreativeMode);
        }
    }

    private void checkSessionLater() {
        (new Thread() {
                public void run() {
                    try {
                        HttpURLConnection huc = (HttpURLConnection)new URL(
                                "https://login.minecraft.net/session?name=" + Minecraft.this.user.name + "&session=" + Minecraft.this.user.sessionId
                            )
                            .openConnection();
                        huc.connect();
                        if (huc.getResponseCode() == 400) {
                            Minecraft.unlicensedTime = System.currentTimeMillis();
                        }

                        huc.disconnect();
                    } catch (Exception e) {
                        e.printStackTrace();
                    }
                }
            })
            .start();
    }

    public void tick() {
        if (this.ticks == 6000 && this.harness == null) {
            this.checkSessionLater();
        }

        // Under the test harness the world can be held still: then nothing in it moves, down to clouds and water.
        boolean frozen = this.harness != null && this.harness.isWorldFrozen();

        this.stats.tick();
        this.gui.tick();
        this.gameRenderer.pick(1.0F);
        if (this.player != null) {
            ChunkSource parent = this.level.getChunkSource();
            if (parent instanceof ChunkCache) {
                ChunkCache chunkCache = (ChunkCache)parent;
                int xt = Mth.floor((int)this.player.x) >> 4;
                int zt = Mth.floor((int)this.player.z) >> 4;
                chunkCache.centerOn(xt, zt);
            }
        }

        if (!this.pause && this.level != null) {
            this.gameMode.tick();
        }

        this.textures.bindBlockAtlas();
        if (!this.pause && !frozen) {
            this.textures.tick();
        }

        if (this.screen == null && this.player != null) {
            if (this.player.health <= 0) {
                this.setScreen(null);
            } else if (this.player.isSleeping() && this.level != null && this.level.isOnline) {
                this.setScreen(new InBedScreen());
            }
        } else if (this.screen != null && this.screen instanceof InBedScreen && !this.player.isSleeping()) {
            this.setScreen(null);
        }

        if (this.screen != null) {
            this.missTime = 10000;
            this.lastClickTick = this.ticks + 10000;
        }

        if (this.screen != null) {
            this.screen.updateEvents();
            if (this.screen != null) {
                this.screen.particles.tick();
                this.screen.tick();
            }
        }

        if (this.screen == null || this.screen.passEvents) {
            while (Mouse.next()) {
                long passed = System.currentTimeMillis() - this.lastTickTime;
                if (passed <= 200L) {
                    int wheel = Mouse.getEventDWheel();
                    if (wheel != 0) {
                        this.player.inventory.swapPaint(wheel);
                        if (this.options.isFlying) {
                            if (wheel > 0) {
                                wheel = 1;
                            }

                            if (wheel < 0) {
                                wheel = -1;
                            }

                            this.options.flySpeed += wheel * 0.25F;
                        }
                    }

                    if (this.screen == null) {
                        if (!this.mouseGrabbed && Mouse.getEventButtonState()) {
                            this.grabMouse();
                        } else {
                            if (Mouse.getEventButton() == 0 && Mouse.getEventButtonState()) {
                                this.handleMouseClick(0);
                                this.lastClickTick = this.ticks;
                            }

                            if (Mouse.getEventButton() == 1 && Mouse.getEventButtonState()) {
                                this.handleMouseClick(1);
                                this.lastClickTick = this.ticks;
                            }

                            if (Mouse.getEventButton() == 2 && Mouse.getEventButtonState()) {
                                this.handleGrabTexture();
                            }
                        }
                    } else if (this.screen != null) {
                        this.screen.mouseEvent();
                    }
                }
            }

            if (this.missTime > 0) {
                this.missTime--;
            }

            while (Keyboard.next()) {
                this.player.setKey(Keyboard.getEventKey(), Keyboard.getEventKeyState());
                if (Keyboard.getEventKeyState()) {
                    if (Keyboard.getEventKey() == GLFW.GLFW_KEY_F11) {
                        this.toggleFullScreen();
                    } else {
                        if (this.screen != null) {
                            this.screen.keyboardEvent();
                        } else {
                            if (Keyboard.getEventKey() == GLFW.GLFW_KEY_ESCAPE) {
                                this.pauseGame();
                            }

                            if (Keyboard.getEventKey() == GLFW.GLFW_KEY_S && Keyboard.isKeyDown(GLFW.GLFW_KEY_F3)) {
                                this.reloadSound();
                            }

                            if (Keyboard.getEventKey() == GLFW.GLFW_KEY_F1) {
                                this.options.hideGui = !this.options.hideGui;
                            }

                            if (Keyboard.getEventKey() == GLFW.GLFW_KEY_F3) {
                                this.options.renderDebug = !this.options.renderDebug;
                            }

                            if (Keyboard.getEventKey() == GLFW.GLFW_KEY_F5) {
                                this.options.thirdPersonView = !this.options.thirdPersonView;
                            }

                            if (Keyboard.getEventKey() == GLFW.GLFW_KEY_F8) {
                                this.options.smoothCamera = !this.options.smoothCamera;
                            }

                            if (Keyboard.getEventKey() == this.options.keyInventory.key) {
                                this.setScreen(new InventoryScreen(this.player));
                            }

                            if (Keyboard.getEventKey() == this.options.keyEffects.key) {
                                this.setScreen(new EffectsScreen());
                            }

                            if (Keyboard.getEventKey() == this.options.keyDrop.key) {
                                this.player.drop();
                            }

                            if (this.isOnline() && Keyboard.getEventKey() == this.options.keyChat.key) {
                                this.setScreen(new ChatScreen());
                            }
                        }

                        for (int i = 0; i < 9; i++) {
                            if (Keyboard.getEventKey() == GLFW.GLFW_KEY_1 + i) {
                                this.player.inventory.selected = i;
                            }
                        }

                        if (Keyboard.getEventKey() == this.options.keyFog.key) {
                            this.options.toggle(Options.Option.RENDER_DISTANCE, !Keyboard.isShiftDown() ? 1 : -1);
                        }
                    }
                }
            }

            if (this.screen == null) {
                if (Mouse.isButtonDown(0) && this.ticks - this.lastClickTick >= this.timer.ticksPerSecond / 4.0F && this.mouseGrabbed) {
                    this.handleMouseClick(0);
                    this.lastClickTick = this.ticks;
                }

                if (Mouse.isButtonDown(1) && this.ticks - this.lastClickTick >= this.timer.ticksPerSecond / 4.0F && this.mouseGrabbed) {
                    this.handleMouseClick(1);
                    this.lastClickTick = this.ticks;
                }
            }

            if (this.harness == null || !this.harness.tickMining()) {
                this.handleMouseDown(0, this.screen == null && Mouse.isButtonDown(0) && this.mouseGrabbed);
            }
        }

        if (this.level != null) {
            if (this.player != null) {
                this.recheckPlayerIn++;
                if (this.recheckPlayerIn == 30) {
                    this.recheckPlayerIn = 0;
                    this.level.ensureAdded(this.player);
                }
            }

            this.level.difficulty = this.options.difficulty;
            if (this.level.isOnline) {
                this.level.difficulty = 3;
            }

            if (!this.pause) {
                this.gameRenderer.tick();
            }

            if (!this.pause && !frozen) {
                this.levelRenderer.tick();
            }

            if (!this.pause && !frozen) {
                if (this.level.lightningFlash > 0) {
                    this.level.lightningFlash--;
                }

                this.level.tickEntities();
            }

            if ((!this.pause || this.isOnline()) && !frozen) {
                if (this.harness != null && !this.harness.isMobSpawningEnabled()) {
                    this.level.setSpawnSettings(false, false);
                } else {
                    this.level.setSpawnSettings(this.options.difficulty > 0, true);
                }

                this.level.tick();
            }

            if (!this.pause && !frozen && this.level != null) {
                this.level.animateTick(Mth.floor(this.player.x), Mth.floor(this.player.y), Mth.floor(this.player.z));
            }

            if (!this.pause && !frozen) {
                this.particleEngine.tick();
            }
        }

        this.lastTickTime = System.currentTimeMillis();
        if (this.harness != null) {
            this.harness.onTick();
        }
    }

    private void reloadSound() {
        System.out.println("FORCING RELOAD!");
        this.soundEngine.destroy();
        this.soundEngine = new SoundEngine();
        this.soundEngine.init(this.options);
        this.bgLoader.forceReload();
    }

    public boolean isOnline() {
        return this.level != null && this.level.isOnline;
    }

    public void selectLevel(String levelId, String levelName, long seed) {
        this.selectLevel(levelId, levelName, seed, null);
    }

    /** Opens or creates a level; a non-null dimension overrides the one the level would otherwise get (and so its terrain generator). */
    public void selectLevel(String levelId, String levelName, long seed, Dimension dimension) {
        this.setLevel(null);
        System.gc();
        if (this.storageSource.requiresConversion(levelId)) {
            this.convertLevel(levelId, levelName);
        } else {
            LevelStorage levelStorage = this.storageSource.selectLevel(levelId, false);
            Level level = null;
            level = new Level(levelStorage, levelName, seed, dimension);
            if (level.isNew) {
                this.stats.award(Stats.createWorld, 1);
                this.stats.award(Stats.startGame, 1);
                this.setLevel(level, I18n.get("menu.generatingLevel"));
            } else {
                this.stats.award(Stats.loadWorld, 1);
                this.stats.award(Stats.startGame, 1);
                this.setLevel(level, I18n.get("menu.loadingLevel"));
            }
        }
    }

    public void toggleDimension() {
        System.out.println("Toggling dimension!!");
        if (this.player.dimension == -1) {
            this.player.dimension = 0;
        } else {
            this.player.dimension = -1;
        }

        this.level.removeEntity(this.player);
        this.player.removed = false;
        double x = this.player.x;
        double z = this.player.z;
        double scale = 8.0;
        if (this.player.dimension == -1) {
            x /= scale;
            z /= scale;
            this.player.moveTo(x, this.player.y, z, this.player.yRot, this.player.xRot);
            if (this.player.isAlive()) {
                this.level.tick(this.player, false);
            }

            Level level = null;
            level = new Level(this.level, Dimension.getNew(-1));
            this.setLevel(level, I18n.get("menu.enteringNether"), this.player);
        } else {
            x *= scale;
            z *= scale;
            this.player.moveTo(x, this.player.y, z, this.player.yRot, this.player.xRot);
            if (this.player.isAlive()) {
                this.level.tick(this.player, false);
            }

            Level level = null;
            level = new Level(this.level, this.harness != null ? this.harness.overworldDimension() : Dimension.getNew(0));
            this.setLevel(level, I18n.get("menu.leavingNether"), this.player);
        }

        this.player.level = this.level;
        if (this.player.isAlive()) {
            this.player.moveTo(x, this.player.y, z, this.player.yRot, this.player.xRot);
            this.level.tick(this.player, false);
            new PortalForcer().force(this.level, this.player);
        }
    }

    public void setLevel(Level level) {
        this.setLevel(level, "");
    }

    public void setLevel(Level level, String message) {
        this.setLevel(level, message, null);
    }

    public void setLevel(Level level, String message, Player player) {
        this.stats.beforeSave();
        this.stats.saveNow();
        this.cameraTargetPlayer = null;
        this.progressRenderer.progressStart(message);
        this.progressRenderer.progressStage("");
        this.soundEngine.playStreaming(null, 0.0F, 0.0F, 0.0F, 0.0F, 0.0F);
        if (this.level != null) {
            this.level.forceSave(this.progressRenderer);
        }

        this.level = level;
        if (level != null) {
            this.gameMode.initLevel(level);
            if (!this.isOnline()) {
                if (player == null) {
                    this.player = (LocalPlayer)level.findSubclassOf(LocalPlayer.class);
                }
            } else if (this.player != null) {
                this.player.resetPos();
                if (level != null) {
                    level.addEntity(this.player);
                }
            }

            if (!level.isOnline) {
                this.prepareLevel(message);
            }

            if (this.player == null) {
                this.player = (LocalPlayer)this.gameMode.createPlayer(level);
                this.player.resetPos();
                this.gameMode.initPlayer(this.player);
            }

            this.player.input = new KeyboardInput(this.options);
            if (this.levelRenderer != null) {
                this.levelRenderer.setLevel(level);
            }

            if (this.particleEngine != null) {
                this.particleEngine.setLevel(level);
            }

            this.gameMode.adjustPlayer(this.player);
            if (player != null) {
                level.clearLoadedPlayerData();
            }

            ChunkSource parent = level.getChunkSource();
            if (parent instanceof ChunkCache) {
                ChunkCache chunkCache = (ChunkCache)parent;
                int xt = Mth.floor((int)this.player.x) >> 4;
                int zt = Mth.floor((int)this.player.z) >> 4;
                chunkCache.centerOn(xt, zt);
            }

            level.loadPlayer(this.player);
            if (level.isNew) {
                level.forceSave(this.progressRenderer);
            }

            this.cameraTargetPlayer = this.player;
        } else {
            this.player = null;
        }

        System.gc();
        this.lastTickTime = 0L;
    }

    private void convertLevel(String levelId, String levelName) {
        this.progressRenderer.progressStart(I18n.get("menu.convertingLevel", this.storageSource.getName()));
        this.progressRenderer.progressStage(I18n.get("menu.convertingInfo"));
        this.storageSource.convertLevel(levelId, this.progressRenderer);
        this.selectLevel(levelId, levelName, 0L);
    }

    private void prepareLevel(String message) {
        this.progressRenderer.progressStart(message);
        this.progressRenderer.progressStage(I18n.get("menu.generatingTerrain"));
        short r = 128;
        int pp = 0;
        int max = r * 2 / 16 + 1;
        max *= max;
        ChunkSource parent = this.level.getChunkSource();
        Pos sharedSpawnPos = this.level.getSharedSpawnPos();
        if (this.player != null) {
            sharedSpawnPos.x = (int)this.player.x;
            sharedSpawnPos.z = (int)this.player.z;
        }

        if (parent instanceof ChunkCache) {
            ChunkCache chunkCache = (ChunkCache)parent;
            chunkCache.centerOn(sharedSpawnPos.x >> 4, sharedSpawnPos.z >> 4);
        }

        for (int i = -r; i <= r; i += 16) {
            for (int j = -r; j <= r; j += 16) {
                this.progressRenderer.progressStagePercentage(pp++ * 100 / max);
                this.level.getTile(sharedSpawnPos.x + i, 64, sharedSpawnPos.z + j);

                while (this.level.updateLights()) {
                }
            }
        }

        this.progressRenderer.progressStage(I18n.get("menu.simulating"));
        short maxTicks = 2000;
        this.level.prepare();
    }

    public void fileDownloaded(String name, File file) {
        int index = name.indexOf("/");
        String category = name.substring(0, index);
        name = name.substring(index + 1);
        if (category.equalsIgnoreCase("sound")) {
            this.soundEngine.add(name, file);
        } else if (category.equalsIgnoreCase("newsound")) {
            this.soundEngine.add(name, file);
        } else if (category.equalsIgnoreCase("streaming")) {
            this.soundEngine.addStreaming(name, file);
        } else if (category.equalsIgnoreCase("music")) {
            this.soundEngine.addMusic(name, file);
        } else if (category.equalsIgnoreCase("newmusic")) {
            this.soundEngine.addMusic(name, file);
        }
    }

    public String gatherStats1() {
        return this.levelRenderer.gatherStats1();
    }

    public String gatherStats2() {
        return this.levelRenderer.gatherStats2();
    }

    public String gatherStats4() {
        return this.level.gatherChunkSourceStats();
    }

    public String gatherStats3() {
        return "P: " + this.particleEngine.countParticles() + ". T: " + this.level.gatherStats();
    }

    public void respawnPlayer(boolean skipBed, int dimension) {
        if (!this.level.isOnline && !this.level.dimension.mayRespawn()) {
            this.toggleDimension();
        }

        Pos respawnPos = null;
        Pos pos = null;
        boolean hasBed = true;
        if (this.player != null && !skipBed) {
            respawnPos = this.player.getRespawnPosition();
            if (respawnPos != null) {
                pos = Player.getBedRespawnPosition(this.level, respawnPos);
                if (pos == null) {
                    this.player.displayClientMessage("tile.bed.notValid");
                }
            }
        }

        if (pos == null) {
            pos = this.level.getSharedSpawnPos();
            hasBed = false;
        }

        ChunkSource parent = this.level.getChunkSource();
        if (parent instanceof ChunkCache) {
            ChunkCache chunkCache = (ChunkCache)parent;
            chunkCache.centerOn(pos.x >> 4, pos.z >> 4);
        }

        this.level.validateSpawn();
        this.level.removeAllPendingEntityRemovals();
        int oldId = 0;
        if (this.player != null) {
            oldId = this.player.entityId;
            this.level.removeEntity(this.player);
        }

        this.cameraTargetPlayer = null;
        this.player = (LocalPlayer)this.gameMode.createPlayer(this.level);
        this.player.dimension = dimension;
        this.cameraTargetPlayer = this.player;
        this.player.resetPos();
        if (hasBed) {
            this.player.setRespawnPosition(respawnPos);
            this.player.moveTo(pos.x + 0.5F, pos.y + 0.1F, pos.z + 0.5F, 0.0F, 0.0F);
        }

        this.gameMode.initPlayer(this.player);
        this.level.loadPlayer(this.player);
        this.player.input = new KeyboardInput(this.options);
        this.player.entityId = oldId;
        this.player.prepareForTick();
        this.gameMode.adjustPlayer(this.player);
        this.prepareLevel(I18n.get("menu.respawning"));
        if (this.screen instanceof DeathScreen) {
            this.setScreen(null);
        }
    }

    /**
     * Runs the game on this thread until it quits, which must be the program's first thread for GLFW. The user name
     * and session come from the launcher; {@code ip} ("host:port"), when given, connects straight to a server.
     */
    public static void startAndConnectTo(String userName, String sessionId, String ip, int width, int height, boolean fullscreen) {
        final Minecraft minecraft = new Minecraft(width, height, fullscreen) {
            public void onCrash(CrashReport crashReport) {
                crashReport.e.printStackTrace();
                showCrashWindow(crashReport);
            }
        };
        minecraft.serverDomain = "www.minecraft.net";
        if (userName != null && sessionId != null) {
            minecraft.user = new User(userName, sessionId);
        } else {
            minecraft.user = new User("Player" + System.currentTimeMillis() % 1000L, "");
        }

        if (ip != null) {
            String[] parts = ip.split(":");
            minecraft.connectTo(parts[0], parts.length > 1 ? Integer.parseInt(parts[1]) : 25565);
        }

        Thread.currentThread().setName("Minecraft main thread");
        minecraft.run();
    }

    /** Shows a crash report in a window of its own, the game's window being gone; closing it ends the program. */
    private static void showCrashWindow(CrashReport crashReport) {
        if (GraphicsEnvironment.isHeadless()) {
            return;
        }

        Frame frame = new Frame("Minecraft");
        frame.setLayout(new BorderLayout());
        frame.add(new CrashInfoPanel(crashReport), "Center");
        frame.setSize(854, 480);
        frame.setLocationRelativeTo(null);
        frame.addWindowListener(new WindowAdapter() {
            public void windowClosing(WindowEvent windowEvent) {
                System.exit(0);
            }
        });
        frame.setVisible(true);
    }

    public ClientConnection getConnection() {
        return this.player instanceof MultiplayerLocalPlayer ? ((MultiplayerLocalPlayer)this.player).connection : null;
    }

    /**
     * Starts the game. Arguments: an optional user name and session id first, as b1.7.3 took them, then any of
     * {@code --username <name>}, {@code --session <id>}, {@code --gameDir <folder>}, {@code --server <host[:port]>},
     * {@code --width <pixels>}, {@code --height <pixels>} and {@code --fullscreen}. Options a launcher passes that the
     * game has no use for, such as {@code --assetsDir}, are ignored with their values.
     */
    public static void main(String[] args) {
        String name = "Player" + System.currentTimeMillis() % 1000L;
        String sessionId = "-";
        String server = null;
        int width = 854;
        int height = 480;
        boolean fullscreen = false;
        int positional = 0;
        for (int i = 0; i < args.length; i++) {
            String arg = args[i];
            String value = i + 1 < args.length ? args[i + 1] : null;
            if (arg.equals("--fullscreen")) {
                fullscreen = true;
            } else if (arg.startsWith("--")) {
                if (value == null) {
                    break;
                }

                i++;
                if (arg.equals("--username")) {
                    name = value;
                } else if (arg.equals("--session") || arg.equals("--accessToken")) {
                    sessionId = value;
                } else if (arg.equals("--gameDir")) {
                    setWorkingDirectory(new File(value));
                } else if (arg.equals("--server")) {
                    server = value;
                } else if (arg.equals("--width")) {
                    width = Math.max(1, Integer.parseInt(value));
                } else if (arg.equals("--height")) {
                    height = Math.max(1, Integer.parseInt(value));
                }
            } else if (positional == 0) {
                name = arg;
                positional++;
            } else if (positional == 1) {
                sessionId = arg;
                positional++;
            }
        }

        startAndConnectTo(name, sessionId, server, width, height, fullscreen);
    }

    public static boolean isGuiVisible() {
        return instance == null || !instance.options.hideGui;
    }

    public static boolean isFancyGraphics() {
        return instance != null && instance.options.fancyGraphics;
    }

    public static boolean useAmbientOcclusion() {
        return instance != null && instance.options.ambientOcclusion;
    }

    public static boolean isRenderDebug() {
        return instance != null && instance.options.renderDebug;
    }

    public boolean runChatCommand(String message) {
        if (message.startsWith("/")) {
        }

        return false;
    }

    private enum OS {
        linux,
        solaris,
        windows,
        macos,
        unknown;
    }
}
