package net.minecraft.client.renderer.texture;

/**
 * Something icons can be requested from by name, i.e. a texture atlas while it is collecting its sprites.
 */
public interface IconRegister {
    /**
     * Returns the icon for the texture called {@code name}. Registering the same name twice returns the same icon, so
     * blocks that share a texture (e.g. every planks-textured block) share one sprite in the atlas.
     */
    Icon registerIcon(String name);

    /** The placeholder icon used for anything that has no texture of its own. */
    Icon getMissingIcon();
}
