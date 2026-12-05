package net.minecraft.client.renderer.gpu;

import java.util.Arrays;
import org.lwjgl.opengl.GL46C;

/**
 * Where each frame's time goes, on the game thread and on the graphics card: for the test harness's benchmarks and the
 * debug screen.
 *
 * <p>A frame is cut into sections, the named phases below, each begun and ended on the game thread. Every section is
 * timed by {@link System#nanoTime()} and, while GPU timing is on, by a timestamp query on the graphics card at each end;
 * those are read back a few frames later, once the card has got that far, so reading them never stalls the frame. A
 * section may be entered more than once a frame (the two eyes of 3D anaglyph): its times add up. Sections must not
 * overlap: each one is ended before the next begins.
 *
 * <p>Alongside the times it counts what the frame did: draw calls and the vertices they drew, chunk sections built and
 * the time that took, and bytes sent to the graphics card.
 *
 * <p>While off it costs one test of a boolean per call. Everything here runs on the game thread, which owns the
 * context, except {@link #chunkBuilt}, which any thread may call.
 */
public final class FrameProfiler {
    public static final int TICK = 0;
    public static final int LIGHT_ENGINE = 1;
    public static final int PREPARE = 2;
    public static final int LIGHT_VOLUME = 3;
    public static final int SHADOW = 4;
    public static final int SKY = 5;
    public static final int CULL = 6;
    public static final int CHUNK_UPDATE = 7;
    public static final int TERRAIN = 8;
    public static final int ENTITIES = 9;
    public static final int PARTICLES = 10;
    public static final int TRANSLUCENT = 11;
    public static final int OVERLAY = 12;
    public static final int WEATHER = 13;
    public static final int CLOUDS = 14;
    public static final int HAND = 15;
    public static final int POST = 16;
    public static final int GUI = 17;
    public static final int SWAP = 18;
    public static final int SECTIONS = 19;
    public static final String[] NAMES = {
        "tick", "lightEngine", "prepare", "lightVolume", "shadow", "sky", "cull", "chunkUpdate", "terrain", "entities",
        "particles", "translucent", "overlay", "weather", "clouds", "hand", "post", "gui", "swap"
    };

    // Counters, read from a frame's record.
    public static final int DRAW_CALLS = 0;
    public static final int DRAW_VERTICES = 1;
    public static final int CHUNKS_BUILT = 2;
    public static final int CHUNK_BUILD_NANOS = 3;
    public static final int UPLOAD_BYTES = 4;
    public static final int COUNTERS = 5;
    public static final String[] COUNTER_NAMES = {"drawCalls", "drawVertices", "chunksBuilt", "chunkBuildNanos", "uploadBytes"};

    /** How many frames of records are kept, and how far behind the graphics card's answers may come in. */
    private static final int HISTORY = 128;
    private static final int GPU_SLOTS = 6;

    private static boolean enabled;
    private static boolean gpuEnabled;
    /**
     * Whether each section waits for the graphics card to finish everything before it and everything it sent (glFinish
     * at both ends): then a section's time on this thread is its whole cost, this thread's and the card's, one after the
     * other, with nothing of one section's hidden in another's. Slow, and for finding where a frame goes only.
     */
    private static boolean sync;

    // The frame being drawn.
    private static long frame;
    private static long frameStart;
    private static int open = -1;
    private static long openedAt;
    private static final long[] cpu = new long[SECTIONS];
    private static final long[] counters = new long[COUNTERS];
    private static final Object counterLock = new Object();
    private static long asyncChunksBuilt;
    private static long asyncChunkNanos;

    // Records of finished frames, by frame number mod HISTORY.
    private static final long[] recordFrame = new long[HISTORY];
    private static final long[] recordWall = new long[HISTORY];
    private static final long[][] recordCpu = new long[HISTORY][SECTIONS];
    private static final long[][] recordGpu = new long[HISTORY][SECTIONS];
    private static final long[][] recordCounters = new long[HISTORY][COUNTERS];
    private static final boolean[] recordGpuDone = new boolean[HISTORY];
    private static long lastFrameEnd;

