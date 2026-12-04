package net.minecraft.world.level.tile.entity;

import com.mojang.nbt.CompoundTag;
import net.minecraft.world.entity.Entity;
import net.minecraft.world.entity.EntityIO;
import net.minecraft.world.entity.Mob;
import net.minecraft.world.phys.AABB;

public class MobSpawnerTileEntity extends TileEntity {
    public int spawnDelay = -1;
    private String entityId;
    public double spin;
    public double oSpin = 0.0;

    public MobSpawnerTileEntity() {
        this.entityId = "Pig";
        this.spawnDelay = 20;
    }

    public String getEntityId() {
        return this.entityId;
    }

    public void setEntityId(String entityId) {
        this.entityId = entityId;
    }

    public boolean isNearPlayer() {
        return this.level.getNearestPlayer(this.x + 0.5, this.y + 0.5, this.z + 0.5, 16.0) != null;
    }

    public void tick() {
        this.oSpin = this.spin;
        if (this.isNearPlayer()) {
            double x = this.x + this.level.random.nextFloat();
            double y = this.y + this.level.random.nextFloat();
            double z = this.z + this.level.random.nextFloat();
            this.level.addParticle("smoke", x, y, z, 0.0, 0.0, 0.0);
            this.level.addParticle("flame", x, y, z, 0.0, 0.0, 0.0);

            for (this.spin = this.spin + 1000.0F / (this.spawnDelay + 200.0F); this.spin > 360.0; this.oSpin -= 360.0) {
                this.spin -= 360.0;
            }

            if (!this.level.isOnline) {
                if (this.spawnDelay == -1) {
                    this.delay();
                }

                if (this.spawnDelay > 0) {
                    this.spawnDelay--;
                    return;
                }

                byte count = 4;

                for (int i = 0; i < count; i++) {
                    Mob mob = (Mob)EntityIO.newEntity(this.entityId, this.level);
                    if (mob == null) {
                        return;
                    }

                    int near = this.level
                        .getEntitiesOfClass(
                            (Class<? extends Entity>)mob.getClass(),
                            AABB.newTemp(this.x, this.y, this.z, this.x + 1, this.y + 1, this.z + 1).grow(8.0, 4.0, 8.0)
                        )
                        .size();
                    if (near >= 6) {
                        this.delay();
                        return;
                    }

                    if (mob != null) {
                        double xp = this.x + (this.level.random.nextDouble() - this.level.random.nextDouble()) * 4.0;
                        double yp = this.y + this.level.random.nextInt(3) - 1;
                        double zp = this.z + (this.level.random.nextDouble() - this.level.random.nextDouble()) * 4.0;
                        mob.moveTo(xp, yp, zp, this.level.random.nextFloat() * 360.0F, 0.0F);
                        if (mob.canSpawn()) {
                            this.level.addEntity(mob);

                            for (int j = 0; j < 20; j++) {
                                x = this.x + 0.5 + (this.level.random.nextFloat() - 0.5) * 2.0;
                                y = this.y + 0.5 + (this.level.random.nextFloat() - 0.5) * 2.0;
                                z = this.z + 0.5 + (this.level.random.nextFloat() - 0.5) * 2.0;
                                this.level.addParticle("smoke", x, y, z, 0.0, 0.0, 0.0);
                                this.level.addParticle("flame", x, y, z, 0.0, 0.0, 0.0);
                            }

                            mob.spawnAnim();
                            this.delay();
                        }
                    }
                }
            }

            super.tick();
        }
    }

    private void delay() {
        this.spawnDelay = 200 + this.level.random.nextInt(600);
    }

    public void load(CompoundTag tag) {
        super.load(tag);
        this.entityId = tag.getString("EntityId");
        this.spawnDelay = tag.getShort("Delay");
    }

    public void save(CompoundTag tag) {
        super.save(tag);
        tag.putString("EntityId", this.entityId);
        tag.putShort("Delay", (short)this.spawnDelay);
    }
}
