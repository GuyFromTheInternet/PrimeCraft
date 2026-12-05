package net.minecraft.client.harness;

import java.awt.image.BufferedImage;
import java.io.File;
import java.io.IOException;
import java.util.ArrayList;
import java.util.HashMap;
import java.util.Iterator;
import java.util.LinkedHashMap;
import java.util.List;
import java.util.Locale;
import java.util.Map;
import java.util.concurrent.CountDownLatch;
import java.util.concurrent.LinkedBlockingQueue;
import java.util.concurrent.TimeUnit;
import net.minecraft.client.Minecraft;
import net.minecraft.client.Options;
import net.minecraft.client.gamemode.SurvivalMode;
import net.minecraft.client.player.LocalPlayer;
import net.minecraft.client.title.TitleScreen;
import net.minecraft.world.entity.Entity;
import net.minecraft.world.entity.EntityIO;
import net.minecraft.world.entity.Mob;
import net.minecraft.world.level.Level;
import net.minecraft.world.level.dimension.Dimension;
import net.minecraft.world.level.dimension.FlatDimension;
import net.minecraft.world.level.storage.LevelData;
import net.minecraft.world.level.storage.LevelStorageSource;
import net.minecraft.world.phys.HitResult;
import net.minecraft.world.phys.Vec3;
import org.lwjgl.opengl.GL11C;
import util.Mth;

/**
 * Drives the game for automated testing. The game calls the hooks below from its main loop; commands arrive from
 * scripts and the socket on other threads and run here, on the game thread, one at a time between frames.
 */
public final class TestHarness {
    /** The seed the animated textures' randoms start from, whenever the harness starts them over. */
    private static final long ANIMATION_SEED = 0L;
    public final Minecraft mc;
    public final HarnessConfig config;
    public final CommandRegistry commands = new CommandRegistry();
    private final LinkedBlockingQueue<Request> queue = new LinkedBlockingQueue<>();
    private Request current;
    private HarnessCommand.Pending pending;
    private RenderTarget renderTarget;
    private HarnessServer server;
    private final Map<String, String> variables = new HashMap<>();
    /** Frames rendered and game ticks run since startup. */
    public long frames;
    public long ticks;
    boolean worldFrozen;
    int stepTicks;
    boolean mobSpawning;
    /** While set (the default), the sky and daylight hold at frozenDayTime; the world clock runs on regardless. */
    boolean timeFrozen = true;
    long frozenDayTime = 6000L;
    boolean toasts;
    private final int[] origin = new int[3];
    /** How the current world's overworld is generated, so coming back from the Nether keeps it. */
    private boolean worldFlat;
    private String worldLayers;
    private HarnessCamera camera;
    private boolean cameraDetached;
    /** When set, the GUI sees the mouse at (mouseX, mouseY) in GUI coordinates instead of the real pointer. */
    public boolean mouseOverride;
    /** When set, no clouds are drawn, so they cannot hide anything built up through their height. */
    public boolean cloudsHidden;
    public int mouseX;
    public int mouseY;
    private final Map<Entity, Pose> pinned = new LinkedHashMap<>();
    BufferedImage lastImage;
    File lastImageFile;
    /** Screenshots taken, for naming unnamed ones. */
    int screenshots;
    /** The options as the harness set them up at startup, for 'reset'. */
    private Map<String, String> startupOptions;
    private volatile int exitCode = 0;
    private volatile boolean aborted;
    private long lastFrameEnd = System.nanoTime();

    static final class Request {
        final String line;
        final Reply reply;
        final CountDownLatch done = new CountDownLatch(1);

        Request(String line, Reply reply) {
            this.line = line;
            this.reply = reply;
        }
    }

    /** Where a pinned entity is held. */
    private static final class Pose {
        final double x;
        final double y;
        final double z;
        final float yRot;
        final float xRot;
        final float bodyRot;

        Pose(Entity e) {
            this.x = e.x;
            this.y = e.y;
            this.z = e.z;
            this.yRot = e.yRot;
            this.xRot = e.xRot;
            this.bodyRot = e instanceof Mob ? ((Mob)e).yBodyRot : e.yRot;
        }
    }

