package net.minecraft.client.renderer.entity;

import net.minecraft.client.Minecraft;
import net.minecraft.client.gui.Font;
import net.minecraft.client.model.Model;
import net.minecraft.client.renderer.Tesselator;
import net.minecraft.world.entity.Mob;
import org.lwjgl.opengl.GL11;
import util.Mth;

public class MobRenderer<T extends Mob> extends EntityRenderer<T> {
    protected Model model;
    protected Model armor;

    public MobRenderer(Model model, float shadow) {
        this.model = model;
        this.shadowRadius = shadow;
    }

    public void setArmor(Model armor) {
        this.armor = armor;
    }

    public void render(T mob, double x, double y, double z, float rot, float a) {
        GL11.glPushMatrix();
        GL11.glDisable(2884);
        this.model.attackTime = this.getAttackAnim(mob, a);
        if (this.armor != null) {
            this.armor.attackTime = this.model.attackTime;
        }

        this.model.riding = mob.isRiding();
        if (this.armor != null) {
            this.armor.riding = this.model.riding;
        }

        try {
            float bodyRot = mob.yBodyRotO + (mob.yBodyRot - mob.yBodyRotO) * a;
            float headRot = mob.yRotO + (mob.yRot - mob.yRotO) * a;
            float headRotx = mob.xRotO + (mob.xRot - mob.xRotO) * a;
            this.setupPosition(mob, x, y, z);
            float bob = this.getBob(mob, a);
            this.setupRotations(mob, bob, bodyRot, a);
            float scale = 0.0625F;
            GL11.glEnable(32826);
            GL11.glScalef(-1.0F, -1.0F, 1.0F);
            this.scale(mob, a);
            GL11.glTranslatef(0.0F, -24.0F * scale - 0.0078125F, 0.0F);
            float ws = mob.walkAnimSpeedO + (mob.walkAnimSpeed - mob.walkAnimSpeedO) * a;
            float wp = mob.walkAnimPos - mob.walkAnimSpeed * (1.0F - a);
            if (ws > 1.0F) {
                ws = 1.0F;
            }

            this.bindTexture(mob.customTextureUrl, mob.getTexture());
            GL11.glEnable(3008);
            this.model.prepareMobModel(mob, wp, ws, a);
            this.model.render(wp, ws, bob, headRot - bodyRot, headRotx, scale);

            for (int i = 0; i < 4; i++) {
                if (this.prepareArmor(mob, i, a)) {
                    this.armor.render(wp, ws, bob, headRot - bodyRot, headRotx, scale);
                    GL11.glDisable(3042);
                    GL11.glEnable(3008);
                }
            }

            this.additionalRendering(mob, a);
            float br = mob.getBrightness(a);
            int overlayColor = this.getOverlayColor(mob, br, a);
            if ((overlayColor >> 24 & 0xFF) > 0 || mob.hurtTime > 0 || mob.deathTime > 0) {
                GL11.glDisable(3553);
                GL11.glDisable(3008);
                GL11.glEnable(3042);
                GL11.glBlendFunc(770, 771);
                GL11.glDepthFunc(514);
                if (mob.hurtTime > 0 || mob.deathTime > 0) {
                    GL11.glColor4f(br, 0.0F, 0.0F, 0.4F);
                    this.model.render(wp, ws, bob, headRot - bodyRot, headRotx, scale);

                    for (int i = 0; i < 4; i++) {
                        if (this.prepareArmorOverlay(mob, i, a)) {
                            GL11.glColor4f(br, 0.0F, 0.0F, 0.4F);
                            this.armor.render(wp, ws, bob, headRot - bodyRot, headRotx, scale);
                        }
                    }
                }

                if ((overlayColor >> 24 & 0xFF) > 0) {
                    float r = (overlayColor >> 16 & 0xFF) / 255.0F;
                    float g = (overlayColor >> 8 & 0xFF) / 255.0F;
                    float b = (overlayColor & 0xFF) / 255.0F;
                    float aa = (overlayColor >> 24 & 0xFF) / 255.0F;
                    GL11.glColor4f(r, g, b, aa);
                    this.model.render(wp, ws, bob, headRot - bodyRot, headRotx, scale);

                    for (int i = 0; i < 4; i++) {
                        if (this.prepareArmorOverlay(mob, i, a)) {
                            GL11.glColor4f(r, g, b, aa);
                            this.armor.render(wp, ws, bob, headRot - bodyRot, headRotx, scale);
                        }
                    }
                }

                GL11.glDepthFunc(515);
                GL11.glDisable(3042);
                GL11.glEnable(3008);
                GL11.glEnable(3553);
            }

            GL11.glDisable(32826);
        } catch (Exception e) {
            e.printStackTrace();
        }

        GL11.glEnable(2884);
        GL11.glPopMatrix();
        this.renderName(mob, x, y, z);
    }

