package net.minecraft.client;

public class Timer {
    public float ticksPerSecond;
    private double lastTime;
    public int ticks;
    public float a;
    public float timeScale = 1.0F;
    public float passedTime = 0.0F;
    private long lastMs;
    private long lastMsSysTime;
    private long passedMs;
    private double adjustTime = 1.0;

    public Timer(float ticksPerSecond) {
        this.ticksPerSecond = ticksPerSecond;
        this.lastMs = System.currentTimeMillis();
        this.lastMsSysTime = System.nanoTime() / 1000000L;
    }

    public void advanceTime() {
        long nowMs = System.currentTimeMillis();
        long passedMs = nowMs - this.lastMs;
        long msSysTime = System.nanoTime() / 1000000L;
        double now = msSysTime / 1000.0;
        if (passedMs > 1000L) {
            this.lastTime = now;
        } else if (passedMs < 0L) {
            this.lastTime = now;
        } else {
            this.passedMs += passedMs;
            if (this.passedMs > 1000L) {
                long passedMsSysTime = msSysTime - this.lastMsSysTime;
                double adjustTimeT = (double)this.passedMs / passedMsSysTime;
                this.adjustTime = this.adjustTime + (adjustTimeT - this.adjustTime) * 0.2F;
                this.lastMsSysTime = msSysTime;
                this.passedMs = 0L;
            }

            if (this.passedMs < 0L) {
                this.lastMsSysTime = msSysTime;
            }
        }

        this.lastMs = nowMs;
        double passedSeconds = (now - this.lastTime) * this.adjustTime;
        this.lastTime = now;
        if (passedSeconds < 0.0) {
            passedSeconds = 0.0;
        }

        if (passedSeconds > 1.0) {
            passedSeconds = 1.0;
        }

        this.passedTime = (float)(this.passedTime + passedSeconds * this.timeScale * this.ticksPerSecond);
        this.ticks = (int)this.passedTime;
        this.passedTime = this.passedTime - this.ticks;
        if (this.ticks > 10) {
            this.ticks = 10;
        }

        this.a = this.passedTime;
    }
}