    // Timestamp queries: for each of GPU_SLOTS frames in flight, pairs of (section, start query, end query).
    private static final int[][] queries = new int[GPU_SLOTS][];
    private static final int[][] querySections = new int[GPU_SLOTS][];
    private static final int[] queryCount = new int[GPU_SLOTS];
    private static final long[] slotFrame = new long[GPU_SLOTS];
    private static final boolean[] slotPending = new boolean[GPU_SLOTS];
    private static int[] pool = new int[0];
    private static int poolUsed;

    private FrameProfiler() {
    }

    /** Whether sections wait for the graphics card at both ends; see {@link #sync}. */
    public static void setSync(boolean on) {
        sync = on;
    }

    /** Starts or stops measuring; GPU timing only while measuring at all. */
    public static void setEnabled(boolean on, boolean gpu) {
        enabled = on;
        gpuEnabled = on && gpu;
        if (!on) {
            open = -1;
        }
    }

    public static boolean isEnabled() {
        return enabled;
    }

    public static boolean isGpuEnabled() {
        return gpuEnabled;
    }

    /** The number of the frame being drawn; frames are numbered from the first one measured. */
    public static long currentFrame() {
        return frame;
    }

    /** Called at the very start of a frame, before its ticks. */
    public static void beginFrame() {
        if (!enabled) {
            return;
        }

        frameStart = System.nanoTime();
        Arrays.fill(cpu, 0L);
        Arrays.fill(counters, 0L);
        open = -1;
        int slot = (int)(frame % GPU_SLOTS);
        if (gpuEnabled) {
            if (slotPending[slot]) {
                // The card is GPU_SLOTS frames behind: wait for that frame's answers rather than lose them.
                resolve(slot, true);
            }

            queryCount[slot] = 0;
            slotFrame[slot] = frame;
        }
    }

    /** Begins a section of the frame; the one before must have ended. */
    public static void begin(int section) {
        if (!enabled) {
            return;
        }

        if (open >= 0) {
            end(open);
        }

        open = section;
        if (sync) {
            GL46C.glFinish();
        }

        openedAt = System.nanoTime();
        if (gpuEnabled) {
            int slot = (int)(frame % GPU_SLOTS);
            int n = queryCount[slot];
            ensureQueries(slot, n + 1);
            querySections[slot][n] = section;
            GL46C.glQueryCounter(queries[slot][n * 2], GL46C.GL_TIMESTAMP);
        }
    }

    /** Ends a section; does nothing if it is not the one open. */
    public static void end(int section) {
        if (!enabled || open != section) {
            return;
        }

        if (sync) {
            GL46C.glFinish();
        }

        cpu[section] += System.nanoTime() - openedAt;
        open = -1;
        if (gpuEnabled) {
            int slot = (int)(frame % GPU_SLOTS);
            int n = queryCount[slot];
            GL46C.glQueryCounter(queries[slot][n * 2 + 1], GL46C.GL_TIMESTAMP);
            queryCount[slot] = n + 1;
        }
    }

    /** Counts a draw call of so many vertices. */
    public static void draw(int vertices) {
        if (enabled) {
            counters[DRAW_CALLS]++;
            counters[DRAW_VERTICES] += vertices;
        }
    }

    /** Counts several draw calls at once, as one multi-draw issues them. */
    public static void draws(int calls, long vertices) {
        if (enabled) {
            counters[DRAW_CALLS] += calls;
            counters[DRAW_VERTICES] += vertices;
        }
    }

    /** Counts bytes sent to the graphics card. */
    public static void upload(long bytes) {
        if (enabled) {
            counters[UPLOAD_BYTES] += bytes;
        }
    }

    /** Counts a chunk section built, on any thread, and the time it took. */
    public static void chunkBuilt(long nanos) {
        if (enabled) {
            synchronized (counterLock) {
                asyncChunksBuilt++;
                asyncChunkNanos += nanos;
            }
        }
    }

