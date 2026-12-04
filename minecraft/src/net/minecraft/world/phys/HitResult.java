package net.minecraft.world.phys;

import net.minecraft.world.entity.Entity;

public class HitResult {
    public HitResult.Type type;
    public int x;
    public int y;
    public int z;
    public int f;
    public Vec3 pos;
    public Entity entity;

    public HitResult(int x, int y, int z, int f, Vec3 pos) {
        this.type = HitResult.Type.TILE;
        this.x = x;
        this.y = y;
        this.z = z;
        this.f = f;
        this.pos = Vec3.newTemp(pos.x, pos.y, pos.z);
    }

    public HitResult(Entity entity) {
        this.type = HitResult.Type.ENTITY;
        this.entity = entity;
        this.pos = Vec3.newTemp(entity.x, entity.y, entity.z);
    }

    public enum Type {
        TILE,
        ENTITY;
    }
}
