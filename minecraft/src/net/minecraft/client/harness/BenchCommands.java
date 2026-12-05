package net.minecraft.client.harness;

import java.io.File;
import java.io.FileOutputStream;
import java.io.IOException;
import java.io.OutputStreamWriter;
import java.io.PrintWriter;
import java.nio.charset.StandardCharsets;
import java.util.Arrays;
import java.util.Locale;
import net.minecraft.client.renderer.gpu.FrameProfiler;
import net.minecraft.world.entity.Mob;
import org.lwjgl.opengl.GL11C;

/**
 * Benchmarks: how fast the game draws a view, and how fast it builds one.
 *
 * <p>{@code bench} settles the view (lighting done, every chunk in view built), warms the code up, then draws a number of
 * frames as fast as it can while the camera follows a path, and reports where the time went: the wall time of each
 * frame, each phase of it on the game thread and on the graphics card (see {@link FrameProfiler}), and what it drew.
 * {@code bench-remesh} throws every chunk's mesh away and times how long the game takes to build the whole view again
 * by itself, and how smooth the frames were meanwhile.
 *
 * <p>Each run writes {@code bench-<name>.txt} (the summary, also printed) and {@code bench-<name>.csv} (every frame) to
 * the output folder. The summary's last line, starting {@code BENCH}, is meant for scripts that compare runs.
 */
final class BenchCommands {
    private BenchCommands() {
    }

    static void register(CommandRegistry r) {
        r.group("benchmark");
        r.add("bench",
            "[name] [frames=<n>] [warmup=<n>] [path=still|spin|orbit|fly] [turns=<n>] [radius=<blocks>] [distance=<blocks>] [settle=<frames>] "
                + "[live] [nogpu] [sync]",
            "Draw frames as fast as possible and report where the time goes. The view settles first, then 'warmup' frames (default 120) "
                + "run unmeasured, then 'frames' (default 600) are measured. The camera starts where it is and follows 'path': still, spin "
                + "(turns round on the spot, 'turns' times, default 1), orbit (circles the point it looks at from 'radius' blocks, default "
                + "48) or fly (flies 'distance' blocks ahead, default 64, and back). The world is held still unless 'live'. 'nogpu' skips "
                + "the graphics card's timers. Writes bench-<name>.txt and .csv to the output folder.",
            (h, a, out) -> {
                int frames = a.optionInt("frames", 600);
                int warmup = a.optionInt("warmup", 120);
                String path = a.option("path");
                double turns = a.optionDouble("turns", 1.0);
                double radius = a.optionDouble("radius", 48.0);
                double distance = a.optionDouble("distance", 64.0);
                int settleFrames = a.optionInt("settle", 600);
                boolean live = a.flag("live");
                boolean noGpu = a.flag("nogpu");
                FrameProfiler.setSync(a.flag("sync"));
                String name = a.hasNext() ? a.next("name") : "run";
                a.end();
                if (frames < 1 || frames > 100000 || warmup < 0) {
                    throw a.bad("frames (1 to 100000) and warmup (0 or more)", frames + "/" + warmup);
                }

                Path p = Path.of(path == null ? "still" : path, a);
                return new Run(h, name, frames, warmup, settleFrames, p, turns, radius, distance, live, !noGpu);
            });
        r.add("bench-remesh",
            "[name] [timeout=<seconds>] [live] [nogpu]",
            "Throw away every chunk's mesh and time how long the game takes to build the whole view again by itself (no help from "
                + "the harness), with the frame times meanwhile. The world is held still unless 'live'. Writes bench-<name>.txt and .csv.",
            (h, a, out) -> {
                double timeout = a.optionDouble("timeout", 300.0);
                boolean live = a.flag("live");
                boolean noGpu = a.flag("nogpu");
                String name = a.hasNext() ? a.next("name") : "remesh";
                a.end();
                return new Remesh(h, name, (long)(timeout * 1.0E9), live, !noGpu);
            });
    }

    /** How the camera moves during a run. */
    enum Path {
        STILL,
        SPIN,
        ORBIT,
        FLY;

        static Path of(String s, Args a) {
            try {
                return valueOf(s.toUpperCase(Locale.ROOT));
            } catch (IllegalArgumentException e) {
                throw a.bad("path (still, spin, orbit or fly)", s);
            }
        }
    }

    /** The frames of one run, as the profiler recorded them. */
    static final class Samples {
        final int capacity;
        int count;
        final long[] frameNumbers;
        final long[] wall;
        final long[][] cpu;
        final long[][] gpu;
        final long[][] counters;
        final boolean[] gpuIn;

