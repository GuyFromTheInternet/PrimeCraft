package net.minecraft.client.renderer.terrain;

import java.nio.ByteBuffer;
import java.util.Arrays;
import net.minecraft.client.renderer.gpu.FrameProfiler;
import net.minecraft.client.renderer.gpu.QuadIndexBuffer;
import net.minecraft.client.renderer.gpu.RenderSystem;
import net.minecraft.client.renderer.gpu.VertexLayout;
import org.lwjgl.opengl.GL46C;
import org.lwjgl.system.MemoryUtil;

/**
 * The terrain on the graphics card: pages of 32 MB, each a buffer of its own that sections' vertices live in, in ranges
 * a {@link BufferArena} hands out. Nothing is ever copied to make room, and the system never has to find room for, or
 * move, one great block of memory (moving a buffer of several hundred megabytes in or out of the card's memory stalls
 * the card for a tenth of a second). Making or letting go of a page can stall it too, for as long, so pages are made
 * when the grid is ({@link #reserve}), as many as it is likely to need, and kept when they empty; one more is made only
 * when they are all full.
 *
 * <p>Each layer has pages of its own: a pass draws from as few pages as its layer needs (the water of the whole view
 * mostly fits in one), and so with as few calls.
 *
 * <p>The draws: each pass writes one indirect command per section it draws, and the section's corner relative to the
 * camera, into buffers of their own, then draws them with one call a page ({@link RenderSystem#drawTerrain}). A pass
 * whose order does not matter (solid blocks, which the depth test sorts out, and the shadow map) is grouped by page,
 * in the order added within each; one whose order shows (water, blended over what is behind it) is drawn in its order
 * exactly, a call for each run of draws from one page.
 *
 * <p>The command and offset buffers are given fresh storage each time they are filled, so the card may still be
 * reading what was there (an earlier pass of the frame) without the game thread waiting for it.
 *
 * <p>Everything here runs on the game thread, which owns the context.
 */
final class TerrainBuffer {
    /** Vertices a page holds: 32 MB of them. The most one section's layer can have (16³ blocks, six faces each) fits. */
    static final int PAGE_VERTICES = 1 << 20;
    /** Bytes an indirect command takes: count, instance count, first index, base vertex, base instance. */
    private static final int COMMAND_BYTES = 20;

    /** A buffer of vertices for one layer, the arena handing out its ranges, and a vertex array reading it. */
    private static final class Page {
        final int layer;
        final int vertexBuffer;
        final int vertexArray;
        final BufferArena arena = new BufferArena(PAGE_VERTICES);

        Page(int layer, int offsetBuffer) {
            this.layer = layer;
            this.vertexBuffer = GL46C.glCreateBuffers();
            GL46C.glNamedBufferStorage(this.vertexBuffer, (long)PAGE_VERTICES * VertexLayout.STRIDE, GL46C.GL_DYNAMIC_STORAGE_BIT);
            this.vertexArray = VertexLayout.createTerrainVertexArray(this.vertexBuffer, offsetBuffer);
        }

        void delete() {
            GL46C.glDeleteVertexArrays(this.vertexArray);
            GL46C.glDeleteBuffers(this.vertexBuffer);
        }
    }

    /** The pages, by number; a page let go leaves a gap that the next page made fills. */
    private Page[] pages = new Page[8];
    private int pageCount;
    private final int offsetBuffer;
    private final int commandBuffer;
    // The draws being written, as added: page, first vertex, vertex count, and the corner's offset from the camera.
    private int[] drawPage = new int[1024];
    private int[] drawStart = new int[1024];
    private int[] drawCount = new int[1024];
    private float[] drawOffset = new float[1024 * 3];
    private int draws;
    // What was last sent: commands and offsets in native memory, in the order drawn, and the batches they make, each a
    // run of draws from one page, drawn with one call.
    private ByteBuffer commands;
    private ByteBuffer offsets;
    private int[] batchPage = new int[16];
    private int[] batchFirst = new int[16];
    private int[] batchCount = new int[16];
    private long[] batchVertices = new long[16];
    private int batches;
    private int sent;
    private int maxQuads;
    private long pagesMade;

