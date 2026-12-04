package net.minecraft;

public class Pos implements Comparable<Pos> {
    public int x;
    public int y;
    public int z;

    public Pos() {
    }

    public Pos(int x, int y, int z) {
        this.x = x;
        this.y = y;
        this.z = z;
    }

    public Pos(Pos position) {
        this.x = position.x;
        this.y = position.y;
        this.z = position.z;
    }

    public boolean equals(Object that) {
        if (!(that instanceof Pos)) {
            return false;
        }

        Pos pos = (Pos)that;
        return this.x == pos.x && this.y == pos.y && this.z == pos.z;
    }

    public int hashCode() {
        return this.x + this.z << 8 + this.y << 16;
    }

    public int compareTo(Pos pos) {
        if (this.y == pos.y) {
            return this.z == pos.z ? this.x - pos.x : this.z - pos.z;
        } else {
            return this.y - pos.y;
        }
    }

    public double distanceTo(int x, int y, int z) {
        int xd = this.x - x;
        int yd = this.y - y;
        int zd = this.z - z;
        return Math.sqrt(xd * xd + yd * yd + zd * zd);
    }
}
