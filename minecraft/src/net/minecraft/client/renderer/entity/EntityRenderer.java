package net.minecraft.client.renderer.entity;

import net.minecraft.client.gui.Font;
import net.minecraft.client.model.HumanoidModel;
import net.minecraft.client.model.Model;
import net.minecraft.client.renderer.Tesselator;
import net.minecraft.client.renderer.Textures;
import net.minecraft.client.renderer.TileRenderer;
import net.minecraft.client.renderer.WorldLight;
import net.minecraft.client.renderer.gpu.RenderSystem;
import net.minecraft.client.renderer.texture.Icon;
import net.minecraft.world.entity.Entity;
import net.minecraft.world.level.LightColor;
import net.minecraft.world.level.tile.Tile;
import net.minecraft.world.phys.AABB;

public abstract class EntityRenderer<T extends Entity> {
    protected EntityRenderDispatcher entityRenderDispatcher;
    private Model model = new HumanoidModel();
    private TileRenderer tileRenderer = new TileRenderer();

    public abstract void render(T entity, double x, double y, double z, float rot, float a);

    protected void bindTexture(String resourceName) {
        Textures t = this.entityRenderDispatcher.textures;
        t.bind(t.loadTexture(resourceName));
    }

    /** Binds the block atlas, for drawing blocks with {@link TileRenderer} or block {@link Icon}s. */
    protected void bindBlockAtlas() {
        this.entityRenderDispatcher.textures.bindBlockAtlas();
    }

    protected void bindItemAtlas() {
        this.entityRenderDispatcher.textures.bindItemAtlas();
    }

    protected void bindParticleAtlas() {
        this.entityRenderDispatcher.textures.bindParticleAtlas();
    }

    protected boolean bindTexture(String urlTexture, String backupTexture) {
        Textures t = this.entityRenderDispatcher.textures;
        int id = t.loadHttpTexture(urlTexture, backupTexture);
        if (id >= 0) {
            t.bind(id);
            return true;
        } else {
            return false;
        }
    }

    private void renderFlame(Entity e, double x, double y, double z, float a) {
        RenderSystem.disableLighting();
        // Fire shines by itself.
        WorldLight.setLight(LightColor.glowing(LightColor.FULL_BRIGHT, 15));
        Icon layer0 = Tile.fire.getLayerIcon(0);
        Icon layer1 = Tile.fire.getLayerIcon(1);
        float u0 = layer0.getU(0.0);
        float u1 = layer0.getU(15.99F);
        float v0 = layer0.getV(0.0);
        float v1 = layer0.getV(15.99F);
        RenderSystem.pushMatrix();
        RenderSystem.translate((float)x, (float)y, (float)z);
        float s = e.bbWidth * 1.4F;
        RenderSystem.scale(s, s, s);
        this.bindBlockAtlas();
        Tesselator t = Tesselator.instance;
        float r = 0.5F;
        float xo = 0.0F;
        float h = e.bbHeight / s;
        float yo = (float)(e.y - e.bb.y0);
        RenderSystem.rotate(-this.entityRenderDispatcher.playerRotY, 0.0F, 1.0F, 0.0F);
        RenderSystem.translate(0.0F, 0.0F, -0.3F + (int)h * 0.02F);
        RenderSystem.color(1.0F, 1.0F, 1.0F, 1.0F);
        float zo = 0.0F;
        int ss = 0;
        t.begin();

        while (h > 0.0F) {
            Icon layer = ss % 2 == 0 ? layer0 : layer1;
            u0 = layer.getU(0.0);
            u1 = layer.getU(15.99F);
            v0 = layer.getV(0.0);
            v1 = layer.getV(15.99F);

            if (ss / 2 % 2 == 0) {
                float tmp = u1;
                u1 = u0;
                u0 = tmp;
            }

            t.vertexUV(r - xo, 0.0F - yo, zo, u1, v1);
            t.vertexUV(-r - xo, 0.0F - yo, zo, u0, v1);
            t.vertexUV(-r - xo, 1.4F - yo, zo, u0, v0);
            t.vertexUV(r - xo, 1.4F - yo, zo, u1, v0);
            h -= 0.45F;
            yo -= 0.45F;
            r *= 0.9F;
            zo += 0.03F;
            ss++;
        }

        t.end();
        RenderSystem.popMatrix();
        RenderSystem.enableLighting();
    }

