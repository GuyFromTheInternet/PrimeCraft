package net.minecraft.world.level.pathfinder;

import net.minecraft.world.entity.Entity;
import net.minecraft.world.phys.Vec3;

public class Path {
    private final Node[] nodes;
    public final int length;
    private int pos;

    public Path(Node[] nodes) {
        this.nodes = nodes;
        this.length = nodes.length;
    }

    public void next() {
        this.pos++;
    }

    public boolean isDone() {
        return this.pos >= this.nodes.length;
    }

    public Node last() {
        return this.length > 0 ? this.nodes[this.length - 1] : null;
    }

    public Vec3 current(Entity e) {
        double x = this.nodes[this.pos].x + (int)(e.bbWidth + 1.0F) * 0.5;
        double y = this.nodes[this.pos].y;
        double z = this.nodes[this.pos].z + (int)(e.bbWidth + 1.0F) * 0.5;
        return Vec3.newTemp(x, y, z);
    }
}