    TerrainBuffer() {
        this.offsetBuffer = GL46C.glCreateBuffers();
        GL46C.glNamedBufferData(this.offsetBuffer, VertexLayout.SECTION_OFFSET_STRIDE * 1024L, GL46C.GL_STREAM_DRAW);
        this.commandBuffer = GL46C.glCreateBuffers();
        GL46C.glNamedBufferData(this.commandBuffer, COMMAND_BYTES * 1024L, GL46C.GL_STREAM_DRAW);
        this.commands = MemoryUtil.memAlloc(COMMAND_BYTES * 1024);
        this.offsets = MemoryUtil.memAlloc(VertexLayout.SECTION_OFFSET_STRIDE * 1024);
    }

    // ---------------------------------------------------------------- ranges

    /** A range's handle: its page in the high half, its first vertex in the page in the low. Never negative. */
    static long handle(int page, long start) {
        return (long)page << 32 | start;
    }

    static int pageOf(long handle) {
        return (int)(handle >>> 32);
    }

    static long startOf(long handle) {
        return handle & 0xFFFFFFFFL;
    }

    /**
     * Puts vertices of a layer (in {@link VertexLayout}, read from the buffer's position to its limit) on the card, in a
     * page of that layer's; returns the handle of where they went, for {@link #free} and the draws.
     */
    long upload(int layer, ByteBuffer data, int vertexCount) {
        if (vertexCount <= 0 || vertexCount > PAGE_VERTICES) {
            throw new IllegalArgumentException("Cannot put " + vertexCount + " terrain vertices in a page of " + PAGE_VERTICES);
        }

        // The fullest page with room, so that the others empty out and can be let go.
        int best = -1;
        long bestFree = Long.MAX_VALUE;
        for (int i = 0; i < this.pages.length; i++) {
            Page p = this.pages[i];
            if (p != null && p.layer == layer && p.arena.largestFree() >= vertexCount) {
                long free = p.arena.capacity() - p.arena.used();
                if (free < bestFree) {
                    best = i;
                    bestFree = free;
                }
            }
        }

        if (best < 0) {
            best = this.makePage(layer);
        }

        Page page = this.pages[best];
        long start = page.arena.allocate(vertexCount);
        if (start < 0L) {
            throw new IllegalStateException("No room for " + vertexCount + " terrain vertices in page " + best);
        }

        GL46C.glNamedBufferSubData(page.vertexBuffer, start * VertexLayout.STRIDE, data);
        FrameProfiler.upload((long)vertexCount * VertexLayout.STRIDE);
        this.maxQuads = Math.max(this.maxQuads, vertexCount / 4);
        return handle(best, start);
    }

    /** Gives back vertices uploaded earlier; their page stays, empty or not, for what comes next. */
    void free(long handle, int vertexCount) {
        this.pages[pageOf(handle)].arena.free(startOf(handle), vertexCount);
    }

    /**
     * Makes a layer's pages enough for this many vertices, now, and lets go of empty ones beyond that: when a grid is
     * made, where a pause is no surprise, rather than while the world is being drawn.
     */
    void reserve(int layer, long vertices) {
        int wanted = (int)Math.max(1L, (vertices + PAGE_VERTICES - 1) / PAGE_VERTICES);
        int have = this.pagesOf(layer);
        for (int i = 0; i < this.pages.length && have > wanted; i++) {
            Page p = this.pages[i];
            if (p != null && p.layer == layer && p.arena.used() == 0L) {
                p.delete();
                this.pages[i] = null;
                this.pageCount--;
                have--;
            }
        }

        while (have < wanted) {
            this.makePage(layer);
            have++;
        }

        RenderSystem.forgetBindings();
    }

    private int pagesOf(int layer) {
        int count = 0;
        for (Page p : this.pages) {
            if (p != null && p.layer == layer) {
                count++;
            }
        }

        return count;
    }

