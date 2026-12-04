package net.minecraft.client.renderer;

import java.util.Comparator;
import net.minecraft.world.entity.Entity;

public class DistanceChunkSorter implements Comparator<Chunk> {
    private double xOff;
    private double yOff;
    private double zOff;

    public DistanceChunkSorter(Entity player) {
        this.xOff = -player.x;
        this.yOff = -player.y;
        this.zOff = -player.z;
    }

    public int compare(Chunk c0, Chunk c1) {
        double xd0 = c0.xm + this.xOff;
        double yd0 = c0.ym + this.yOff;
        double zd0 = c0.zm + this.zOff;
        double xd1 = c1.xm + this.xOff;
        double yd1 = c1.ym + this.yOff;
        double zd1 = c1.zm + this.zOff;
        return (int)((xd0 * xd0 + yd0 * yd0 + zd0 * zd0 - (xd1 * xd1 + yd1 * yd1 + zd1 * zd1)) * 1024.0);
    }
}
