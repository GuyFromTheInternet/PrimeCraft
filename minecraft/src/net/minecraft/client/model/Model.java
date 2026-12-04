package net.minecraft.client.model;

import net.minecraft.world.entity.Mob;

public abstract class Model {
    public float attackTime;
    public boolean riding = false;

    public void render(float time, float r, float bob, float yRot, float xRot, float scale) {
    }

    public void setupAnim(float time, float r, float bob, float yRot, float xRot, float scale) {
    }

    public void prepareMobModel(Mob mob, float time, float r, float a) {
    }
}