    public TestHarness(Minecraft mc, HarnessConfig config) {
        this.mc = mc;
        this.config = config;
        MetaCommands.register(this.commands);
        WorldCommands.register(this.commands);
        BlockCommands.register(this.commands);
        EntityCommands.register(this.commands);
        PlayerCommands.register(this.commands);
        CameraCommands.register(this.commands);
        SkyCommands.register(this.commands);
        ParticleCommands.register(this.commands);
        GuiCommands.register(this.commands);
        CaptureCommands.register(this.commands);
        AssertCommands.register(this.commands);
        BenchCommands.register(this.commands);
        SelfTestCommands.register(this.commands);
    }

    // ---------------------------------------------------------------- hooks called by Minecraft

    /** Right after the OpenGL context exists: switch rendering to the offscreen target. */
    public void onDisplayCreated() {
        if (!this.config.visible) {
            this.renderTarget = new RenderTarget();
            this.renderTarget.resize(this.mc.width, this.mc.height);
            this.renderTarget.bind();
        }
    }

    /** At the end of game start-up, in place of opening the title screen. */
    public void onStartup() {
        Options options = this.mc.options;
        options.music = 0.0F;
        options.sound = 0.0F;
        options.fpsLimit = 0;
        // Frames are shown as soon as they are drawn, not at the screen's refresh: benches time the game, not the screen.
        options.vsync = false;
        // Normal difficulty: peaceful would delete every hostile mob the moment it is spawned.
        options.difficulty = 2;
        // Pictures are taken in the game's own look: the default brightness, with bloom.
        options.gamma = 0.0F;
        options.bloom = true;
        options.save();
        this.mc.soundEngine.updateOptions();
        this.startupOptions = CameraCommands.optionValues(options);
        if (this.config.port > 0) {
            try {
                this.server = new HarnessServer(this, this.config.port);
                this.server.start();
            } catch (IOException e) {
                throw new RuntimeException("Cannot listen on 127.0.0.1:" + this.config.port + " (is another harness running?)", e);
            }
        }

        if (this.config.createWorld) {
            this.createWorld(this.config.worldName, this.config.seed, this.config.flat, this.config.flatLayers, !this.config.keepWorld);
        } else {
            this.mc.setScreen(new TitleScreen());
        }

        System.out.println(
            "[harness] ready: "
                + (this.renderTarget != null ? "offscreen " : "window ")
                + this.mc.width
                + "x"
                + this.mc.height
                + (this.server != null ? ", listening on 127.0.0.1:" + this.config.port : "")
                + ", screenshots in "
                + this.config.outDir
        );
        if (!this.config.scripts.isEmpty()) {
            new ScriptRunner(this).start();
        }
    }

    /** At the start of every frame, before ticks and rendering. */
    public void beginFrame() {
        if (this.renderTarget != null) {
            if (this.renderTarget.width != this.mc.width || this.renderTarget.height != this.mc.height) {
                this.renderTarget.resize(this.mc.width, this.mc.height);
            }

            this.renderTarget.bind();
        }

        if (this.cameraDetached) {
            this.attachCamera();
        }

        this.applyDayTime();
    }

    /** At the end of every game tick. */
    public void onTick() {
        this.ticks++;
        Level level = this.mc.level;
        if (level != null) {
            this.applyDayTime();
            if (this.worldFrozen && this.stepTicks > 0) {
                this.stepTicks--;
            }

            this.applyPins();
        }
    }

    /** After every frame has been drawn: run commands, then idle until the next frame is due. */
    public void endFrame() {
        this.frames++;
        this.runCommands();
        boolean busy = !this.queue.isEmpty() || this.current != null && this.pending != null && this.pending.busy();
        long now = System.nanoTime();
        if (!busy) {
            long sleepNanos = this.lastFrameEnd + 1000000000L / this.config.idleFps - now;
            if (sleepNanos > 0L) {
                try {
                    Thread.sleep(sleepNanos / 1000000L, (int)(sleepNanos % 1000000L));
                } catch (InterruptedException e) {
                    Thread.currentThread().interrupt();
                }
            }
        }

        this.lastFrameEnd = System.nanoTime();
    }

    /** Whether the game should skip world, entity and particle ticks this tick. */
    public boolean isWorldFrozen() {
        return this.worldFrozen && this.stepTicks <= 0;
    }

    public boolean isMobSpawningEnabled() {
        return this.mobSpawning;
    }

    public boolean showToasts() {
        return this.toasts;
    }