        Samples(int capacity) {
            this.capacity = capacity;
            this.frameNumbers = new long[capacity];
            this.wall = new long[capacity];
            this.cpu = new long[FrameProfiler.SECTIONS][capacity];
            this.gpu = new long[FrameProfiler.SECTIONS][capacity];
            this.counters = new long[FrameProfiler.COUNTERS][capacity];
            this.gpuIn = new boolean[capacity];
        }

        boolean full() {
            return this.count >= this.capacity;
        }

        /** Takes in the frame that just ended. */
        void take(long frame) {
            int i = this.count++;
            this.frameNumbers[i] = frame;
            this.wall[i] = FrameProfiler.wallNanos(frame);
            for (int s = 0; s < FrameProfiler.SECTIONS; s++) {
                this.cpu[s][i] = FrameProfiler.cpuNanos(frame, s);
            }

            for (int c = 0; c < FrameProfiler.COUNTERS; c++) {
                this.counters[c][i] = FrameProfiler.counter(frame, c);
            }
        }

        /** Copies in the graphics card's times that have come in since; true when all have. */
        boolean collectGpu() {
            boolean all = true;
            for (int i = 0; i < this.count; i++) {
                if (this.gpuIn[i]) {
                    continue;
                }

                long f = this.frameNumbers[i];
                if (FrameProfiler.hasGpuRecord(f)) {
                    for (int s = 0; s < FrameProfiler.SECTIONS; s++) {
                        this.gpu[s][i] = FrameProfiler.gpuNanos(f, s);
                    }

                    this.gpuIn[i] = true;
                } else if (!FrameProfiler.hasRecord(f)) {
                    // Fell out of the profiler's history before its answers came: counted as missing.
                    this.gpuIn[i] = true;
                } else {
                    all = false;
                }
            }

            return all;
        }
    }

    /** One run of 'bench'. */
    static final class Run implements HarnessCommand.Pending {
        private final TestHarness h;
        private final String name;
        private final int warmup;
        private final Path path;
        private final double turns;
        private final double radius;
        private final double distance;
        private final boolean live;
        private final boolean gpu;
        private final CaptureCommands.Settle settle;
        private final Samples samples;
        private final boolean wasFrozen;
        // The camera at the start: the eye, and the way it looks.
        private double x0;
        private double y0;
        private double z0;
        private float yaw0;
        private float pitch0;
        private int stage;
        private int step;
        private int drainFrames;

        Run(TestHarness h, String name, int frames, int warmup, int settleFrames, Path path, double turns, double radius,
            double distance, boolean live, boolean gpu) {
            this.h = h;
            this.name = name;
            this.warmup = warmup;
            this.path = path;
            this.turns = turns;
            this.radius = radius;
            this.distance = distance;
            this.live = live;
            this.gpu = gpu;
            // Every chunk built, not only those in view: the camera turns and moves, and what it turns to must be
            // ready, or the run measures the game catching up rather than drawing.
            this.settle = new CaptureCommands.Settle(settleFrames, true);
            this.samples = new Samples(frames);
            this.wasFrozen = h.worldFrozen;
            h.worldFrozen = !live;
        }

        public boolean busy() {
            return true;
        }

        public boolean poll(TestHarness hh, Reply out) throws IOException {
            switch (this.stage) {
                case 0:
                    // Settle, then remember where the camera is and start the warm-up.
                    if (!this.settle.step(hh)) {
                        return false;
                    }

                    this.settle.report(hh, out);
                    Mob view = hh.mc.cameraTargetPlayer;
                    if (view == null) {
                        throw new HarnessException("No world to benchmark");
                    }

                    this.x0 = view.x;
                    this.y0 = view.y;
                    this.z0 = view.z;
                    this.yaw0 = view.yRot;
                    this.pitch0 = view.xRot;
                    this.stage = 1;
                    this.step = 0;
                    this.place(0.0);
                    return false;
                case 1:
                    // Warm-up: the same path, unmeasured, so the code it runs is compiled before it counts.
                    if (this.step++ < this.warmup) {
                        this.place(this.warmup == 0 ? 0.0 : (double)this.step / this.warmup);
                        return false;
                    }

                    FrameProfiler.setEnabled(true, this.gpu);
                    FrameProfiler.restartWallClock();
                    if (hh.mc.levelRenderer.terrain() != null) {
                        hh.mc.levelRenderer.terrain().takeBuildTimes(1);
                    }
                    this.stage = 2;
                    this.step = 0;
                    this.place(0.0);
                    // The frame about to be drawn is the first measured; its record exists after it ends.
                    return false;
                case 2:
                    if (FrameProfiler.currentFrame() > 0L) {
                        this.samples.take(FrameProfiler.currentFrame() - 1L);
                    }

                    if (!this.samples.full()) {
                        this.step++;
                        this.place((double)this.step / this.samples.capacity);
                        return false;
                    }

                    this.stage = 3;
                    return false;
                default:
                    // Wait for the graphics card's last answers, then report.
                    boolean all = this.samples.collectGpu();
                    if (!all && this.drainFrames++ < 30) {
                        return false;
                    }

                    FrameProfiler.setEnabled(false, false);
                    FrameProfiler.setSync(false);
                    hh.worldFrozen = this.wasFrozen;
                    this.place(0.0);
                    report(hh, out, this.name, this.describe(), this.samples, this.gpu, null);
                    return true;
            }
        }

