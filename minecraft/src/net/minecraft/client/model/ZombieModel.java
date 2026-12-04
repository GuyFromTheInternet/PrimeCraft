package net.minecraft.client.model;

import util.Mth;

public class ZombieModel extends HumanoidModel {
    public void setupAnim(float time, float r, float bob, float yRot, float xRot, float scale) {
        super.setupAnim(time, r, bob, yRot, xRot, scale);
        float attack2 = Mth.sin(this.attackTime * (float) Math.PI);
        float attack = Mth.sin((1.0F - (1.0F - this.attackTime) * (1.0F - this.attackTime)) * (float) Math.PI);
        this.arm0.zRot = 0.0F;
        this.arm1.zRot = 0.0F;
        this.arm0.yRot = -(0.1F - attack2 * 0.6F);
        this.arm1.yRot = 0.1F - attack2 * 0.6F;
        this.arm0.xRot = (float) (-Math.PI / 2);
        this.arm1.xRot = (float) (-Math.PI / 2);
        this.arm0.xRot -= attack2 * 1.2F - attack * 0.4F;
        this.arm1.xRot -= attack2 * 1.2F - attack * 0.4F;
        this.arm0.zRot = this.arm0.zRot + (Mth.cos(bob * 0.09F) * 0.05F + 0.05F);
        this.arm1.zRot = this.arm1.zRot - (Mth.cos(bob * 0.09F) * 0.05F + 0.05F);
        this.arm0.xRot = this.arm0.xRot + Mth.sin(bob * 0.067F) * 0.05F;
        this.arm1.xRot = this.arm1.xRot - Mth.sin(bob * 0.067F) * 0.05F;
    }
}