    /** Whether the game should draw offscreen, its window kept hidden; known before the window exists. */
    public boolean wantsOffscreen() {
        return !this.config.visible;
    }

    /** Whether the game draws into the offscreen target rather than a window. */
    public boolean isOffscreen() {
        return this.renderTarget != null;
    }

    public int getExitCode() {
        return this.exitCode;
    }

    /** As the game shuts down: give socket clients a moment to receive their last replies. */
    public void onShutdown() {
        if (this.server != null) {
            this.server.close(1000L);
        }
    }

    // ---------------------------------------------------------------- command queue

    /** Runs a command line on the game thread and waits for it to finish. Call from any other thread. */
    public Reply submit(String line, Reply.Sink sink) throws InterruptedException {
        Request request = new Request(line, new Reply(sink));
        if (this.aborted) {
            request.reply.error("the harness has stopped");
            return request.reply;
        }

        this.queue.add(request);
        while (!request.done.await(250L, TimeUnit.MILLISECONDS)) {
            if (this.aborted) {
                request.reply.error("the harness has stopped");
                break;
            }
        }

        return request.reply;
    }

    /** Fails everything queued or running, for when the game dies. */
    public void abort(String reason) {
        this.aborted = true;
        Request r;
        while ((r = this.queue.poll()) != null) {
            r.reply.error(reason);
            r.done.countDown();
        }

        Request running = this.current;
        if (running != null) {
            running.reply.error(reason);
            running.done.countDown();
        }
    }

    private void runCommands() {
        long deadline = System.nanoTime() + 30000000L;
        boolean polled = false;
        while (!this.aborted) {
            if (this.current != null && this.pending != null) {
                if (polled) {
                    return;
                }

                polled = true;
                boolean done;
                try {
                    done = this.pending.poll(this, this.current.reply);
                } catch (Throwable t) {
                    reportThrowable(this.current.reply, t);
                    done = true;
                }

                if (!done) {
                    return;
                }

                this.complete();
            }

            if (System.nanoTime() > deadline) {
                return;
            }

            Request next = this.queue.poll();
            if (next == null) {
                return;
            }

            this.current = next;
            this.pending = null;
            try {
                this.pending = this.commands.execute(this, next.line, next.reply);
            } catch (Throwable t) {
                reportThrowable(next.reply, t);
                this.pending = null;
            }

            if (this.pending == null) {
                this.complete();
            } else {
                // A command that has to wait gets its first poll after the next frame, so it sees its own effects drawn.
                return;
            }
        }
    }

    private void complete() {
        Request r = this.current;
        this.current = null;
        this.pending = null;
        if (r.reply.getStatus() != Reply.Status.OK) {
            System.out.println("[harness] " + r.line + " -> " + r.reply.terminator().substring(4));
        }

        r.done.countDown();
    }

    static void reportThrowable(Reply reply, Throwable t) {
        if (t instanceof HarnessException) {
            reply.error(t.getMessage());
        } else {
            System.out.println("[harness] command threw:");
            t.printStackTrace(System.out);
            reply.error(t.toString());
        }
    }

    void setExitCode(int code) {
        this.exitCode = code;
    }

    // ---------------------------------------------------------------- world