        private String describe() {
            switch (this.path) {
                case SPIN:
                    return String.format(Locale.ROOT, "spin %.2f turns", this.turns);
                case ORBIT:
                    return String.format(Locale.ROOT, "orbit at %.1f blocks", this.radius);
                case FLY:
                    return String.format(Locale.ROOT, "fly %.1f blocks and back", this.distance);
                default:
                    return "still";
            }
        }

        /** Puts the camera where the path has it at t, from 0 at the start to 1 at the end. */
        private void place(double t) {
            double x = this.x0;
            double y = this.y0;
            double z = this.z0;
            float yaw = this.yaw0;
            float pitch = this.pitch0;
            switch (this.path) {
                case SPIN:
                    yaw = (float)(this.yaw0 + 360.0 * this.turns * t);
                    break;
                case ORBIT: {
                    // The point looked at, radius ahead of the start, circled once.
                    double[] v = viewVector(this.yaw0, this.pitch0);
                    double cx = this.x0 + v[0] * this.radius;
                    double cy = this.y0 + v[1] * this.radius;
                    double cz = this.z0 + v[2] * this.radius;
                    yaw = (float)(this.yaw0 + 360.0 * t);
                    double[] w = viewVector(yaw, this.pitch0);
                    x = cx - w[0] * this.radius;
                    y = cy - w[1] * this.radius;
                    z = cz - w[2] * this.radius;
                    break;
                }
                case FLY: {
                    double[] v = viewVector(this.yaw0, 0.0F);
                    double along = this.distance * (1.0 - Math.abs(1.0 - 2.0 * t));
                    x = this.x0 + v[0] * along;
                    z = this.z0 + v[2] * along;
                    break;
                }
                default:
                    break;
            }

            this.h.placeCamera(x, y + eyeOffset(this.h), z, yaw, pitch);
        }
    }

    /** One run of 'bench-remesh'. */
    static final class Remesh implements HarnessCommand.Pending {
        private final TestHarness h;
        private final String name;
        private final long timeoutNanos;
        private final boolean gpu;
        private final boolean wasFrozen;
        private final CaptureCommands.Settle settle = new CaptureCommands.Settle(6000, true);
        private final Samples samples = new Samples(200000);
        private long started;
        private int stage;
        private int sections;
        private int cleanFrames;
        private int drainFrames;
        private long finished;

        Remesh(TestHarness h, String name, long timeoutNanos, boolean live, boolean gpu) {
            this.h = h;
            this.name = name;
            this.timeoutNanos = timeoutNanos;
            this.gpu = gpu;
            this.wasFrozen = h.worldFrozen;
            h.worldFrozen = !live;
        }

        public boolean busy() {
            return true;
        }