    public static void render(AABB bb, double xo, double yo, double zo) {
        RenderSystem.disableTexture();
        Tesselator t = Tesselator.instance;
        RenderSystem.color(1.0F, 1.0F, 1.0F, 1.0F);
        t.begin();
        t.offset(xo, yo, zo);
        t.normal(0.0F, 0.0F, -1.0F);
        t.vertex(bb.x0, bb.y1, bb.z0);
        t.vertex(bb.x1, bb.y1, bb.z0);
        t.vertex(bb.x1, bb.y0, bb.z0);
        t.vertex(bb.x0, bb.y0, bb.z0);
        t.normal(0.0F, 0.0F, 1.0F);
        t.vertex(bb.x0, bb.y0, bb.z1);
        t.vertex(bb.x1, bb.y0, bb.z1);
        t.vertex(bb.x1, bb.y1, bb.z1);
        t.vertex(bb.x0, bb.y1, bb.z1);
        t.normal(0.0F, -1.0F, 0.0F);
        t.vertex(bb.x0, bb.y0, bb.z0);
        t.vertex(bb.x1, bb.y0, bb.z0);
        t.vertex(bb.x1, bb.y0, bb.z1);
        t.vertex(bb.x0, bb.y0, bb.z1);
        t.normal(0.0F, 1.0F, 0.0F);
        t.vertex(bb.x0, bb.y1, bb.z1);
        t.vertex(bb.x1, bb.y1, bb.z1);
        t.vertex(bb.x1, bb.y1, bb.z0);
        t.vertex(bb.x0, bb.y1, bb.z0);
        t.normal(-1.0F, 0.0F, 0.0F);
        t.vertex(bb.x0, bb.y0, bb.z1);
        t.vertex(bb.x0, bb.y1, bb.z1);
        t.vertex(bb.x0, bb.y1, bb.z0);
        t.vertex(bb.x0, bb.y0, bb.z0);
        t.normal(1.0F, 0.0F, 0.0F);
        t.vertex(bb.x1, bb.y0, bb.z0);
        t.vertex(bb.x1, bb.y1, bb.z0);
        t.vertex(bb.x1, bb.y1, bb.z1);
        t.vertex(bb.x1, bb.y0, bb.z1);
        t.offset(0.0, 0.0, 0.0);
        t.end();
        RenderSystem.enableTexture();
    }

    public static void renderFlat(AABB bb) {
        Tesselator t = Tesselator.instance;
        t.begin();
        t.vertex(bb.x0, bb.y1, bb.z0);
        t.vertex(bb.x1, bb.y1, bb.z0);
        t.vertex(bb.x1, bb.y0, bb.z0);
        t.vertex(bb.x0, bb.y0, bb.z0);
        t.vertex(bb.x0, bb.y0, bb.z1);
        t.vertex(bb.x1, bb.y0, bb.z1);
        t.vertex(bb.x1, bb.y1, bb.z1);
        t.vertex(bb.x0, bb.y1, bb.z1);
        t.vertex(bb.x0, bb.y0, bb.z0);
        t.vertex(bb.x1, bb.y0, bb.z0);
        t.vertex(bb.x1, bb.y0, bb.z1);
        t.vertex(bb.x0, bb.y0, bb.z1);
        t.vertex(bb.x0, bb.y1, bb.z1);
        t.vertex(bb.x1, bb.y1, bb.z1);
        t.vertex(bb.x1, bb.y1, bb.z0);
        t.vertex(bb.x0, bb.y1, bb.z0);
        t.vertex(bb.x0, bb.y0, bb.z1);
        t.vertex(bb.x0, bb.y1, bb.z1);
        t.vertex(bb.x0, bb.y1, bb.z0);
        t.vertex(bb.x0, bb.y0, bb.z0);
        t.vertex(bb.x1, bb.y0, bb.z0);
        t.vertex(bb.x1, bb.y1, bb.z0);
        t.vertex(bb.x1, bb.y1, bb.z1);
        t.vertex(bb.x1, bb.y0, bb.z1);
        t.end();
    }

    public void init(EntityRenderDispatcher entityRenderDispatcher) {
        this.entityRenderDispatcher = entityRenderDispatcher;
    }

    /** Draws what goes round the entity once it is drawn: the fire round it, if it burns. */
    public void postRender(Entity entity, double x, double y, double z, float rot, float a) {
        if (entity.isOnFire()) {
            this.renderFlame(entity, x, y, z, a);
        }
    }

    public Font getFont() {
        return this.entityRenderDispatcher.getFont();
    }
}
