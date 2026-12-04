package net.minecraft.world.entity.animal;

import com.mojang.nbt.CompoundTag;
import java.util.Random;
import net.minecraft.world.entity.Entity;
import net.minecraft.world.entity.item.ItemEntity;
import net.minecraft.world.entity.player.Player;
import net.minecraft.world.item.Item;
import net.minecraft.world.item.ItemInstance;
import net.minecraft.world.level.Level;
import net.minecraft.world.level.tile.Tile;

public class Sheep extends Animal {
    public static final float[][] COLOR = new float[][]{
        {1.0F, 1.0F, 1.0F},
        {0.95F, 0.7F, 0.2F},
        {0.9F, 0.5F, 0.85F},
        {0.6F, 0.7F, 0.95F},
        {0.9F, 0.9F, 0.2F},
        {0.5F, 0.8F, 0.1F},
        {0.95F, 0.7F, 0.8F},
        {0.3F, 0.3F, 0.3F},
        {0.6F, 0.6F, 0.6F},
        {0.3F, 0.6F, 0.7F},
        {0.7F, 0.4F, 0.9F},
        {0.2F, 0.4F, 0.8F},
        {0.5F, 0.4F, 0.3F},
        {0.4F, 0.5F, 0.2F},
        {0.8F, 0.3F, 0.3F},
        {0.1F, 0.1F, 0.1F}
    };

    public Sheep(Level level) {
        super(level);
        this.textureName = "/mob/sheep.png";
        this.setSize(0.9F, 1.3F);
    }

    protected void defineSynchedData() {
        super.defineSynchedData();
        this.entityData.define(16, new Byte((byte)0));
    }

    public boolean hurt(Entity source, int dmg) {
        return super.hurt(source, dmg);
    }

    protected void dropDeathLoot() {
        if (!this.isSheared()) {
            this.spawnAtLocation(new ItemInstance(Tile.cloth.id, 1, this.getColor()), 0.0F);
        }
    }

    protected int getDeathLoot() {
        return Tile.cloth.id;
    }

    public boolean interact(Player player) {
        ItemInstance item = player.inventory.getSelected();
        if (item != null && item.id == Item.shears.id && !this.isSheared()) {
            if (!this.level.isOnline) {
                this.setSheared(true);
                int count = 2 + this.random.nextInt(3);

                for (int i = 0; i < count; i++) {
                    ItemEntity ie = this.spawnAtLocation(new ItemInstance(Tile.cloth.id, 1, this.getColor()), 1.0F);
                    ie.yd = ie.yd + this.random.nextFloat() * 0.05F;
                    ie.xd = ie.xd + (this.random.nextFloat() - this.random.nextFloat()) * 0.1F;
                    ie.zd = ie.zd + (this.random.nextFloat() - this.random.nextFloat()) * 0.1F;
                }
            }

            item.hurt(1, player);
        }

        return false;
    }

    public void addAdditonalSaveData(CompoundTag tag) {
        super.addAdditonalSaveData(tag);
        tag.putBoolean("Sheared", this.isSheared());
        tag.putByte("Color", (byte)this.getColor());
    }

    public void readAdditionalSaveData(CompoundTag tag) {
        super.readAdditionalSaveData(tag);
        this.setSheared(tag.getBoolean("Sheared"));
        this.setColor(tag.getByte("Color"));
    }

    protected String getAmbientSound() {
        return "mob.sheep";
    }

    protected String getHurtSound() {
        return "mob.sheep";
    }

    protected String getDeathSound() {
        return "mob.sheep";
    }

    public int getColor() {
        return this.entityData.getByte(16) & 15;
    }

    public void setColor(int color) {
        byte current = this.entityData.getByte(16);
        this.entityData.set(16, (byte)(current & 240 | color & 15));
    }

    public boolean isSheared() {
        return (this.entityData.getByte(16) & 16) != 0;
    }

    public void setSheared(boolean value) {
        byte current = this.entityData.getByte(16);
        if (value) {
            this.entityData.set(16, (byte)(current | 16));
        } else {
            this.entityData.set(16, (byte)(current & -17));
        }
    }

    public static int getSheepColor(Random random) {
        int nextInt = random.nextInt(100);
        if (nextInt < 5) {
            return 15;
        } else if (nextInt < 10) {
            return 7;
        } else if (nextInt < 15) {
            return 8;
        } else if (nextInt < 18) {
            return 12;
        } else {
            return random.nextInt(500) == 0 ? 6 : 0;
        }
    }
}
