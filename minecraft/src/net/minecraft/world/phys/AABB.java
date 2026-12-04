package net.minecraft.world.phys;

import java.util.ArrayList;
import java.util.List;

public class AABB {
    private static List<AABB> pool = new ArrayList<>();
    private static int poolPointer = 0;
    public double x0;
    public double y0;
    public double z0;
    public double x1;
    public double y1;
    public double z1;

    public static AABB newPermanent(double x0, double y0, double a, double b, double c, double d) {
        return new AABB(x0, y0, a, b, c, d);
    }

    public static void clearPool() {
        pool.clear();
        poolPointer = 0;
    }

    public static void resetPool() {
        poolPointer = 0;
    }

    public static AABB newTemp(double x0, double y0, double z0, double x1, double y1, double z1) {
        if (poolPointer >= pool.size()) {
            pool.add(newPermanent(0.0, 0.0, 0.0, 0.0, 0.0, 0.0));
        }

        return pool.get(poolPointer++).set(x0, y0, z0, x1, y1, z1);
    }

    private AABB(double x0, double y0, double z0, double x1, double y1, double z1) {
        this.x0 = x0;
        this.y0 = y0;
        this.z0 = z0;
        this.x1 = x1;
        this.y1 = y1;
        this.z1 = z1;
    }

    public AABB set(double x0, double y0, double z0, double x1, double y1, double z1) {
        this.x0 = x0;
        this.y0 = y0;
        this.z0 = z0;
        this.x1 = x1;
        this.y1 = y1;
        this.z1 = z1;
        return this;
    }

    public AABB expand(double xa, double ya, double za) {
        double x0 = this.x0;
        double y0 = this.y0;
        double z0 = this.z0;
        double x1 = this.x1;
        double y1 = this.y1;
        double z1 = this.z1;
        if (xa < 0.0) {
            x0 += xa;
        }

        if (xa > 0.0) {
            x1 += xa;
        }

        if (ya < 0.0) {
            y0 += ya;
        }

        if (ya > 0.0) {
            y1 += ya;
        }

        if (za < 0.0) {
            z0 += za;
        }

        if (za > 0.0) {
            z1 += za;
        }

        return newTemp(x0, y0, z0, x1, y1, z1);
    }

    public AABB grow(double xa, double ya, double za) {
        double x0 = this.x0 - xa;
        double y0 = this.y0 - ya;
        double z0 = this.z0 - za;
        double x1 = this.x1 + xa;
        double y1 = this.y1 + ya;
        double z1 = this.z1 + za;
        return newTemp(x0, y0, z0, x1, y1, z1);
    }

    public AABB cloneMove(double xa, double ya, double za) {
        return newTemp(this.x0 + xa, this.y0 + ya, this.z0 + za, this.x1 + xa, this.y1 + ya, this.z1 + za);
    }

    public double clipXCollide(AABB c, double xa) {
        if (c.y1 <= this.y0 || c.y0 >= this.y1) {
            return xa;
        }

        if (!(c.z1 <= this.z0) && !(c.z0 >= this.z1)) {
            if (xa > 0.0 && c.x1 <= this.x0) {
                double max = this.x0 - c.x1;
                if (max < xa) {
                    xa = max;
                }
            }

            if (xa < 0.0 && c.x0 >= this.x1) {
                double max = this.x1 - c.x0;
                if (max > xa) {
                    xa = max;
                }
            }

            return xa;
        } else {
            return xa;
        }
    }

    public double clipYCollide(AABB c, double ya) {
        if (c.x1 <= this.x0 || c.x0 >= this.x1) {
            return ya;
        }

        if (!(c.z1 <= this.z0) && !(c.z0 >= this.z1)) {
            if (ya > 0.0 && c.y1 <= this.y0) {
                double max = this.y0 - c.y1;
                if (max < ya) {
                    ya = max;
                }
            }

            if (ya < 0.0 && c.y0 >= this.y1) {
                double max = this.y1 - c.y0;
                if (max > ya) {
                    ya = max;
                }
            }

            return ya;
        } else {
            return ya;
        }
    }

    public double clipZCollide(AABB c, double za) {
        if (c.x1 <= this.x0 || c.x0 >= this.x1) {
            return za;
        }

        if (!(c.y1 <= this.y0) && !(c.y0 >= this.y1)) {
            if (za > 0.0 && c.z1 <= this.z0) {
                double max = this.z0 - c.z1;
                if (max < za) {
                    za = max;
                }
            }

            if (za < 0.0 && c.z0 >= this.z1) {
                double max = this.z1 - c.z0;
                if (max > za) {
                    za = max;
                }
            }

            return za;
        } else {
            return za;
        }
    }

