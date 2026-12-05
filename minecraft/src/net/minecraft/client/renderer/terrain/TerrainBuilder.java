package net.minecraft.client.renderer.terrain;

import java.util.ArrayList;
import java.util.List;
import java.util.concurrent.ConcurrentLinkedQueue;
import java.util.concurrent.LinkedBlockingDeque;
import java.util.concurrent.TimeUnit;
import java.util.concurrent.atomic.AtomicInteger;
import net.minecraft.client.renderer.gpu.FrameProfiler;

/**
 * Threads that build sections' meshes while the game goes on: each takes a {@link Task} (a copy of the world round a
 * section, taken on the game thread), builds it with a {@link SectionMesher} of its own and hands back what it built,
 * which the game thread picks up ({@link #poll()}) and puts on the graphics card. Tasks are taken nearest-first as they
 * were queued: the game thread queues them in the order it wants them.
 *
 * <p>A task the game no longer wants (its section moved on, the world was let go) is still built, and its result thrown
 * away; tasks are small, and the queue is kept short.
 */
final class TerrainBuilder {
    /** A section to build: the copy of the world it is built from, and what came of it. */
    static final class Task {
        final TerrainSection section;
        final int x;
        final int y;
        final int z;
        final int version;
        final int generation;
        /** The grid it was queued for (see TerrainRenderer.epoch): a task from a grid since replaced is thrown away. */
        final int epoch;
        final SectionSnapshot snapshot;
        final List<net.minecraft.world.level.tile.entity.TileEntity> tileEntities;
        volatile SectionMesh mesh;
        volatile Throwable failure;

        Task(TerrainSection section, int version, int generation, int epoch, SectionSnapshot snapshot, List<net.minecraft.world.level.tile.entity.TileEntity> tileEntities) {
            this.section = section;
            this.epoch = epoch;
            this.x = section.x;
            this.y = section.y;
            this.z = section.z;
            this.version = version;
            this.generation = generation;
            this.snapshot = snapshot;
            this.tileEntities = tileEntities;
        }
    }

    private final Thread[] threads;
    private final LinkedBlockingDeque<Task> queue = new LinkedBlockingDeque<>();
    private final ConcurrentLinkedQueue<Task> done = new ConcurrentLinkedQueue<>();
    private final ConcurrentLinkedQueue<SectionSnapshot> snapshots = new ConcurrentLinkedQueue<>();
    private final AtomicInteger working = new AtomicInteger();
    private volatile boolean running = true;

    TerrainBuilder(int threads) {
        this.threads = new Thread[threads];
        for (int i = 0; i < threads; i++) {
            Thread thread = new Thread(this::work, "Terrain builder " + (i + 1));
            thread.setDaemon(true);
            thread.setPriority(Math.max(Thread.MIN_PRIORITY, Thread.NORM_PRIORITY - 2));
            this.threads[i] = thread;
            thread.start();
        }
    }

    /** How many threads to build with: all the cores but two, for the game and the graphics driver; 1 to 8. */
    static int defaultThreads() {
        return Math.max(1, Math.min(8, Runtime.getRuntime().availableProcessors() - 2));
    }

    int threads() {
        return this.threads.length;
    }

    private void work() {
        SectionMesher mesher = new SectionMesher();
        QuadSlicer slicer = new QuadSlicer();
        try {
            while (this.running) {
                Task task;
                try {
                    task = this.queue.poll(100L, TimeUnit.MILLISECONDS);
                } catch (InterruptedException e) {
                    continue;
                }

                if (task == null) {
                    continue;
                }

                this.working.incrementAndGet();
                try {
                    long start = System.nanoTime();
                    SectionMesh mesh = mesher.build(task.snapshot, task.x, task.y, task.z, task.generation);
                    try {
                        slicer.slice(mesh);
                    } catch (RuntimeException e) {
                        mesh.free();
                        throw e;
                    }

                    mesh.buildNanos = System.nanoTime() - start;
                    task.mesh = mesh;
                    FrameProfiler.chunkBuilt(mesh.buildNanos);
                } catch (Throwable t) {
                    task.failure = t;
                } finally {
                    this.snapshots.add(task.snapshot);
                    this.working.decrementAndGet();
                    this.done.add(task);
                }
            }
        } finally {
            mesher.free();
            slicer.free();
        }
    }

    /** A snapshot to fill, used before or new. */
    SectionSnapshot snapshot() {
        SectionSnapshot s = this.snapshots.poll();
        return s != null ? s : new SectionSnapshot();
    }

    /** Gives back a snapshot that was not queued after all. */
    void recycle(SectionSnapshot snapshot) {
        this.snapshots.add(snapshot);
    }

    void submit(Task task) {
        this.queue.addLast(task);
    }

    /** A finished task, or null. */
    Task poll() {
        return this.done.poll();
    }

    /** How many tasks are queued or being built. */
    int inFlight() {
        return this.queue.size() + this.working.get();
    }

    /** Takes back every task not yet started (their snapshots are recycled); the sections they were for go back to dirty. */
    List<Task> drainQueued() {
        List<Task> drained = new ArrayList<>();
        this.queue.drainTo(drained);
        for (Task task : drained) {
            this.snapshots.add(task.snapshot);
        }

        return drained;
    }

    /** Stops the threads, waiting a little for them to finish what they are building. */
    void shutdown() {
        this.running = false;
        this.drainQueued();
        for (Thread thread : this.threads) {
            try {
                thread.join(2000L);
            } catch (InterruptedException e) {
                Thread.currentThread().interrupt();
            }
        }

        Task task;
        while ((task = this.done.poll()) != null) {
            if (task.mesh != null) {
                task.mesh.free();
            }
        }
    }
}