    protected void setupPosition(T mob, double x, double y, double z) {
        GL11.glTranslatef((float)x, (float)y, (float)z);
    }

    protected void setupRotations(T mob, float bob, float bodyRot, float a) {
        GL11.glRotatef(180.0F - bodyRot, 0.0F, 1.0F, 0.0F);
        if (mob.deathTime > 0) {
            float fall = (mob.deathTime + a - 1.0F) / 20.0F * 1.6F;
            fall = Mth.sqrt(fall);
            if (fall > 1.0F) {
                fall = 1.0F;
            }

            GL11.glRotatef(fall * this.getFlipDegrees(mob), 0.0F, 0.0F, 1.0F);
        }
    }

    protected float getAttackAnim(T mob, float a) {
        return mob.getAttackAnim(a);
    }

    protected float getBob(T mob, float a) {
        return mob.tickCount + a;
    }

    protected void additionalRendering(T mob, float a) {
    }

    protected boolean prepareArmorOverlay(T mob, int layer, float a) {
        return this.prepareArmor(mob, layer, a);
    }

    protected boolean prepareArmor(T mob, int layer, float a) {
        return false;
    }

    protected float getFlipDegrees(T mob) {
        return 90.0F;
    }

    protected int getOverlayColor(T mob, float br, float a) {
        return 0;
    }

    protected void scale(T mob, float a) {
    }

    protected void renderName(T mob, double x, double y, double z) {
        if (Minecraft.isRenderDebug()) {
            this.renderNameTag(mob, Integer.toString(mob.entityId), x, y, z, 64);
        }
    }

    protected void renderNameTag(Mob mob, String name, double x, double y, double z, int maxDist) {
        float dist = mob.distanceTo(this.entityRenderDispatcher.player);
        if (!(dist > maxDist)) {
            Font font = this.getFont();
            float size = 1.6F;
            float s = 0.016666668F * size;
            GL11.glPushMatrix();
            GL11.glTranslatef((float)x + 0.0F, (float)y + 2.3F, (float)z);
            GL11.glNormal3f(0.0F, 1.0F, 0.0F);
            GL11.glRotatef(-this.entityRenderDispatcher.playerRotY, 0.0F, 1.0F, 0.0F);
            GL11.glRotatef(this.entityRenderDispatcher.playerRotX, 1.0F, 0.0F, 0.0F);
            GL11.glScalef(-s, -s, s);
            GL11.glDisable(2896);
            GL11.glDepthMask(false);
            GL11.glDisable(2929);
            GL11.glEnable(3042);
            GL11.glBlendFunc(770, 771);
            Tesselator t = Tesselator.instance;
            byte offs = 0;
            if (name.equals("deadmau5")) {
                offs = -10;
            }

            GL11.glDisable(3553);
            t.begin();
            int w = font.width(name) / 2;
            t.color(0.0F, 0.0F, 0.0F, 0.25F);
            t.vertex(-w - 1, -1 + offs, 0.0);
            t.vertex(-w - 1, 8 + offs, 0.0);
            t.vertex(w + 1, 8 + offs, 0.0);
            t.vertex(w + 1, -1 + offs, 0.0);
            t.end();
            GL11.glEnable(3553);
            font.draw(name, -font.width(name) / 2, offs, 553648127);
            GL11.glEnable(2929);
            GL11.glDepthMask(true);
            font.draw(name, -font.width(name) / 2, offs, -1);
            GL11.glEnable(2896);
            GL11.glDisable(3042);
            GL11.glColor4f(1.0F, 1.0F, 1.0F, 1.0F);
            GL11.glPopMatrix();
        }
    }
}
