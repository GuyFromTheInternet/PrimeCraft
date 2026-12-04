package net.minecraft.client.renderer.texture;

/**
 * A rectangular region of a texture atlas that one block face (or other piece of geometry) is textured with.
 *
 * <p>Renderers never deal in absolute atlas coordinates. They address an icon in the same 0..16 "texel" space the
 * old 16x16 terrain.png tiles used, so {@code getU(0)} is the left edge of the icon, {@code getU(16)} its right
 * edge and {@code getU(8)} its centre, whatever the real pixel size of the texture is (16, 32, 128, ...).
 */
public interface Icon {
    /** The texture's name, e.g. {@code "stone"}, which is also its file name under the atlas base path. */
    String getName();

    /** Width of the icon's image in pixels. */
    int getWidth();

    /** Height of the icon's image in pixels. */
    int getHeight();

    float getU0();

    float getU1();

    float getV0();

    float getV1();

    /** The U coordinate at {@code offset} sixteenths across the icon (0 = left edge, 16 = right edge). */
    float getU(double offset);

    /** The V coordinate at {@code offset} sixteenths down the icon (0 = top edge, 16 = bottom edge). */
    float getV(double offset);
}