        public boolean poll(TestHarness hh, Reply out) throws IOException {
            switch (this.stage) {
                case 0:
                    if (!this.settle.step(hh)) {
                        return false;
                    }

                    this.settle.report(hh, out);
                    hh.mc.levelRenderer.allChanged();
                    this.sections = hh.mc.levelRenderer.countDirtyChunks(false);
                    FrameProfiler.setEnabled(true, this.gpu);
                    FrameProfiler.restartWallClock();
                    if (hh.mc.levelRenderer.terrain() != null) {
                        hh.mc.levelRenderer.terrain().takeBuildTimes(1);
                    }
                    this.started = System.nanoTime();
                    this.stage = 1;
                    return false;
                case 1: {
                    if (FrameProfiler.currentFrame() > 0L && !this.samples.full()) {
                        this.samples.take(FrameProfiler.currentFrame() - 1L);
                    }

                    // Done when two frames in a row have nothing in view left to build.
                    int dirty = hh.mc.levelRenderer.countDirtyChunks(true);
                    this.cleanFrames = dirty == 0 ? this.cleanFrames + 1 : 0;
                    long elapsed = System.nanoTime() - this.started;
                    if (this.cleanFrames < 2 && elapsed < this.timeoutNanos) {
                        return false;
                    }

                    this.finished = elapsed;
                    if (this.cleanFrames < 2) {
                        out.printf("warning: %d chunks in view still unbuilt after %.1f s", dirty, elapsed / 1.0E9);
                    }

                    this.stage = 2;
                    return false;
                }
                default:
                    boolean all = this.samples.collectGpu();
                    if (!all && this.drainFrames++ < 30) {
                        return false;
                    }

                    FrameProfiler.setEnabled(false, false);
                    hh.worldFrozen = this.wasFrozen;
                    String extra = String.format(Locale.ROOT, "rebuilt the view (%d sections marked) in %.3f s over %d frames",
                        this.sections, this.finished / 1.0E9, this.samples.count);
                    report(hh, out, this.name, "remesh", this.samples, this.gpu, extra);
                    return true;
            }
        }
    }

    /** How far the eye is above the feet of whatever the camera is: the harness places the camera by its eye. */
    private static double eyeOffset(TestHarness h) {
        return 0.0;
    }

    /** The unit vector a camera looks along at yaw and pitch, in the game's convention (yaw 0 looks south, +z). */
    static double[] viewVector(float yaw, float pitch) {
        double y = Math.toRadians(yaw);
        double p = Math.toRadians(pitch);
        return new double[]{-Math.sin(y) * Math.cos(p), -Math.sin(p), Math.cos(y) * Math.cos(p)};
    }

    // ---------------------------------------------------------------- reporting

    private static double ms(long nanos) {
        return nanos / 1.0E6;
    }

    private static double mean(long[] values, int count) {
        if (count == 0) {
            return 0.0;
        }

        double sum = 0.0;
        for (int i = 0; i < count; i++) {
            sum += values[i];
        }

        return sum / count;
    }

    private static long percentile(long[] sorted, int count, double p) {
        if (count == 0) {
            return 0L;
        }

        int at = (int)Math.ceil(p / 100.0 * count) - 1;
        return sorted[Math.max(0, Math.min(count - 1, at))];
    }

