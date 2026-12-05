package net.minecraft.client.skins;

import java.io.InputStream;
import net.minecraft.client.Minecraft;
import net.minecraft.client.renderer.texture.TextureAtlas;

public abstract class TexturePack implements TextureAtlas.ResourceSource {
    public String name;
    public String desc1;
    public String desc2;
    public String id;

    public void select() {
    }

    public void deselect() {
    }

    public void load(Minecraft minecraft) {
    }

    public void unload(Minecraft minecraft) {
    }

    public void bindTexture(Minecraft minecraft) {
    }

    public InputStream getResource(String name) {
        return TexturePack.class.getResourceAsStream(name);
    }

    /** Whether this pack has a file of its own at {@code name}, rather than leaving it to the game's. */
    public boolean replaces(String name) {
        return false;
    }
}
