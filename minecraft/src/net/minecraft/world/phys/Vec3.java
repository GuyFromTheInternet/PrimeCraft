package net.minecraft.world.phys;

import java.util.ArrayList;
import java.util.List;
import util.Mth;

public class Vec3 {
    private static List<Vec3> pool = new ArrayList<>();
    private static int poolPointer = 0;
    public double x;
    public double y;
    public double z;

    public static Vec3 newPermanent(double x, double y, double z) {
        return new Vec3(x, y, z);
    }

    public static void clearPool() {
        pool.clear();
        poolPointer = 0;
    }

    public static void resetPool() {
        poolPointer = 0;
    }

    public static Vec3 newTemp(double x, double y, double z) {
        if (poolPointer >= pool.size()) {
            pool.add(newPermanent(0.0, 0.0, 0.0));
        }

        return pool.get(poolPointer++).set(x, y, z);
    }

    private Vec3(double x, double y, double z) {
        if (x == -0.0) {
            x = 0.0;
        }

        if (y == -0.0) {
            y = 0.0;
        }

        if (z == -0.0) {
            z = 0.0;
        }

        this.x = x;
        this.y = y;
        this.z = z;
    }

    private Vec3 set(double x, double y, double z) {
        this.x = x;
        this.y = y;
        this.z = z;
        return this;
    }

    public Vec3 vectorTo(Vec3 p) {
        return newTemp(p.x - this.x, p.y - this.y, p.z - this.z);
    }

    public Vec3 normalize() {
        double dist = Mth.sqrt(this.x * this.x + this.y * this.y + this.z * this.z);
        return dist < 1.0E-4 ? newTemp(0.0, 0.0, 0.0) : newTemp(this.x / dist, this.y / dist, this.z / dist);
    }

    public Vec3 cross(Vec3 p) {
        return newTemp(this.y * p.z - this.z * p.y, this.z * p.x - this.x * p.z, this.x * p.y - this.y * p.x);
    }

    public Vec3 add(double x, double y, double z) {
        return newTemp(this.x + x, this.y + y, this.z + z);
    }

    public double distanceTo(Vec3 p) {
        double xd = p.x - this.x;
        double yd = p.y - this.y;
        double zd = p.z - this.z;
        return Mth.sqrt(xd * xd + yd * yd + zd * zd);
    }

    public double distanceToSqr(Vec3 p) {
        double xd = p.x - this.x;
        double yd = p.y - this.y;
        double zd = p.z - this.z;
        return xd * xd + yd * yd + zd * zd;
    }

    public double distanceToSqr(double x2, double y2, double z2) {
        double xd = x2 - this.x;
        double yd = y2 - this.y;
        double zd = z2 - this.z;
        return xd * xd + yd * yd + zd * zd;
    }

    public double length() {
        return Mth.sqrt(this.x * this.x + this.y * this.y + this.z * this.z);
    }

    public Vec3 clipX(Vec3 b, double xt) {
        double xd = b.x - this.x;
        double yd = b.y - this.y;
        double zd = b.z - this.z;
        if (xd * xd < 1.0E-7F) {
            return null;
        }

        double d = (xt - this.x) / xd;
        return !(d < 0.0) && !(d > 1.0) ? newTemp(this.x + xd * d, this.y + yd * d, this.z + zd * d) : null;
    }

    public Vec3 clipY(Vec3 b, double yt) {
        double xd = b.x - this.x;
        double yd = b.y - this.y;
        double zd = b.z - this.z;
        if (yd * yd < 1.0E-7F) {
            return null;
        }

        double d = (yt - this.y) / yd;
        return !(d < 0.0) && !(d > 1.0) ? newTemp(this.x + xd * d, this.y + yd * d, this.z + zd * d) : null;
    }

    public Vec3 clipZ(Vec3 b, double zt) {
        double xd = b.x - this.x;
        double yd = b.y - this.y;
        double zd = b.z - this.z;
        if (zd * zd < 1.0E-7F) {
            return null;
        }

        double d = (zt - this.z) / zd;
        return !(d < 0.0) && !(d > 1.0) ? newTemp(this.x + xd * d, this.y + yd * d, this.z + zd * d) : null;
    }

    public String toString() {
        return "(" + this.x + ", " + this.y + ", " + this.z + ")";
    }

    public void xRot(float degs) {
        float cosv = Mth.cos(degs);
        float sinv = Mth.sin(degs);
        double xx = this.x;
        double yy = this.y * cosv + this.z * sinv;
        double zz = this.z * cosv - this.y * sinv;
        this.x = xx;
        this.y = yy;
        this.z = zz;
    }

    public void yRot(float degs) {
        float cosv = Mth.cos(degs);
        float sinv = Mth.sin(degs);
        double xx = this.x * cosv + this.z * sinv;
        double yy = this.y;
        double zz = this.z * cosv - this.x * sinv;
        this.x = xx;
        this.y = yy;
        this.z = zz;
    }
}