    /** Opens a world, by default deleting any previous one of that name so every run starts the same. */
    public void createWorld(String name, long seed, boolean flat, String layers, boolean fresh) {
        if (!name.matches("[A-Za-z0-9_\\-]+")) {
            throw new HarnessException("World names may only use letters, digits, - and _");
        }

        this.pinned.clear();
        this.cameraToPlayer();
        if (this.mc.level != null) {
            this.mc.setLevel(null);
        }

        // Close the open region files first (Windows will not delete open files), as the world list does.
        LevelStorageSource source = this.mc.getLevelSource();
        source.clearAll();
        File dir = new File(new File(this.config.gameDir, "saves"), name);
        if (fresh && dir.exists()) {
            source.deleteLevel(name);
            if (dir.exists()) {
                // With no world loaded this shows the title screen rather than nothing at all.
                this.mc.setScreen(null);
                throw new HarnessException("Cannot delete the old world in " + dir + "; is something else using its files?");
            }
        }

        this.mc.gameMode = new SurvivalMode(this.mc);
        this.worldFlat = flat;
        this.worldLayers = layers;
        this.mc.selectLevel(name, name, seed, flat ? new FlatDimension(layers) : null);
        this.mc.setScreen(null);
        // Clouds drift with the renderer's own tick count; starting it over makes every fresh world look the same.
        this.mc.levelRenderer.resetCloudDrift();
        Level level = this.level();
        if (level.isNew || fresh) {
            level.setTime(6000L);
            // The game drops a new player in from a block up; stand it on the ground so the origin is ground level.
            LocalPlayer player = this.player();
            int ground = level.getTopSolidBlock(Mth.floor(player.x), Mth.floor(player.z));
            teleport(player, player.x, ground, player.z, player.yRot, 0.0F);
            player.onGround = true;
        }

        // Hold the sky where this world's clock is now: noon for a new world.
        this.frozenDayTime = level.getTime();
        setWeather(level, false, false);
        this.applyDayTime();
        this.setOriginToPlayer();
        // A free camera not in use keeps the world it was made in (see cameraToPlayer): let go of it with that world.
        if (!this.cameraDetached) {
            this.camera = null;
        }
        this.variables.put("world", name);
        // The animated textures start over too, like the clouds, now that the clock and the compass have the time and
        // the place to point at.
        this.restartAnimations();
    }

    /**
     * Starts the animated textures over from the same frame (Textures.resetAnimations), so that what a frozen world shows
     * does not depend on how many ticks went by before it froze.
     */
    void restartAnimations() {
        this.mc.textures.resetAnimations(ANIMATION_SEED);
    }

    /**
     * Puts everything back as the harness started: a fresh world (or the title screen under --no-world), the camera on
     * the player, the startup view, render size and options, nothing frozen, pinned, held or being dug, the real mouse,
     * an empty chat, and no variables but the built-in ones. Suites begin with this so they do not depend on each other.
     */
    public void reset() {
        this.stopMining();
        if (this.mc.player != null) {
            this.mc.player.releaseAllKeys();
        }

        this.mouseOverride = false;
        this.cloudsHidden = false;
        this.mc.gameRenderer.atmosphere.clearForced();
        this.worldFrozen = false;
        this.stepTicks = 0;
        this.timeFrozen = true;
        this.mobSpawning = false;
        this.toasts = false;
        this.mc.gameRenderer.fovOverride = 0.0F;
        Options options = this.mc.options;
        options.hideGui = false;
        options.thirdPersonView = false;
        options.renderDebug = false;
        CameraCommands.restoreOptions(this, this.startupOptions);
        if (this.mc.width != this.config.width || this.mc.height != this.config.height) {
            this.setResolution(this.config.width, this.config.height);
        }

        this.mc.gui.clearMessages();
        this.variables.clear();
        this.lastImage = null;
        this.lastImageFile = null;
        if (this.config.createWorld) {
            this.createWorld(this.config.worldName, this.config.seed, this.config.flat, this.config.flatLayers, true);
        } else {
            this.pinned.clear();
            this.cameraToPlayer();
            if (this.mc.level != null) {
                this.mc.setLevel(null);
            }

            this.mc.setScreen(new TitleScreen());
        }
    }

    /** The time of day being shown: the held one while time is frozen, otherwise the world clock. */
    public long getDayTime() {
        return this.timeFrozen ? this.frozenDayTime : this.level().getTime();
    }

    /** Puts the held time of day (or none) on the current level, re-lighting the view when that changes it. */
    void applyDayTime() {
        Level level = this.mc.level;
        if (level != null) {
            long fixed = this.timeFrozen ? this.frozenDayTime : -1L;
            if (level.fixedDayTime != fixed) {
                level.fixedDayTime = fixed;
                level.updateSkyDarken();
            }
        }
    }

    /** The dimension to build when the player returns to the overworld. */
    public Dimension overworldDimension() {
        return this.worldFlat ? new FlatDimension(this.worldLayers) : Dimension.getNew(0);
    }

    public boolean isWorldFlat() {
        return this.worldFlat;
    }

    static void setWeather(Level level, boolean rain, boolean thunder) {
        LevelData data = level.getLevelData();
        data.setRaining(rain);
        data.setThundering(thunder);
        // Long enough that the weather never changes on its own during a run.
        data.setRainTime(1000000000);
        data.setThunderTime(1000000000);
        level.setRainLevel(rain ? 1.0F : 0.0F);
        level.setThunderLevel(thunder ? 1.0F : 0.0F);
        level.updateSkyDarken();
    }

