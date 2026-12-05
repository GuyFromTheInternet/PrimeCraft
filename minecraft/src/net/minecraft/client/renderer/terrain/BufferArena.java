package net.minecraft.client.renderer.terrain;

import java.util.Map;
import java.util.TreeMap;
import java.util.TreeSet;

/**
 * Hands out ranges of a buffer, in whole units (vertices, for the terrain), and takes them back: the bookkeeping only,
 * with no buffer of its own. Each request gets the smallest free range that fits it (best fit), from that range's start;
 * a range given back joins the free ranges either side of it, so the free space never splits into pieces that need not
 * be apart.
 *
 * <p>Free ranges are kept twice: by where they start, to find the neighbours of one given back, and by size, to find
 * the best fit, both in logarithmic time. Sizes and offsets must stay below 2^31.
 */
public final class BufferArena {
    /** Free ranges by start, to their sizes. */
    private final TreeMap<Long, Long> freeByOffset = new TreeMap<>();
    /** The same free ranges as size << 32 | start, so the first at or above a size is the best fit. */
    private final TreeSet<Long> freeBySize = new TreeSet<>();
    private long capacity;
    private long used;
    private int ranges;

    public BufferArena(long capacity) {
        if (capacity < 0 || capacity >= 1L << 31) {
            throw new IllegalArgumentException("capacity " + capacity);
        }

        this.capacity = capacity;
        if (capacity > 0) {
            this.addFree(0, capacity);
        }
    }

    /** The start of a newly taken range of the given size, or -1 if no free range is big enough. */
    public long allocate(long size) {
        if (size <= 0 || size >= 1L << 31) {
            throw new IllegalArgumentException("size " + size);
        }

        Long fit = this.freeBySize.ceiling(size << 32);
        if (fit == null) {
            return -1L;
        }

        long rangeSize = fit >>> 32;
        long start = fit & 0xFFFFFFFFL;
        this.removeFree(start, rangeSize);
        if (rangeSize > size) {
            this.addFree(start + size, rangeSize - size);
        }

        this.used += size;
        this.ranges++;
        return start;
    }

    /** Gives back a range taken earlier, of the size it was taken with. */
    public void free(long start, long size) {
        if (start < 0 || size <= 0 || start + size > this.capacity) {
            throw new IllegalArgumentException("free " + start + "+" + size + " in " + this.capacity);
        }

        long end = start + size;
        Map.Entry<Long, Long> before = this.freeByOffset.floorEntry(start);
        if (before != null && before.getKey() + before.getValue() > start) {
            throw new IllegalStateException("range " + start + "+" + size + " overlaps free range " + before.getKey() + "+" + before.getValue());
        }

        Map.Entry<Long, Long> after = this.freeByOffset.ceilingEntry(start);
        if (after != null && after.getKey() < end) {
            throw new IllegalStateException("range " + start + "+" + size + " overlaps free range " + after.getKey() + "+" + after.getValue());
        }

        this.used -= size;
        this.ranges--;
        long newStart = start;
        long newSize = size;
        if (before != null && before.getKey() + before.getValue() == start) {
            this.removeFree(before.getKey(), before.getValue());
            newStart = before.getKey();
            newSize += before.getValue();
        }

        if (after != null && after.getKey() == end) {
            this.removeFree(after.getKey(), after.getValue());
            newSize += after.getValue();
        }

        this.addFree(newStart, newSize);
    }

    /** Makes the arena bigger: the new space joins the free range at the end, if there is one. */
    public void grow(long newCapacity) {
        if (newCapacity < this.capacity || newCapacity >= 1L << 31) {
            throw new IllegalArgumentException("grow from " + this.capacity + " to " + newCapacity);
        }

        long added = newCapacity - this.capacity;
        if (added == 0) {
            return;
        }

        long start = this.capacity;
        long size = added;
        Map.Entry<Long, Long> last = this.freeByOffset.lastEntry();
        if (last != null && last.getKey() + last.getValue() == this.capacity) {
            this.removeFree(last.getKey(), last.getValue());
            start = last.getKey();
            size += last.getValue();
        }

        this.capacity = newCapacity;
        this.addFree(start, size);
    }

    public long capacity() {
        return this.capacity;
    }

    /** How much is taken. */
    public long used() {
        return this.used;
    }

    /** How many ranges are taken. */
    public int ranges() {
        return this.ranges;
    }

    /** The biggest range that could be taken now. */
    public long largestFree() {
        return this.freeBySize.isEmpty() ? 0L : this.freeBySize.last() >>> 32;
    }

    /** How many free ranges the free space is in. */
    public int freeRanges() {
        return this.freeByOffset.size();
    }

    /**
     * Checks the bookkeeping against itself: both indexes alike, no free ranges touching or overlapping, the free and
     * taken space adding up to the capacity. Throws if not; for tests.
     */
    public void verify() {
        if (this.freeByOffset.size() != this.freeBySize.size()) {
            throw new IllegalStateException("free indexes differ in size: " + this.freeByOffset.size() + " vs " + this.freeBySize.size());
        }

        long free = 0;
        long lastEnd = -1;
        for (Map.Entry<Long, Long> e : this.freeByOffset.entrySet()) {
            long start = e.getKey();
            long size = e.getValue();
            if (size <= 0) {
                throw new IllegalStateException("empty free range at " + start);
            }

            if (start <= lastEnd) {
                throw new IllegalStateException("free ranges touch or overlap at " + start);
            }

            if (!this.freeBySize.contains(size << 32 | start)) {
                throw new IllegalStateException("free range " + start + "+" + size + " missing from the size index");
            }

            lastEnd = start + size;
            free += size;
        }

        if (lastEnd > this.capacity) {
            throw new IllegalStateException("free range runs past the end");
        }

        if (free + this.used != this.capacity) {
            throw new IllegalStateException("free " + free + " + used " + this.used + " != capacity " + this.capacity);
        }
    }

    private void addFree(long start, long size) {
        this.freeByOffset.put(start, size);
        this.freeBySize.add(size << 32 | start);
    }

    private void removeFree(long start, long size) {
        this.freeByOffset.remove(start);
        this.freeBySize.remove(size << 32 | start);
    }
}
