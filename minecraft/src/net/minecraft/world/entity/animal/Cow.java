package net.minecraft.world.entity.animal;

import com.mojang.nbt.CompoundTag;
import net.minecraft.world.entity.player.Player;
import net.minecraft.world.item.Item;
import net.minecraft.world.item.ItemInstance;
import net.minecraft.world.level.Level;

public class Cow extends Animal {
    public Cow(Level level) {
        super(level);
        this.textureName = "/mob/cow.png";
        this.setSize(0.9F, 1.3F);
    }

    public void addAdditonalSaveData(CompoundTag tag) {
        super.addAdditonalSaveData(tag);
    }

    public void readAdditionalSaveData(CompoundTag tag) {
        super.readAdditionalSaveData(tag);
    }

    protected String getAmbientSound() {
        return "mob.cow";
    }

    protected String getHurtSound() {
        return "mob.cowhurt";
    }

    protected String getDeathSound() {
        return "mob.cowhurt";
    }

    protected float getSoundVolume() {
        return 0.4F;
    }

    protected int getDeathLoot() {
        return Item.leather.id;
    }

    public boolean interact(Player player) {
        ItemInstance item = player.inventory.getSelected();
        if (item != null && item.id == Item.bucket_empty.id) {
            player.inventory.setItem(player.inventory.selected, new ItemInstance(Item.milk));
            return true;
        } else {
            return false;
        }
    }
}
