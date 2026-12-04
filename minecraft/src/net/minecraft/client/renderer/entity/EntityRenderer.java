package net.minecraft.client.renderer.entity;

import net.minecraft.client.renderer.texture.Icon;
import net.minecraft.client.gui.Font;
import net.minecraft.client.model.HumanoidModel;
import net.minecraft.client.model.Model;
import net.minecraft.client.renderer.Tesselator;
import net.minecraft.client.renderer.Textures;
import net.minecraft.client.renderer.TileRenderer;
import net.minecraft.world.entity.Entity;
import net.minecraft.world.level.Level;
import net.minecraft.world.level.tile.Tile;
import net.minecraft.world.phys.AABB;
import org.lwjgl.opengl.GL11;
import util.Mth;

public abstract class EntityRenderer<T extends Entity> {
    protected EntityRenderDispatcher entityRenderDispatcher;
    private Model model = new HumanoidModel();
    private TileRenderer tileRenderer = new TileRenderer();
    protected float shadowRadius = 0.0F;
    protected float shadowStrength = 1.0F;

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
        GL11.glDisable(2896);
        Icon layer0 = Tile.fire.getLayerIcon(0);
        Icon layer1 = Tile.fire.getLayerIcon(1);
        float u0 = layer0.getU(0.0);
        float u1 = layer0.getU(15.99F);
        float v0 = layer0.getV(0.0);
        float v1 = layer0.getV(15.99F);
        GL11.glPushMatrix();
        GL11.glTranslatef((float)x, (float)y, (float)z);
        float s = e.bbWidth * 1.4F;
        GL11.glScalef(s, s, s);
        this.bindBlockAtlas();
        Tesselator t = Tesselator.instance;
        float r = 0.5F;
        float xo = 0.0F;
        float h = e.bbHeight / s;
        float yo = (float)(e.y - e.bb.y0);
        GL11.glRotatef(-this.entityRenderDispatcher.playerRotY, 0.0F, 1.0F, 0.0F);
        GL11.glTranslatef(0.0F, 0.0F, -0.3F + (int)h * 0.02F);
        GL11.glColor4f(1.0F, 1.0F, 1.0F, 1.0F);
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
        GL11.glPopMatrix();
        GL11.glEnable(2896);
    }

    private void renderShadow(Entity e, double x, double y, double z, float pow, float a) {
        GL11.glEnable(3042);
        GL11.glBlendFunc(770, 771);
        Textures textures = this.entityRenderDispatcher.textures;
        textures.bind(textures.loadTexture("%clamp%/misc/shadow.png"));
        Level level = this.getLevel();
        GL11.glDepthMask(false);
        float r = this.shadowRadius;
        double ex = e.xOld + (e.x - e.xOld) * a;
        double ey = e.yOld + (e.y - e.yOld) * a + e.getShadowHeightOffs();
        double ez = e.zOld + (e.z - e.zOld) * a;
        int x0 = Mth.floor(ex - r);
        int x1 = Mth.floor(ex + r);
        int y0 = Mth.floor(ey - r);
        int y1 = Mth.floor(ey);
        int z0 = Mth.floor(ez - r);
        int z1 = Mth.floor(ez + r);
        double xo = x - ex;
        double yo = y - ey;
        double zo = z - ez;
        Tesselator tt = Tesselator.instance;
        tt.begin();

        for (int xt = x0; xt <= x1; xt++) {
            for (int yt = y0; yt <= y1; yt++) {
                for (int zt = z0; zt <= z1; zt++) {
                    int t = level.getTile(xt, yt - 1, zt);
                    if (t > 0 && level.getRawBrightness(xt, yt, zt) > 3) {
                        this.renderTileShadow(Tile.tiles[t], x, y + e.getShadowHeightOffs(), z, xt, yt, zt, pow, r, xo, yo + e.getShadowHeightOffs(), zo);
                    }
                }
            }
        }

        tt.end();
        GL11.glColor4f(1.0F, 1.0F, 1.0F, 1.0F);
        GL11.glDisable(3042);
        GL11.glDepthMask(true);
    }

    private Level getLevel() {
        return this.entityRenderDispatcher.level;
    }

    private void renderTileShadow(Tile tt, double x, double y, double z, int xt, int yt, int zt, float pow, float r, double xo, double yo, double zo) {
        Tesselator t = Tesselator.instance;
        if (tt.isCubeShaped()) {
            double a = (pow - (y - (yt + yo)) / 2.0) * 0.5 * this.getLevel().getBrightness(xt, yt, zt);
            if (!(a < 0.0)) {
                if (a > 1.0) {
                    a = 1.0;
                }

                t.color(1.0F, 1.0F, 1.0F, (float)a);
                double x0 = xt + tt.xx0 + xo;
                double x1 = xt + tt.xx1 + xo;
                double y0 = yt + tt.yy0 + yo + 0.015625;
                double z0 = zt + tt.zz0 + zo;
                double z1 = zt + tt.zz1 + zo;
                float u0 = (float)((x - x0) / 2.0 / r + 0.5);
                float u1 = (float)((x - x1) / 2.0 / r + 0.5);
                float v0 = (float)((z - z0) / 2.0 / r + 0.5);
                float v1 = (float)((z - z1) / 2.0 / r + 0.5);
                t.vertexUV(x0, y0, z0, u0, v0);
                t.vertexUV(x0, y0, z1, u0, v1);
                t.vertexUV(x1, y0, z1, u1, v1);
                t.vertexUV(x1, y0, z0, u1, v0);
            }
        }
    }

    public static void render(AABB bb, double xo, double yo, double zo) {
        GL11.glDisable(3553);
        Tesselator t = Tesselator.instance;
        GL11.glColor4f(1.0F, 1.0F, 1.0F, 1.0F);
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
        GL11.glEnable(3553);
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

    public void postRender(Entity entity, double x, double y, double z, float rot, float a) {
        if (this.entityRenderDispatcher.options.fancyGraphics && this.shadowRadius > 0.0F) {
            double dist = this.entityRenderDispatcher.distanceToSqr(entity.x, entity.y, entity.z);
            float pow = (float)((1.0 - dist / 256.0) * this.shadowStrength);
            if (pow > 0.0F) {
                this.renderShadow(entity, x, y, z, pow, a);
            }
        }

        if (entity.isOnFire()) {
            this.renderFlame(entity, x, y, z, a);
        }
    }

    public Font getFont() {
        return this.entityRenderDispatcher.getFont();
    }
}
