package net.minecraft.client.particle;

import net.minecraft.client.renderer.texture.Icon;
import net.minecraft.client.renderer.texture.IconRegister;

/**
 * The particle textures, each its own file under /textures/particle/, stitched into the particle atlas. The fields
 * are filled when the atlas is first built and keep pointing at the same sprites after texture pack changes.
 */
public final class ParticleSprites {
    /** The puff shared by smoke, explosions, portals and redstone dust, from smallest ({@code generic_0}) to largest. */
    public static final Icon[] GENERIC = new Icon[8];
    /**
     * Water drop frames. Splash particles show the frame after the one a drop picked, so they can reach
     * {@code splash_4}, which is blank in the default textures.
     */
    public static final Icon[] SPLASH = new Icon[5];
    public static Icon bubble;
    public static Icon flame;
    public static Icon lava;
    public static Icon note;
    public static Icon heart;
    public static Icon fishingHook;
    /** Falling leaves (FallingLeafParticle), grey to be tinted as the leaves are: two broad ones, a round one, a sprig of needles. */
    public static final Icon[] LEAF = new Icon[4];

    private ParticleSprites() {
    }

    /**
     * The generic sprite for animation frame {@code frame}, or null outside 0-7. Particles that count down through
     * the frames by age reach frame -1 on their last tick; that frame was an empty cell of the old sheet, so it stays
     * invisible: a particle without a sprite is not drawn.
     */
    public static Icon generic(int frame) {
        return frame >= 0 && frame < GENERIC.length ? GENERIC[frame] : null;
    }

    public static void registerIcons(IconRegister register) {
        for (int i = 0; i < GENERIC.length; i++) {
            GENERIC[i] = register.registerIcon("generic_" + i);
        }

        for (int i = 0; i < SPLASH.length; i++) {
            SPLASH[i] = register.registerIcon("splash_" + i);
        }

        bubble = register.registerIcon("bubble");
        flame = register.registerIcon("flame");
        lava = register.registerIcon("lava");
        note = register.registerIcon("note");
        heart = register.registerIcon("heart");
        fishingHook = register.registerIcon("fishing_hook");
        for (int i = 0; i < LEAF.length; i++) {
            LEAF[i] = register.registerIcon("leaf_" + i);
        }
    }
}
