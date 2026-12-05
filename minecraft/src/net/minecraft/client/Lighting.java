package net.minecraft.client;

import net.minecraft.client.renderer.gpu.RenderSystem;

/**
 * The two white lights items and models are shaded by where the world's own light does not reach them: in menus, and
 * for the player model in the inventory. The lights are placed by the model-view matrix current when they are turned
 * on, as OpenGL placed its lights, so code that turns them with the matrix first gets the lighting it always had.
 */
public class Lighting {
    public static void turnOff() {
        RenderSystem.disableLighting();
    }

    public static void turnOn() {
        RenderSystem.enableLighting();
        RenderSystem.setItemLights(0.2F, 1.0F, -0.7F, -0.2F, 1.0F, 0.7F);
    }
}
