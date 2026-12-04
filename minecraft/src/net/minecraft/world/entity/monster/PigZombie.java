package net.minecraft.world.entity.monster;

import com.mojang.nbt.CompoundTag;
import java.util.List;
import net.minecraft.world.entity.Entity;
import net.minecraft.world.entity.player.Player;
import net.minecraft.world.item.Item;
import net.minecraft.world.item.ItemInstance;
import net.minecraft.world.level.Level;

public class PigZombie extends Zombie {
    private int angerTime = 0;
    private int playAngrySoundIn = 0;
    private static final ItemInstance sword = new ItemInstance(Item.sword_gold, 1);

    public PigZombie(Level level) {
        super(level);
        this.textureName = "/mob/pigzombie.png";
        this.runSpeed = 0.5F;
        this.attackDamage = 5;
        this.fireImmune = true;
    }

    public void tick() {
        this.runSpeed = this.attackTarget != null ? 0.95F : 0.5F;
        if (this.playAngrySoundIn > 0 && --this.playAngrySoundIn == 0) {
            this.level
                .playSound(
                    this, "mob.zombiepig.zpigangry", this.getSoundVolume() * 2.0F, ((this.random.nextFloat() - this.random.nextFloat()) * 0.2F + 1.0F) * 1.8F
                );
        }

        super.tick();
    }

    public boolean canSpawn() {
        return this.level.difficulty > 0
            && this.level.isUnobstructed(this.bb)
            && this.level.getCubes(this, this.bb).size() == 0
            && !this.level.containsAnyLiquid(this.bb);
    }

    public void addAdditonalSaveData(CompoundTag entityTag) {
        super.addAdditonalSaveData(entityTag);
        entityTag.putShort("Anger", (short)this.angerTime);
    }

    public void readAdditionalSaveData(CompoundTag tag) {
        super.readAdditionalSaveData(tag);
        this.angerTime = tag.getShort("Anger");
    }

    protected Entity findAttackTarget() {
        return this.angerTime == 0 ? null : super.findAttackTarget();
    }

    public void aiStep() {
        super.aiStep();
    }

    public boolean hurt(Entity sourceEntity, int dmg) {
        if (sourceEntity instanceof Player) {
            List nearby = this.level.getEntities(this, this.bb.grow(32.0, 32.0, 32.0));

            for (int i = 0; i < nearby.size(); i++) {
                Entity it = (Entity)nearby.get(i);
                if (it instanceof PigZombie) {
                    PigZombie pigZombie = (PigZombie)it;
                    pigZombie.alert(sourceEntity);
                }
            }

            this.alert(sourceEntity);
        }

        return super.hurt(sourceEntity, dmg);
    }

    private void alert(Entity target) {
        this.attackTarget = target;
        this.angerTime = 400 + this.random.nextInt(400);
        this.playAngrySoundIn = this.random.nextInt(40);
    }

    protected String getAmbientSound() {
        return "mob.zombiepig.zpig";
    }

    protected String getHurtSound() {
        return "mob.zombiepig.zpighurt";
    }

    protected String getDeathSound() {
        return "mob.zombiepig.zpigdeath";
    }

    protected int getDeathLoot() {
        return Item.porkChop_cooked.id;
    }

    public ItemInstance getCarriedItem() {
        return sword;
    }
}