    public Level level() {
        if (this.mc.level == null) {
            throw new HarnessException("No world is loaded; use 'world new'");
        }

        return this.mc.level;
    }

    public LocalPlayer player() {
        this.level();
        if (this.mc.player == null) {
            throw new HarnessException("There is no player");
        }

        return this.mc.player;
    }

    public int[] getOrigin() {
        return this.origin;
    }

    public void setOrigin(int x, int y, int z) {
        this.origin[0] = x;
        this.origin[1] = y;
        this.origin[2] = z;
    }

    /** Sets the origin to the block the player's feet are in. */
    public void setOriginToPlayer() {
        if (this.mc.player != null) {
            int[] feet = feetBlock(this.mc.player);
            this.setOrigin(feet[0], feet[1], feet[2]);
        }
    }

    static int[] feetBlock(Entity e) {
        return new int[]{Mth.floor(e.x), Mth.floor(e.bb.y0 + 0.001), Mth.floor(e.z)};
    }

    public String getVariable(String name) {
        switch (name) {
            case "px":
            case "py":
            case "pz":
                if (this.mc.player == null) {
                    return null;
                }

                return Integer.toString(feetBlock(this.mc.player)["xyz".indexOf(name.charAt(1))]);
            case "ox":
                return Integer.toString(this.origin[0]);
            case "oy":
                return Integer.toString(this.origin[1]);
            case "oz":
                return Integer.toString(this.origin[2]);
            default:
                return this.variables.get(name);
        }
    }

    public void setVariable(String name, String value) {
        this.variables.put(name, value);
    }

    public Map<String, String> variables() {
        return this.variables;
    }

    // ---------------------------------------------------------------- entities

    /**
     * Finds an entity from a reference: its numeric id, @player, @camera, or @target (the entity under the
     * crosshair). Variables are already substituted, so $last works too.
     */
    public Entity entity(String ref) {
        Level level = this.level();
        String r = ref.toLowerCase(Locale.ROOT);
        if (r.equals("@player") || r.equals("player")) {
            return this.player();
        }

        if (r.equals("@camera")) {
            if (!this.cameraDetached) {
                throw new HarnessException("The camera is the player's own view; use 'camera set' first");
            }

            return this.camera;
        }

        if (r.equals("@target")) {
            HitResult hit = this.mc.hitResult;
            if (hit == null || hit.type != HitResult.Type.ENTITY) {
                throw new HarnessException("The crosshair is not on an entity");
            }

            return hit.entity;
        }

        int id;
        try {
            id = Integer.parseInt(r.startsWith("#") ? r.substring(1) : r);
        } catch (NumberFormatException e) {
            throw new HarnessException("Bad entity reference '" + ref + "': use an id, $variable, @player, @camera or @target");
        }

        for (Entity e : allEntities(level)) {
            if (e.entityId == id) {
                return e;
            }
        }

        throw new HarnessException("No entity #" + id + " in this world");
    }

    static List<Entity> allEntities(Level level) {
        List<Entity> all = new ArrayList<>(level.entities);
        for (Entity e : level.levelEntities) {
            if (!all.contains(e)) {
                all.add(e);
            }
        }

        return all;
    }

    static String typeName(Entity e) {
        if (e instanceof LocalPlayer) {
            return "LocalPlayer";
        }

        String id = EntityIO.getEncodeId(e);
        return id != null ? id : e.getClass().getSimpleName();
    }

    static String describe(Entity e) {
        StringBuilder sb = new StringBuilder();
        sb.append('#').append(e.entityId).append(' ').append(typeName(e));
        int[] feet = feetBlock(e);
        sb.append(String.format(Locale.ROOT, " at %.2f %.2f %.2f (block %d %d %d) yaw %.1f pitch %.1f", e.x, e.bb.y0, e.z, feet[0], feet[1], feet[2], e.yRot, e.xRot));
        if (e instanceof Mob) {
            sb.append(" health ").append(((Mob)e).health);
        }

        if (e.removed) {
            sb.append(" REMOVED");
        }

        return sb.toString();
    }

    /** Holds an entity where it is now: position, facing and no motion, re-applied after every tick. */
    public void pin(Entity e) {
        this.pinned.put(e, new Pose(e));
    }

