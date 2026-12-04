package net.minecraft.client.renderer.texture;

/**
 * Supplies a texture atlas with the icons it needs. An atlas calls every registrar each time it is (re)built.
 */
public interface IconRegistrar {
    void registerIcons(IconRegister register);
}
