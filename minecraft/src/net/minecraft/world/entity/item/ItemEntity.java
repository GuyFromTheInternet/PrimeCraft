package net.minecraft.world.entity.item;

import com.mojang.nbt.CompoundTag;
import net.minecraft.stats.Achievements;
import net.minecraft.world.entity.Entity;
import net.minecraft.world.entity.player.Player;
import net.minecraft.world.item.Item;
import net.minecraft.world.item.ItemInstance;
import net.minecraft.world.level.Level;
import net.minecraft.world.level.material.Material;
import net.minecraft.world.level.tile.Tile;
import util.Mth;

public class ItemEntity extends Entity {
    public ItemInstance item;
    private int tickCount;
    public int age = 0;
    public int throwTime;
    private int health = 5;
    public float bobOffs = (float)(Math.random() * Math.PI * 2.0);

    public ItemEntity(Level level, double x, double y, double z, ItemInstance item) {
        super(level);
        this.setSize(0.25F, 0.25F);
        this.heightOffset = this.bbHeight / 2.0F;
        this.setPos(x, y, z);
        this.item = item;
        this.yRot = (float)(Math.random() * 360.0);
        this.xd = (float)(Math.random() * 0.2F - 0.1F);
        this.yd = 0.2F;
        this.zd = (float)(Math.random() * 0.2F - 0.1F);
    }

    protected boolean makeStepSound() {
        return false;
    }

    public ItemEntity(Level level) {
        super(level);
        this.setSize(0.25F, 0.25F);
        this.heightOffset = this.bbHeight / 2.0F;
    }

    protected void defineSynchedData() {
    }

    public void tick() {
        super.tick();
        if (this.throwTime > 0) {
            this.throwTime--;
        }

        this.xo = this.x;
        this.yo = this.y;
        this.zo = this.z;
        this.yd -= 0.04F;
        if (this.level.getMaterial(Mth.floor(this.x), Mth.floor(this.y), Mth.floor(this.z)) == Material.lava) {
            this.yd = 0.2F;
            this.xd = (this.random.nextFloat() - this.random.nextFloat()) * 0.2F;
            this.zd = (this.random.nextFloat() - this.random.nextFloat()) * 0.2F;
            this.level.playSound(this, "random.fizz", 0.4F, 2.0F + this.random.nextFloat() * 0.4F);
        }

        this.checkInTile(this.x, (this.bb.y0 + this.bb.y1) / 2.0, this.z);
        this.move(this.xd, this.yd, this.zd);
        float friction = 0.98F;
        if (this.onGround) {
            friction = 0.58800006F;
            int t = this.level.getTile(Mth.floor(this.x), Mth.floor(this.bb.y0) - 1, Mth.floor(this.z));
            if (t > 0) {
                friction = Tile.tiles[t].friction * 0.98F;
            }
        }

        this.xd *= friction;
        this.yd *= 0.98F;
        this.zd *= friction;
        if (this.onGround) {
            this.yd *= -0.5;
        }

        this.tickCount++;
        this.age++;
        if (this.age >= 6000) {
            this.remove();
        }
    }

    public boolean isInWater() {
        return this.level.checkAndHandleWater(this.bb, Material.water, this);
    }

    protected void burn(int dmg) {
        this.hurt(null, dmg);
    }

    public boolean hurt(Entity source, int damage) {
        this.markHurt();
        this.health -= damage;
        if (this.health <= 0) {
            this.remove();
        }

        return false;
    }

    public void addAdditonalSaveData(CompoundTag entityTag) {
        entityTag.putShort("Health", (byte)this.health);
        entityTag.putShort("Age", (short)this.age);
        entityTag.putCompound("Item", this.item.save(new CompoundTag()));
    }

    public void readAdditionalSaveData(CompoundTag tag) {
        this.health = tag.getShort("Health") & 255;
        this.age = tag.getShort("Age");
        CompoundTag itemTag = tag.getCompound("Item");
        this.item = new ItemInstance(itemTag);
    }

    public void playerTouch(Player player) {
        if (!this.level.isOnline) {
            int orgCount = this.item.count;
            if (this.throwTime == 0 && player.inventory.add(this.item)) {
                if (this.item.id == Tile.treeTrunk.id) {
                    player.awardStat(Achievements.mineWood);
                }

                if (this.item.id == Item.leather.id) {
                    player.awardStat(Achievements.killCow);
                }

                this.level.playSound(this, "random.pop", 0.2F, ((this.random.nextFloat() - this.random.nextFloat()) * 0.7F + 1.0F) * 2.0F);
                player.take(this, orgCount);
                if (this.item.count <= 0) {
                    this.remove();
                }
            }
        }
    }
}