    public boolean unpin(Entity e) {
        return this.pinned.remove(e) != null;
    }

    public boolean isPinned(Entity e) {
        return this.pinned.containsKey(e);
    }

    /** After moving a pinned entity on purpose, keeps it at the new place. */
    public void repin(Entity e) {
        if (this.pinned.containsKey(e)) {
            this.pinned.put(e, new Pose(e));
        }
    }

    public void unpinAll() {
        this.pinned.clear();
    }

    private void applyPins() {
        Iterator<Map.Entry<Entity, Pose>> it = this.pinned.entrySet().iterator();
        while (it.hasNext()) {
            Map.Entry<Entity, Pose> entry = it.next();
            Entity e = entry.getKey();
            if (e.removed || e.level != this.mc.level) {
                it.remove();
                continue;
            }

            Pose p = entry.getValue();
            e.xo = e.xOld = e.x = p.x;
            e.yo = e.yOld = e.y = p.y;
            e.zo = e.zOld = e.z = p.z;
            e.setPos(p.x, p.y, p.z);
            e.yRotO = e.yRot = p.yRot;
            e.xRotO = e.xRot = p.xRot;
            e.xd = e.yd = e.zd = 0.0;
            e.resetFallDistance();
            if (e instanceof Mob) {
                Mob m = (Mob)e;
                m.yBodyRotO = m.yBodyRot = p.bodyRot;
                m.walkAnimSpeedO = m.walkAnimSpeed = 0.0F;
            }
        }
    }

    /** Puts an entity at a feet position and facing, with no interpolation from where it was. */
    static void teleport(Entity e, double x, double feetY, double z, float yaw, float pitch) {
        e.moveTo(x, feetY, z, yaw, pitch);
        e.yRotO = yaw;
        e.xRotO = pitch;
        e.xd = e.yd = e.zd = 0.0;
        e.resetFallDistance();
        if (e instanceof Mob) {
            Mob m = (Mob)e;
            m.yBodyRotO = m.yBodyRot = yaw;
        }
    }

    // ---------------------------------------------------------------- mining

    private int[] mining;
    private int miningTicks;
    /** Ticks left to dig before holding still, or -1 to dig until the block breaks. */
    private int miningLeft = -1;

    /**
     * Digs a block as if the attack button were held on it: until it breaks, or for a number of ticks after which the
     * dig is held (the crack stays) until mining is resumed or stopped. Resuming on the same block keeps its progress.
     */
    public void startMining(int x, int y, int z, int face, int forTicks) {
        boolean same = this.mining != null && this.mining[0] == x && this.mining[1] == y && this.mining[2] == z;
        this.mining = new int[]{x, y, z, face};
        this.miningLeft = forTicks;
        if (!same) {
            this.miningTicks = 0;
            this.mc.player.swing();
            this.mc.gameMode.startDestroyBlock(x, y, z, face);
        }
    }

    public boolean isMining() {
        return this.mining != null;
    }

    /** The block being dug, as a hit on the face it is dug from (the game draws its crack there), or null. */
    public HitResult getMiningTarget() {
        int[] m = this.mining;
        return m == null ? null : new HitResult(m[0], m[1], m[2], m[3], Vec3.newTemp(m[0] + 0.5, m[1] + 0.5, m[2] + 0.5));
    }

    /** Whether a timed dig has used up its ticks and is holding its progress. */
    public boolean isMiningHeld() {
        return this.mining != null && this.miningLeft == 0;
    }

    public void stopMining() {
        if (this.mining != null) {
            this.mining = null;
            this.mc.gameMode.stopDestroyBlock();
        }
    }

    /** Called by the game each tick in place of reading the attack button; true while the harness is digging. */
    public boolean tickMining() {
        if (this.mining == null) {
            return false;
        }

        if (this.mc.level == null || this.mc.player == null || this.mc.screen != null) {
            this.stopMining();
            return false;
        }

        int[] m = this.mining;
        if (this.mc.level.getTile(m[0], m[1], m[2]) == 0) {
            this.stopMining();
            return true;
        }

        if (this.miningLeft == 0) {
            return true;
        }

        this.mc.gameMode.continueDestroyBlock(m[0], m[1], m[2], m[3]);
        this.mc.particleEngine.crack(m[0], m[1], m[2], m[3]);
        if (++this.miningTicks % 5 == 0) {
            this.mc.player.swing();
        }

        if (this.miningLeft > 0) {
            this.miningLeft--;
        }

        return true;
    }