    private int makePage(int layer) {
        int slot = 0;
        while (slot < this.pages.length && this.pages[slot] != null) {
            slot++;
        }

        if (slot == this.pages.length) {
            this.pages = Arrays.copyOf(this.pages, this.pages.length * 2);
        }

        this.pages[slot] = new Page(layer, this.offsetBuffer);
        this.pageCount++;
        this.pagesMade++;
        return slot;
    }

    // ---------------------------------------------------------------- draws

    /** Starts writing a pass's draws. */
    void beginDraws() {
        this.draws = 0;
    }

    /** Adds a draw of vertices uploaded earlier (by their handle), at the given offset from the camera. */
    void addDraw(long handle, int vertexCount, float offsetX, float offsetY, float offsetZ) {
        int i = this.draws;
        if (i == this.drawPage.length) {
            int n = i * 2;
            this.drawPage = Arrays.copyOf(this.drawPage, n);
            this.drawStart = Arrays.copyOf(this.drawStart, n);
            this.drawCount = Arrays.copyOf(this.drawCount, n);
            this.drawOffset = Arrays.copyOf(this.drawOffset, n * 3);
        }

        this.drawPage[i] = pageOf(handle);
        this.drawStart[i] = (int)startOf(handle);
        this.drawCount[i] = vertexCount;
        this.drawOffset[i * 3] = offsetX;
        this.drawOffset[i * 3 + 1] = offsetY;
        this.drawOffset[i * 3 + 2] = offsetZ;
        this.draws = i + 1;
    }

    /**
     * Sends the pass's draws to the card, in fresh storage: in the order added (ordered), a call for each run of draws
     * from one page, or grouped by page, in the order added within each. Returns how many there are.
     */
    int sendDraws(boolean ordered) {
        this.batches = 0;
        this.sent = this.draws;
        int n = this.draws;
        if (n == 0) {
            return 0;
        }

        long commandBytes = (long)n * COMMAND_BYTES;
        long offsetBytes = (long)n * VertexLayout.SECTION_OFFSET_STRIDE;
        if (commandBytes > this.commands.capacity()) {
            int draws = this.commands.capacity() / COMMAND_BYTES;
            while (draws < n) {
                draws *= 2;
            }

            this.commands = MemoryUtil.memRealloc(this.commands, draws * COMMAND_BYTES);
            this.offsets = MemoryUtil.memRealloc(this.offsets, draws * VertexLayout.SECTION_OFFSET_STRIDE);
        }

        if (ordered) {
            for (int i = 0; i < n; i++) {
                int page = this.drawPage[i];
                if (this.batches == 0 || this.batchPage[this.batches - 1] != page) {
                    this.addBatch(page, i);
                }

                this.write(i, i, this.batches - 1);
            }
        } else {
            // Each page's draws together, the pages in order: counted, then each put in its page's next place.
            int[] next = new int[this.pages.length];
            int[] batchOf = new int[this.pages.length];
            for (int i = 0; i < n; i++) {
                next[this.drawPage[i]]++;
            }

            int first = 0;
            for (int p = 0; p < this.pages.length; p++) {
                int count = next[p];
                next[p] = first;
                if (count > 0) {
                    batchOf[p] = this.batches;
                    this.addBatch(p, first);
                    first += count;
                }
            }

            for (int i = 0; i < n; i++) {
                int page = this.drawPage[i];
                this.write(i, next[page]++, batchOf[page]);
            }
        }

        this.commands.limit((int)commandBytes).position(0);
        this.offsets.limit((int)offsetBytes).position(0);
        GL46C.glNamedBufferData(this.commandBuffer, this.commands, GL46C.GL_STREAM_DRAW);
        GL46C.glNamedBufferData(this.offsetBuffer, this.offsets, GL46C.GL_STREAM_DRAW);
        this.commands.clear();
        this.offsets.clear();
        FrameProfiler.upload(commandBytes + offsetBytes);
        QuadIndexBuffer.ensure(this.maxQuads);
        return n;
    }

