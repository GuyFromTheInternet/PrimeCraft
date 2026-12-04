package net.minecraft.world.entity.monster;

import com.mojang.nbt.CompoundTag;
import net.minecraft.world.entity.Mob;
import net.minecraft.world.entity.player.Player;
import net.minecraft.world.item.Item;
import net.minecraft.world.level.Level;
import net.minecraft.world.level.chunk.LevelChunk;
import util.Mth;

public class Slime extends Mob implements Enemy {
    public float squish;
    public float oSquish;
    private int jumpDelay = 0;

    public Slime(Level level) {
        super(level);
        this.textureName = "/mob/slime.png";
        int size = 1 << this.random.nextInt(3);
        this.heightOffset = 0.0F;
        this.jumpDelay = this.random.nextInt(20) + 10;
        this.setSize(size);
    }

    protected void defineSynchedData() {
        super.defineSynchedData();
        this.entityData.define(16, new Byte((byte)1));
    }

    public void setSize(int size) {
        this.entityData.set(16, new Byte((byte)size));
        this.setSize(0.6F * size, 0.6F * size);
        this.health = size * size;
        this.setPos(this.x, this.y, this.z);
    }

    public int getSize() {
        return this.entityData.getByte(16);
    }

    public void addAdditonalSaveData(CompoundTag entityTag) {
        super.addAdditonalSaveData(entityTag);
        entityTag.putInt("Size", this.getSize() - 1);
    }

    public void readAdditionalSaveData(CompoundTag tag) {
        super.readAdditionalSaveData(tag);
        this.setSize(tag.getInt("Size") + 1);
    }

    public void tick() {
        this.oSquish = this.squish;
        boolean wasOnGround = this.onGround;
        super.tick();
        if (this.onGround && !wasOnGround) {
            int size = this.getSize();

            for (int i = 0; i < size * 8; i++) {
                float dir = this.random.nextFloat() * (float) Math.PI * 2.0F;
                float d = this.random.nextFloat() * 0.5F + 0.5F;
                float xd = Mth.sin(dir) * size * 0.5F * d;
                float zd = Mth.cos(dir) * size * 0.5F * d;
                this.level.addParticle("slime", this.x + xd, this.bb.y0, this.z + zd, 0.0, 0.0, 0.0);
            }

            if (size > 2) {
                this.level.playSound(this, "mob.slime", this.getSoundVolume(), ((this.random.nextFloat() - this.random.nextFloat()) * 0.2F + 1.0F) / 0.8F);
            }

            this.squish = -0.5F;
        }

        this.squish *= 0.6F;
    }

    protected void updateAi() {
        this.checkDespawn();
        Player player = this.level.getNearestPlayer(this, 16.0);
        if (player != null) {
            this.lookAt(player, 10.0F, 20.0F);
        }

        if (this.onGround && this.jumpDelay-- <= 0) {
            this.jumpDelay = this.random.nextInt(20) + 10;
            if (player != null) {
                this.jumpDelay /= 3;
            }

            this.jumping = true;
            if (this.getSize() > 1) {
                this.level.playSound(this, "mob.slime", this.getSoundVolume(), ((this.random.nextFloat() - this.random.nextFloat()) * 0.2F + 1.0F) * 0.8F);
            }

            this.squish = 1.0F;
            this.xxa = 1.0F - this.random.nextFloat() * 2.0F;
            this.yya = 1 * this.getSize();
        } else {
            this.jumping = false;
            if (this.onGround) {
                this.xxa = this.yya = 0.0F;
            }
        }
    }

    public void remove() {
        int size = this.getSize();
        if (!this.level.isOnline && size > 1 && this.health == 0) {
            for (int i = 0; i < 4; i++) {
                float xd = (i % 2 - 0.5F) * size / 4.0F;
                float zd = (i / 2 - 0.5F) * size / 4.0F;
                Slime slime = new Slime(this.level);
                slime.setSize(size / 2);
                slime.moveTo(this.x + xd, this.y + 0.5, this.z + zd, this.random.nextFloat() * 360.0F, 0.0F);
                this.level.addEntity(slime);
            }
        }

        super.remove();
    }

    public void playerTouch(Player player) {
        int dmg = this.getSize();
        if (dmg > 1 && this.canSee(player) && this.distanceTo(player) < 0.6 * dmg && player.hurt(this, dmg)) {
            this.level.playSound(this, "mob.slimeattack", 1.0F, (this.random.nextFloat() - this.random.nextFloat()) * 0.2F + 1.0F);
        }
    }

    protected String getHurtSound() {
        return "mob.slime";
    }

    protected String getDeathSound() {
        return "mob.slime";
    }

    protected int getDeathLoot() {
        return this.getSize() == 1 ? Item.slimeBall.id : 0;
    }

    public boolean canSpawn() {
        LevelChunk chunk = this.level.getChunkAt(Mth.floor(this.x), Mth.floor(this.z));
        return (this.getSize() == 1 || this.level.difficulty > 0)
            && this.random.nextInt(10) == 0
            && chunk.getRandom(987234911L).nextInt(10) == 0
            && this.y < 16.0;
    }

    protected float getSoundVolume() {
        return 0.6F;
    }
}