    // ---------------------------------------------------------------- camera

    public boolean isCameraDetached() {
        return this.cameraDetached;
    }

    public HarnessCamera getCamera() {
        return this.camera;
    }

    /** Detaches the view from the player: the eye goes to (x, y, z) looking along yaw and pitch. */
    public void placeCamera(double x, double eyeY, double z, float yaw, float pitch) {
        Level level = this.level();
        if (this.camera == null || this.camera.level != level) {
            this.camera = new HarnessCamera(level);
        }

        this.camera.place(x, eyeY, z, yaw, pitch);
        this.cameraDetached = true;
        this.attachCamera();
    }

    private void attachCamera() {
        if (this.mc.level == null || this.camera == null) {
            return;
        }

        if (this.camera.level != this.mc.level) {
            this.camera.setLevel(this.mc.level);
        }

        this.mc.cameraTargetPlayer = this.camera;
    }

    /**
     * Back to looking through the player's eyes. The free camera is let go: an entity keeps the world it was made in,
     * and one kept here would keep that world, every chunk of it, after the next one replaced it.
     */
    public void cameraToPlayer() {
        this.cameraDetached = false;
        this.camera = null;
        if (this.mc.player != null) {
            this.mc.cameraTargetPlayer = this.mc.player;
        }
    }

    /** Yaw and pitch, in the game's convention, to look from one point at another. */
    static float[] lookAngles(double fx, double fy, double fz, double tx, double ty, double tz) {
        double dx = tx - fx;
        double dy = ty - fy;
        double dz = tz - fz;
        float yaw = (float)(-Math.toDegrees(Math.atan2(dx, dz)));
        float pitch = (float)(-Math.toDegrees(Math.atan2(dy, Math.sqrt(dx * dx + dz * dz))));
        return new float[]{yaw, pitch};
    }

    // ---------------------------------------------------------------- rendering and capture

    /** Changes the render size; in a visible window, resizes the window to match. */
    public void setResolution(final int width, final int height) {
        if (width < 16 || height < 16 || width > 8192 || height > 8192) {
            throw new HarnessException("Resolution must be between 16 and 8192 on each side");
        }

        if (this.renderTarget != null) {
            this.mc.resize(width, height);
            this.renderTarget.resize(width, height);
            this.renderTarget.bind();
        } else {
            // The game picks up the window's new size at the end of the frame.
            this.mc.window.setFramebufferSize(width, height);
        }
    }

    /** Reads the frame that was just drawn. Only valid at the end of a frame, which is when commands run. */
    /** The frame just drawn, without making it the last image (@last). */
    public BufferedImage peekFrame() {
        if (this.renderTarget == null) {
            GL11C.glReadBuffer(GL11C.GL_BACK);
        }

        return Images.readFrame(this.mc.width, this.mc.height);
    }

    public BufferedImage readFrame() {
        if (this.renderTarget == null) {
            GL11C.glReadBuffer(GL11C.GL_BACK);
        }

        BufferedImage image = Images.readFrame(this.mc.width, this.mc.height);
        this.lastImage = image;
        return image;
    }

    /** A file for output, under the output directory; refuses names that would leave it. */
    public File outputFile(String name, String extension) {
        String clean = name.replace('\\', '/');
        if (clean.isEmpty() || clean.startsWith("/") || clean.contains("..") || clean.contains(":") || !clean.matches("[A-Za-z0-9_./\\-]+")) {
            throw new HarnessException("Output names may use letters, digits, '_', '-', '.' and '/' only, and stay inside the output folder: " + name);
        }

        if (!clean.toLowerCase(Locale.ROOT).endsWith(extension)) {
            clean = clean + extension;
        }

        return new File(this.config.outDir, clean);
    }

    /** A file to read: absolute, or relative to the output directory. */
    public File inputFile(String name) {
        File f = new File(name);
        if (!f.isAbsolute()) {
            f = new File(this.config.outDir, name);
            if (!f.exists() && !name.toLowerCase(Locale.ROOT).endsWith(".png")) {
                f = new File(this.config.outDir, name + ".png");
            }
        }

        return f;
    }

    static String f2(double d) {
        return String.format(Locale.ROOT, "%.2f", d);
    }
}