    static void report(TestHarness h, Reply out, String name, String what, Samples s, boolean gpu, String extra) throws IOException {
        int n = s.count;
        long[] sortedWall = Arrays.copyOf(s.wall, n);
        Arrays.sort(sortedWall);
        double meanWall = mean(s.wall, n);
        String renderer = GL11C.glGetString(GL11C.GL_RENDERER);
        StringBuilder text = new StringBuilder();
        text.append(String.format(Locale.ROOT, "bench %s: %s, %d frames at %dx%d on %s%n", name, what, n, h.mc.width, h.mc.height, renderer));
        if (extra != null) {
            text.append(extra).append(String.format("%n"));
        }

        text.append(String.format(Locale.ROOT, "frame ms: mean %.3f (%.1f fps), p50 %.3f, p90 %.3f, p99 %.3f, max %.3f%n",
            ms((long)meanWall), meanWall > 0.0 ? 1.0E9 / meanWall : 0.0, ms(percentile(sortedWall, n, 50)), ms(percentile(sortedWall, n, 90)),
            ms(percentile(sortedWall, n, 99)), ms(sortedWall.length == 0 ? 0L : sortedWall[n - 1])));
        double cpuTotal = 0.0;
        StringBuilder cpuLine = new StringBuilder("cpu ms/frame:");
        for (int sec = 0; sec < FrameProfiler.SECTIONS; sec++) {
            double v = mean(s.cpu[sec], n) / 1.0E6;
            cpuTotal += v;
            if (v >= 0.0005) {
                cpuLine.append(String.format(Locale.ROOT, " %s %.3f", FrameProfiler.NAMES[sec], v));
            }
        }

        text.append(cpuLine).append(String.format(Locale.ROOT, " (sections %.3f)%n", cpuTotal));
        double gpuTotal = 0.0;
        if (gpu) {
            StringBuilder gpuLine = new StringBuilder("gpu ms/frame:");
            for (int sec = 0; sec < FrameProfiler.SECTIONS; sec++) {
                double v = mean(s.gpu[sec], n) / 1.0E6;
                gpuTotal += v;
                if (v >= 0.0005) {
                    gpuLine.append(String.format(Locale.ROOT, " %s %.3f", FrameProfiler.NAMES[sec], v));
                }
            }

            text.append(gpuLine).append(String.format(Locale.ROOT, " (sections %.3f)%n", gpuTotal));
        }

        double draws = mean(s.counters[FrameProfiler.DRAW_CALLS], n);
        double vertices = mean(s.counters[FrameProfiler.DRAW_VERTICES], n);
        long built = 0L;
        long buildNanos = 0L;
        for (int i = 0; i < n; i++) {
            built += s.counters[FrameProfiler.CHUNKS_BUILT][i];
            buildNanos += s.counters[FrameProfiler.CHUNK_BUILD_NANOS][i];
        }

        double upload = mean(s.counters[FrameProfiler.UPLOAD_BYTES], n);
        text.append(String.format(Locale.ROOT, "per frame: %.0f draw calls, %.0f vertices, %.3f MB uploaded; %d sections built (%.3f ms each)%n",
            draws, vertices, upload / 1048576.0, built, built == 0L ? 0.0 : buildNanos / 1.0E6 / built));
        text.append("terrain: ").append(h.mc.levelRenderer.gatherTerrainStats()).append(String.format("%n"));
        if (h.mc.levelRenderer.terrain() != null) {
            text.append(h.mc.levelRenderer.terrain().takeBuildTimes(n)).append(String.format("%n"));
        }
        // The frame's own work on this thread: all of it but the swap, where the driver makes it wait to show the picture
        // (a fixed cost of the platform as much as of the frame, on a laptop that copies it to another card).
        double work = cpuTotal - mean(s.cpu[FrameProfiler.SWAP], n) / 1.0E6;
        text.append(String.format(Locale.ROOT, "BENCH %s fps=%.1f mean=%.3f p50=%.3f p99=%.3f max=%.3f cpu=%.3f work=%.3f gpu=%.3f draws=%.0f verts=%.0f built=%d%n",
            name, meanWall > 0.0 ? 1.0E9 / meanWall : 0.0, ms((long)meanWall), ms(percentile(sortedWall, n, 50)),
            ms(percentile(sortedWall, n, 99)), ms(sortedWall.length == 0 ? 0L : sortedWall[n - 1]), cpuTotal, work, gpuTotal, draws, vertices, built));
        for (String line : text.toString().split("\\R")) {
            out.line(line);
        }

        File summary = h.outputFile("bench-" + name, ".txt");
        File folder = summary.getAbsoluteFile().getParentFile();
        if (folder != null && !folder.isDirectory() && !folder.mkdirs()) {
            throw new IOException("Cannot create " + folder);
        }

        try (PrintWriter w = new PrintWriter(new OutputStreamWriter(new FileOutputStream(summary), StandardCharsets.UTF_8))) {
            w.print(text);
        }

        File csv = h.outputFile("bench-" + name, ".csv");
        try (PrintWriter w = new PrintWriter(new OutputStreamWriter(new FileOutputStream(csv), StandardCharsets.UTF_8))) {
            StringBuilder head = new StringBuilder("frame,wall_ms");
            for (String sec : FrameProfiler.NAMES) {
                head.append(",cpu_").append(sec);
            }

            if (gpu) {
                for (String sec : FrameProfiler.NAMES) {
                    head.append(",gpu_").append(sec);
                }
            }

            for (String c : FrameProfiler.COUNTER_NAMES) {
                head.append(',').append(c);
            }

            w.println(head);
            for (int i = 0; i < n; i++) {
                StringBuilder row = new StringBuilder();
                row.append(i).append(',').append(String.format(Locale.ROOT, "%.4f", ms(s.wall[i])));
                for (int sec = 0; sec < FrameProfiler.SECTIONS; sec++) {
                    row.append(',').append(String.format(Locale.ROOT, "%.4f", ms(s.cpu[sec][i])));
                }

                if (gpu) {
                    for (int sec = 0; sec < FrameProfiler.SECTIONS; sec++) {
                        row.append(',').append(String.format(Locale.ROOT, "%.4f", ms(s.gpu[sec][i])));
                    }
                }

                for (int c = 0; c < FrameProfiler.COUNTERS; c++) {
                    row.append(',').append(s.counters[c][i]);
                }

                w.println(row);
            }
        }

        out.printf("wrote %s and %s", summary.getAbsolutePath(), csv.getAbsolutePath());
    }
}
