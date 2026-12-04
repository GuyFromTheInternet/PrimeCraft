package net.minecraft.client.renderer.culling;

import net.minecraft.world.phys.AABB;

public interface Culler {
    boolean isVisible(AABB bb);

    void prepare(double xOff, double yOff, double zOff);
}