    public boolean intersects(AABB c) {
        if (c.x1 <= this.x0 || c.x0 >= this.x1) {
            return false;
        } else {
            return c.y1 <= this.y0 || c.y0 >= this.y1 ? false : !(c.z1 <= this.z0) && !(c.z0 >= this.z1);
        }
    }

    public AABB move(double xa, double ya, double za) {
        this.x0 += xa;
        this.y0 += ya;
        this.z0 += za;
        this.x1 += xa;
        this.y1 += ya;
        this.z1 += za;
        return this;
    }

    public boolean contains(Vec3 p) {
        if (p.x <= this.x0 || p.x >= this.x1) {
            return false;
        } else {
            return p.y <= this.y0 || p.y >= this.y1 ? false : !(p.z <= this.z0) && !(p.z >= this.z1);
        }
    }

    public double getSize() {
        double xs = this.x1 - this.x0;
        double ys = this.y1 - this.y0;
        double zs = this.z1 - this.z0;
        return (xs + ys + zs) / 3.0;
    }

    public AABB shrink(double xa, double ya, double za) {
        double x0 = this.x0 + xa;
        double y0 = this.y0 + ya;
        double z0 = this.z0 + za;
        double x1 = this.x1 - xa;
        double y1 = this.y1 - ya;
        double z1 = this.z1 - za;
        return newTemp(x0, y0, z0, x1, y1, z1);
    }

    public AABB copy() {
        return newTemp(this.x0, this.y0, this.z0, this.x1, this.y1, this.z1);
    }

    public HitResult clip(Vec3 a, Vec3 b) {
        Vec3 xh0 = a.clipX(b, this.x0);
        Vec3 xh1 = a.clipX(b, this.x1);
        Vec3 yh0 = a.clipY(b, this.y0);
        Vec3 yh1 = a.clipY(b, this.y1);
        Vec3 zh0 = a.clipZ(b, this.z0);
        Vec3 zh1 = a.clipZ(b, this.z1);
        if (!this.containsX(xh0)) {
            xh0 = null;
        }

        if (!this.containsX(xh1)) {
            xh1 = null;
        }

        if (!this.containsY(yh0)) {
            yh0 = null;
        }

        if (!this.containsY(yh1)) {
            yh1 = null;
        }

        if (!this.containsZ(zh0)) {
            zh0 = null;
        }

        if (!this.containsZ(zh1)) {
            zh1 = null;
        }

        Vec3 closest = null;
        if (xh0 != null && (closest == null || a.distanceToSqr(xh0) < a.distanceToSqr(closest))) {
            closest = xh0;
        }

        if (xh1 != null && (closest == null || a.distanceToSqr(xh1) < a.distanceToSqr(closest))) {
            closest = xh1;
        }

        if (yh0 != null && (closest == null || a.distanceToSqr(yh0) < a.distanceToSqr(closest))) {
            closest = yh0;
        }

        if (yh1 != null && (closest == null || a.distanceToSqr(yh1) < a.distanceToSqr(closest))) {
            closest = yh1;
        }

        if (zh0 != null && (closest == null || a.distanceToSqr(zh0) < a.distanceToSqr(closest))) {
            closest = zh0;
        }

        if (zh1 != null && (closest == null || a.distanceToSqr(zh1) < a.distanceToSqr(closest))) {
            closest = zh1;
        }

        if (closest == null) {
            return null;
        }

        byte face = -1;
        if (closest == xh0) {
            face = 4;
        }

        if (closest == xh1) {
            face = 5;
        }

        if (closest == yh0) {
            face = 0;
        }

        if (closest == yh1) {
            face = 1;
        }

        if (closest == zh0) {
            face = 2;
        }

        if (closest == zh1) {
            face = 3;
        }

        return new HitResult(0, 0, 0, face, closest);
    }

    private boolean containsX(Vec3 v) {
        return v == null ? false : v.y >= this.y0 && v.y <= this.y1 && v.z >= this.z0 && v.z <= this.z1;
    }

    private boolean containsY(Vec3 v) {
        return v == null ? false : v.x >= this.x0 && v.x <= this.x1 && v.z >= this.z0 && v.z <= this.z1;
    }

    private boolean containsZ(Vec3 v) {
        return v == null ? false : v.x >= this.x0 && v.x <= this.x1 && v.y >= this.y0 && v.y <= this.y1;
    }

    public void set(AABB b) {
        this.x0 = b.x0;
        this.y0 = b.y0;
        this.z0 = b.z0;
        this.x1 = b.x1;
        this.y1 = b.y1;
        this.z1 = b.z1;
    }

    public String toString() {
        return "box[" + this.x0 + ", " + this.y0 + ", " + this.z0 + " -> " + this.x1 + ", " + this.y1 + ", " + this.z1 + "]";
    }
}
