package net.minecraft.world.level;

public class TickNextTickData implements Comparable<TickNextTickData> {
    private static long C = 0L;
    public int x;
    public int y;
    public int z;
    public int tileId;
    public long delay;
    private long c = C++;

    public TickNextTickData(int x, int y, int z, int tileId) {
        this.x = x;
        this.y = y;
        this.z = z;
        this.tileId = tileId;
    }

    public boolean equals(Object that) {
        if (!(that instanceof TickNextTickData)) {
            return false;
        }

        TickNextTickData tickNextTickData = (TickNextTickData)that;
        return this.x == tickNextTickData.x && this.y == tickNextTickData.y && this.z == tickNextTickData.z && this.tileId == tickNextTickData.tileId;
    }

    public int hashCode() {
        return (this.x * 128 * 1024 + this.z * 128 + this.y) * 256 + this.tileId;
    }

    public TickNextTickData delay(long delay) {
        this.delay = delay;
        return this;
    }

    public int compareTo(TickNextTickData that) {
        if (this.delay < that.delay) {
            return -1;
        } else if (this.delay > that.delay) {
            return 1;
        } else if (this.c < that.c) {
            return -1;
        } else {
            return this.c > that.c ? 1 : 0;
        }
    }
}