    /**
     * Writes draw i's command and offset into place slot of what is sent (its instance is its slot, which picks its
     * offset), counted in the given batch.
     */
    private void write(int i, int slot, int batch) {
        long c = MemoryUtil.memAddress0(this.commands) + (long)slot * COMMAND_BYTES;
        MemoryUtil.memPutInt(c, this.drawCount[i] / 4 * 6);
        MemoryUtil.memPutInt(c + 4L, 1);
        MemoryUtil.memPutInt(c + 8L, 0);
        MemoryUtil.memPutInt(c + 12L, this.drawStart[i]);
        MemoryUtil.memPutInt(c + 16L, slot);
        long o = MemoryUtil.memAddress0(this.offsets) + (long)slot * VertexLayout.SECTION_OFFSET_STRIDE;
        MemoryUtil.memPutFloat(o, this.drawOffset[i * 3]);
        MemoryUtil.memPutFloat(o + 4L, this.drawOffset[i * 3 + 1]);
        MemoryUtil.memPutFloat(o + 8L, this.drawOffset[i * 3 + 2]);
        this.batchCount[batch]++;
        this.batchVertices[batch] += this.drawCount[i];
    }

    private void addBatch(int page, int first) {
        if (this.batches == this.batchPage.length) {
            int n = this.batches * 2;
            this.batchPage = Arrays.copyOf(this.batchPage, n);
            this.batchFirst = Arrays.copyOf(this.batchFirst, n);
            this.batchCount = Arrays.copyOf(this.batchCount, n);
            this.batchVertices = Arrays.copyOf(this.batchVertices, n);
        }

        this.batchPage[this.batches] = page;
        this.batchFirst[this.batches] = first;
        this.batchCount[this.batches] = 0;
        this.batchVertices[this.batches] = 0L;
        this.batches++;
    }

    /** Draws what was last sent, with the current state: the pass's terrain, or the shadow map's. */
    void draw() {
        for (int b = 0; b < this.batches; b++) {
            Page page = this.pages[this.batchPage[b]];
            if (page == null) {
                // Let go since it was sent (nothing of it is left to draw).
                continue;
            }

            RenderSystem.drawTerrain(page.vertexArray, this.commandBuffer, (long)this.batchFirst[b] * COMMAND_BYTES,
                this.batchCount[b], this.batchVertices[b]);
        }
    }

    // ---------------------------------------------------------------- for the debug screen and the tests

    /** How many draws were last sent. */
    int draws() {
        return this.sent;
    }

    /** How many calls drawing what was last sent takes. */
    int batches() {
        return this.batches;
    }

    int pages() {
        return this.pageCount;
    }

    long pagesMade() {
        return this.pagesMade;
    }

    long usedVertices() {
        long used = 0L;
        for (Page p : this.pages) {
            if (p != null) {
                used += p.arena.used();
            }
        }

        return used;
    }

    int ranges() {
        int ranges = 0;
        for (Page p : this.pages) {
            if (p != null) {
                ranges += p.arena.ranges();
            }
        }

        return ranges;
    }

    int freeRanges() {
        int free = 0;
        for (Page p : this.pages) {
            if (p != null) {
                free += p.arena.freeRanges();
            }
        }

        return free;
    }

    /** Checks every page's arena; throws if one is inconsistent. */
    void verify() {
        for (Page p : this.pages) {
            if (p != null) {
                p.arena.verify();
            }
        }
    }

    /** Gives back everything on the card and off it. */
    void delete() {
        for (int i = 0; i < this.pages.length; i++) {
            if (this.pages[i] != null) {
                this.pages[i].delete();
                this.pages[i] = null;
            }
        }

        this.pageCount = 0;
        GL46C.glDeleteBuffers(this.offsetBuffer);
        GL46C.glDeleteBuffers(this.commandBuffer);
        RenderSystem.forgetBindings();
        MemoryUtil.memFree(this.commands);
        MemoryUtil.memFree(this.offsets);
    }
}
