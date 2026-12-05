package net.minecraft.client;

import net.minecraft.client.platform.Mouse;

/** Steers the camera with the mouse: holds the cursor while playing and reads how far it moved each frame. */
public class MouseHandler {
    /** Movement since the last poll in pixels, positive to the right. */
    public float xd;
    /** Movement since the last poll in pixels, positive upwards. */
    public float yd;

    public void grab() {
        Mouse.setGrabbed(true);
        this.xd = 0.0F;
        this.yd = 0.0F;
    }

    public void release() {
        Mouse.setGrabbed(false);
    }

    public void poll() {
        this.xd = Mouse.getDX();
        this.yd = -Mouse.getDY();
    }
}
