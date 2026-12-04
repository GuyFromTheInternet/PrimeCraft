package net.minecraft.world.level.pathfinder;

import util.Mth;

public class Node {
    public final int x;
    public final int y;
    public final int z;
    private final int hash;
    int heapIdx = -1;
    float g;
    float h;
    float f;
    Node cameFrom;
    public boolean closed = false;

    public Node(int x, int y, int z) {
        this.x = x;
        this.y = y;
        this.z = z;
        this.hash = createHash(x, y, z);
    }

    public static int createHash(int x, int y, int z) {
        return y & 0xFF | (x & 32767) << 8 | (z & 32767) << 24 | (x < 0 ? Integer.MIN_VALUE : 0) | (z < 0 ? 32768 : 0);
    }

    public float distanceTo(Node to) {
        float xd = to.x - this.x;
        float yd = to.y - this.y;
        float zd = to.z - this.z;
        return Mth.sqrt(xd * xd + yd * yd + zd * zd);
    }

    public boolean equals(Object that) {
        if (!(that instanceof Node)) {
            return false;
        }

        Node fstNode = (Node)that;
        return this.hash == fstNode.hash && this.x == fstNode.x && this.y == fstNode.y && this.z == fstNode.z;
    }

    public int hashCode() {
        return this.hash;
    }

    public boolean inOpenSet() {
        return this.heapIdx >= 0;
    }

    public String toString() {
        return this.x + ", " + this.y + ", " + this.z;
    }
}
