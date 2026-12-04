package net.minecraft.client.renderer.texture;

/**
 * A mirror image of another icon. Used where a block shows a texture mirrored, such as a door that opens the other
 * way, so the mirroring is a property of the icon rather than a special case in the renderer.
 */
public class FlippedIcon implements Icon {
    private final Icon icon;
    private final boolean flipU;
    private final boolean flipV;

    public FlippedIcon(Icon icon, boolean flipU, boolean flipV) {
        this.icon = icon;
        this.flipU = flipU;
        this.flipV = flipV;
    }

    @Override
    public String getName() {
        return this.icon.getName();
    }

    @Override
    public int getWidth() {
        return this.icon.getWidth();
    }

    @Override
    public int getHeight() {
        return this.icon.getHeight();
    }

    @Override
    public float getU0() {
        return this.flipU ? this.icon.getU1() : this.icon.getU0();
    }

    @Override
    public float getU1() {
        return this.flipU ? this.icon.getU0() : this.icon.getU1();
    }

    @Override
    public float getV0() {
        return this.flipV ? this.icon.getV1() : this.icon.getV0();
    }

    @Override
    public float getV1() {
        return this.flipV ? this.icon.getV0() : this.icon.getV1();
    }

    @Override
    public float getU(double offset) {
        return this.icon.getU(this.flipU ? 16.0 - offset : offset);
    }

    @Override
    public float getV(double offset) {
        return this.icon.getV(this.flipV ? 16.0 - offset : offset);
    }
}
