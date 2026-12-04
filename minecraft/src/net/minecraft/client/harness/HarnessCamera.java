package net.minecraft.client.harness;

import net.minecraft.world.entity.Mob;
import net.minecraft.world.level.Level;

/**
 * A free camera: the game renders from this entity when it is the camera target, so the view can be placed anywhere
 * at any angle while the player stays where it is (and is drawn like any other entity). It is never added to the level,
 * so nothing ticks, collides with or targets it. Its y is the eye height itself.
 */
public class HarnessCamera extends Mob {
    public HarnessCamera(Level level) {
        super(level);
        this.heightOffset = 1.62F;
        this.health = 20;
        this.noPhysics = true;
    }

    /** Places the eye at (x, y, z) looking along yaw and pitch (degrees, as for the player), with no motion blur. */
    public void place(double x, double y, double z, float yaw, float pitch) {
        this.xo = this.xOld = this.x = x;
        this.yo = this.yOld = this.y = y;
        this.zo = this.zOld = this.z = z;
        this.yRotO = this.yRot = yaw;
        this.xRotO = this.xRot = pitch;
        this.yBodyRotO = this.yBodyRot = yaw;
        this.setPos(x, y, z);
    }

    public float getHeadHeight() {
        return 0.0F;
    }

    public void tick() {
    }

    public boolean isPickable() {
        return false;
    }

    public boolean isPushable() {
        return false;
    }
}
