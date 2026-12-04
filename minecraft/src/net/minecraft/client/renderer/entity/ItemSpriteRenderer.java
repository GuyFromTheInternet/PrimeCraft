package net.minecraft.client.renderer.entity;

import net.minecraft.world.item.Item;
import net.minecraft.client.renderer.texture.Icon;
import net.minecraft.client.renderer.Tesselator;
import net.minecraft.world.entity.Entity;
import org.lwjgl.opengl.GL11;

public class ItemSpriteRenderer extends EntityRenderer<Entity> {
    private final Item item;

    /** Draws entities as a camera-facing sprite of {@code item}'s icon. */
    public ItemSpriteRenderer(Item item) {
        this.item = item;
    }

    public void render(Entity e, double x, double y, double z, float rot, float a) {
        GL11.glPushMatrix();
        GL11.glTranslatef((float)x, (float)y, (float)z);
        GL11.glEnable(32826);
        GL11.glScalef(0.5F, 0.5F, 0.5F);
        this.entityRenderDispatcher.textures.bindIconAtlas(this.item);
        Tesselator t = Tesselator.instance;
        Icon icon = this.item.getIcon(0);
        float u0 = icon.getU0();
        float u1 = icon.getU1();
        float v0 = icon.getV0();
        float v1 = icon.getV1();
        float r = 1.0F;
        float xo = 0.5F;
        float yo = 0.25F;
        GL11.glRotatef(180.0F - this.entityRenderDispatcher.playerRotY, 0.0F, 1.0F, 0.0F);
        GL11.glRotatef(-this.entityRenderDispatcher.playerRotX, 1.0F, 0.0F, 0.0F);
        t.begin();
        t.normal(0.0F, 1.0F, 0.0F);
        t.vertexUV(0.0F - xo, 0.0F - yo, 0.0, u0, v1);
        t.vertexUV(r - xo, 0.0F - yo, 0.0, u1, v1);
        t.vertexUV(r - xo, 1.0F - yo, 0.0, u1, v0);
        t.vertexUV(0.0F - xo, 1.0F - yo, 0.0, u0, v0);
        t.end();
        GL11.glDisable(32826);
        GL11.glPopMatrix();
    }
}
