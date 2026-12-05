package net.minecraft.client.model;

import net.minecraft.client.renderer.WorldLight;
import net.minecraft.client.renderer.gpu.RenderSystem;
import net.minecraft.world.entity.Mob;
import net.minecraft.world.entity.animal.Wolf;
import util.Mth;

public class WolfModel extends Model {
    public Cube head;
    public Cube body;
    public Cube leg0;
    public Cube leg1;
    public Cube leg2;
    public Cube leg3;
    Cube ear1;
    Cube ear2;
    Cube nose;
    Cube tail;
    Cube mane;

    public WolfModel() {
        float g = 0.0F;
        float y = 13.5F;
        this.head = new Cube(0, 0);
        this.head.addBox(-3.0F, -3.0F, -2.0F, 6, 6, 4, g);
        this.head.setPos(-1.0F, y, -7.0F);
        this.body = new Cube(18, 14);
        this.body.addBox(-4.0F, -2.0F, -3.0F, 6, 9, 6, g);
        this.body.setPos(0.0F, 14.0F, 2.0F);
        this.mane = new Cube(21, 0);
        this.mane.addBox(-4.0F, -3.0F, -3.0F, 8, 6, 7, g);
        this.mane.setPos(-1.0F, 14.0F, 2.0F);
        this.leg0 = new Cube(0, 18);
        this.leg0.addBox(-1.0F, 0.0F, -1.0F, 2, 8, 2, g);
        this.leg0.setPos(-2.5F, 16.0F, 7.0F);
        this.leg1 = new Cube(0, 18);
        this.leg1.addBox(-1.0F, 0.0F, -1.0F, 2, 8, 2, g);
        this.leg1.setPos(0.5F, 16.0F, 7.0F);
        this.leg2 = new Cube(0, 18);
        this.leg2.addBox(-1.0F, 0.0F, -1.0F, 2, 8, 2, g);
        this.leg2.setPos(-2.5F, 16.0F, -4.0F);
        this.leg3 = new Cube(0, 18);
        this.leg3.addBox(-1.0F, 0.0F, -1.0F, 2, 8, 2, g);
        this.leg3.setPos(0.5F, 16.0F, -4.0F);
        this.tail = new Cube(9, 18);
        this.tail.addBox(-1.0F, 0.0F, -1.0F, 2, 8, 2, g);
        this.tail.setPos(-1.0F, 12.0F, 8.0F);
        this.ear1 = new Cube(16, 14);
        this.ear1.addBox(-3.0F, -5.0F, 0.0F, 2, 2, 1, g);
        this.ear1.setPos(-1.0F, y, -7.0F);
        this.ear2 = new Cube(16, 14);
        this.ear2.addBox(1.0F, -5.0F, 0.0F, 2, 2, 1, g);
        this.ear2.setPos(-1.0F, y, -7.0F);
        this.nose = new Cube(0, 10);
        this.nose.addBox(-2.0F, 0.0F, -5.0F, 3, 3, 4, g);
        this.nose.setPos(-0.5F, y, -7.0F);
    }

    public void render(float time, float r, float bob, float yRot, float xRot, float scale) {
        super.render(time, r, bob, yRot, xRot, scale);
        this.setupAnim(time, r, bob, yRot, xRot, scale);
        this.head.renderRollable(scale);
        this.body.render(scale);
        this.leg0.render(scale);
        this.leg1.render(scale);
        this.leg2.render(scale);
        this.leg3.render(scale);
        this.ear1.renderRollable(scale);
        this.ear2.renderRollable(scale);
        this.nose.renderRollable(scale);
        this.tail.renderRollable(scale);
        this.mane.render(scale);
    }

    public void prepareMobModel(Mob mob, float time, float r, float a) {
        Wolf wolf = (Wolf)mob;
        if (wolf.isAngry()) {
            this.tail.yRot = 0.0F;
        } else {
            this.tail.yRot = Mth.cos(time * 0.6662F) * 1.4F * r;
        }

        if (wolf.isSitting()) {
            this.mane.setPos(-1.0F, 16.0F, -3.0F);
            this.mane.xRot = (float) (Math.PI * 2.0 / 5.0);
            this.mane.yRot = 0.0F;
            this.body.setPos(0.0F, 18.0F, 0.0F);
            this.body.xRot = (float) (Math.PI / 4);
            this.tail.setPos(-1.0F, 21.0F, 6.0F);
            this.leg0.setPos(-2.5F, 22.0F, 2.0F);
            this.leg0.xRot = (float) (Math.PI * 3.0 / 2.0);
            this.leg1.setPos(0.5F, 22.0F, 2.0F);
            this.leg1.xRot = (float) (Math.PI * 3.0 / 2.0);
            this.leg2.xRot = 5.811947F;
            this.leg2.setPos(-2.49F, 17.0F, -4.0F);
            this.leg3.xRot = 5.811947F;
            this.leg3.setPos(0.51F, 17.0F, -4.0F);
        } else {
            this.body.setPos(0.0F, 14.0F, 2.0F);
            this.body.xRot = (float) (Math.PI / 2);
            this.mane.setPos(-1.0F, 14.0F, -3.0F);
            this.mane.xRot = this.body.xRot;
            this.tail.setPos(-1.0F, 12.0F, 8.0F);
            this.leg0.setPos(-2.5F, 16.0F, 7.0F);
            this.leg1.setPos(0.5F, 16.0F, 7.0F);
            this.leg2.setPos(-2.5F, 16.0F, -4.0F);
            this.leg3.setPos(0.5F, 16.0F, -4.0F);
            this.leg0.xRot = Mth.cos(time * 0.6662F) * 1.4F * r;
            this.leg1.xRot = Mth.cos(time * 0.6662F + (float) Math.PI) * 1.4F * r;
            this.leg2.xRot = Mth.cos(time * 0.6662F + (float) Math.PI) * 1.4F * r;
            this.leg3.xRot = Mth.cos(time * 0.6662F) * 1.4F * r;
        }

        float zRot = wolf.getHeadTilt(a) + wolf.getShakeAngle(a, 0.0F);
        this.head.zRot = zRot;
        this.ear1.zRot = zRot;
        this.ear2.zRot = zRot;
        this.nose.zRot = zRot;
        this.mane.zRot = wolf.getShakeAngle(a, -0.08F);
        this.body.zRot = wolf.getShakeAngle(a, -0.16F);
        this.tail.zRot = wolf.getShakeAngle(a, -0.2F);
        if (wolf.isFurWet()) {
            WorldLight.forEntity(wolf, a);
            float br = wolf.getWetBrightness(a);
            RenderSystem.color(br, br, br);
        }
    }

    public void setupAnim(float time, float r, float bob, float yRot, float xRot, float scale) {
        super.setupAnim(time, r, bob, yRot, xRot, scale);
        this.head.xRot = xRot / (180.0F / (float)Math.PI);
        this.head.yRot = yRot / (180.0F / (float)Math.PI);
        this.ear1.yRot = this.head.yRot;
        this.ear1.xRot = this.head.xRot;
        this.ear2.yRot = this.head.yRot;
        this.ear2.xRot = this.head.xRot;
        this.nose.yRot = this.head.yRot;
        this.nose.xRot = this.head.xRot;
        this.tail.xRot = bob;
    }
}
