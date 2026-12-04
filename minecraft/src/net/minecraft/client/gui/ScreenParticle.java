package net.minecraft.client.gui;

import java.util.Random;

public class ScreenParticle {
    private static Random random = new Random();
    public double x;
    public double y;
    public double xo;
    public double yo;
    public double xa;
    public double ya;
    public double friction;
    public boolean removed;
    public int age;
    public int lifetime;
    public double r;
    public double g;
    public double b;
    public double a;
    public double ro;
    public double go;
    public double bo;
    public double ao;

    public void tick(ScreenParticleEngine screenParticleEngine) {
        this.x = this.x + this.xa;
        this.y = this.y + this.ya;
        this.xa = this.xa * this.friction;
        this.ya = this.ya * this.friction;
        this.ya += 0.1;
        if (++this.age > this.lifetime) {
            this.remove();
        }

        this.a = 2.0 - (double)this.age / this.lifetime * 2.0;
        if (this.a > 1.0) {
            this.a = 1.0;
        }

        this.a = this.a * this.a;
        this.a *= 0.5;
    }

    public void saveOld() {
        this.ro = this.r;
        this.go = this.g;
        this.bo = this.b;
        this.ao = this.a;
        this.xo = this.x;
        this.yo = this.y;
    }

    public void remove() {
        this.removed = true;
    }
}