    /** Called at the very end of a frame, after the buffers were swapped: files its record. */
    public static void endFrame() {
        if (!enabled) {
            return;
        }

        if (open >= 0) {
            end(open);
        }

        long now = System.nanoTime();
        int at = (int)(frame % HISTORY);
        recordFrame[at] = frame;
        recordWall[at] = lastFrameEnd == 0L ? now - frameStart : now - lastFrameEnd;
        lastFrameEnd = now;
        System.arraycopy(cpu, 0, recordCpu[at], 0, SECTIONS);
        synchronized (counterLock) {
            counters[CHUNKS_BUILT] += asyncChunksBuilt;
            counters[CHUNK_BUILD_NANOS] += asyncChunkNanos;
            asyncChunksBuilt = 0L;
            asyncChunkNanos = 0L;
        }

        System.arraycopy(counters, 0, recordCounters[at], 0, COUNTERS);
        Arrays.fill(recordGpu[at], 0L);
        recordGpuDone[at] = !gpuEnabled;
        if (gpuEnabled) {
            int slot = (int)(frame % GPU_SLOTS);
            slotPending[slot] = true;
            for (int s = 0; s < GPU_SLOTS; s++) {
                if (slotPending[s] && s != slot) {
                    resolve(s, false);
                }
            }
        }

        frame++;
    }

    /** Forgets the time between frames, as after a pause, so the next frame's wall time counts only itself. */
    public static void restartWallClock() {
        lastFrameEnd = 0L;
    }

    /** Reads a frame's timestamps back if the card has them (or waits for them), into that frame's record. */
    private static void resolve(int slot, boolean wait) {
        int n = queryCount[slot];
        if (n > 0) {
            int last = queries[slot][n * 2 - 1];
            if (!wait && GL46C.glGetQueryObjecti(last, GL46C.GL_QUERY_RESULT_AVAILABLE) == 0) {
                return;
            }
        }

        int at = (int)(slotFrame[slot] % HISTORY);
        if (recordFrame[at] == slotFrame[slot]) {
            long[] gpu = recordGpu[at];
            for (int i = 0; i < n; i++) {
                long start = GL46C.glGetQueryObjecti64(queries[slot][i * 2], GL46C.GL_QUERY_RESULT);
                long stop = GL46C.glGetQueryObjecti64(queries[slot][i * 2 + 1], GL46C.GL_QUERY_RESULT);
                gpu[querySections[slot][i]] += stop - start;
            }

            recordGpuDone[at] = true;
        }

        slotPending[slot] = false;
    }

    private static void ensureQueries(int slot, int pairs) {
        int[] q = queries[slot];
        if (q != null && q.length >= pairs * 2) {
            return;
        }

        int size = Math.max(pairs, q == null ? 32 : q.length);
        int[] grown = new int[size * 2];
        int have = q == null ? 0 : q.length;
        if (q != null) {
            System.arraycopy(q, 0, grown, 0, have);
        }

        int[] made = new int[grown.length - have];
        GL46C.glGenQueries(made);
        System.arraycopy(made, 0, grown, have, made.length);
        queries[slot] = grown;
        int[] sections = new int[size];
        if (querySections[slot] != null) {
            System.arraycopy(querySections[slot], 0, sections, 0, querySections[slot].length);
        }

        querySections[slot] = sections;
    }

    // ---------------------------------------------------------------- reading records

    /** Whether the record of a frame is still kept: no more than HISTORY frames back. */
    public static boolean hasRecord(long frameNumber) {
        return frameNumber >= 0L && frameNumber < frame && recordFrame[(int)(frameNumber % HISTORY)] == frameNumber;
    }

    /** Whether the graphics card's times of a frame have come in (always, with GPU timing off). */
    public static boolean hasGpuRecord(long frameNumber) {
        return hasRecord(frameNumber) && recordGpuDone[(int)(frameNumber % HISTORY)];
    }

    /** The time from the end of the frame before to the end of this one, in nanoseconds. */
    public static long wallNanos(long frameNumber) {
        return recordWall[(int)(frameNumber % HISTORY)];
    }

    /** A section's time on the game thread in a frame, in nanoseconds. */
    public static long cpuNanos(long frameNumber, int section) {
        return recordCpu[(int)(frameNumber % HISTORY)][section];
    }

    /** A section's time on the graphics card in a frame, in nanoseconds; 0 until it has come in. */
    public static long gpuNanos(long frameNumber, int section) {
        return recordGpu[(int)(frameNumber % HISTORY)][section];
    }

    public static long counter(long frameNumber, int counter) {
        return recordCounters[(int)(frameNumber % HISTORY)][counter];
    }
}
