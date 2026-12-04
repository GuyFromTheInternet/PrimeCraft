package net.minecraft.world.item;

import net.minecraft.client.renderer.texture.Icon;
import com.mojang.nbt.CompoundTag;
import net.minecraft.stats.Stats;
import net.minecraft.world.entity.Entity;
import net.minecraft.world.entity.Mob;
import net.minecraft.world.entity.player.Player;
import net.minecraft.world.level.Level;
import net.minecraft.world.level.tile.Tile;

public final class ItemInstance {
    public int count = 0;
    public int popTime;
    public int id;
    private int auxValue;

    public ItemInstance(Tile tile) {
        this(tile, 1);
    }

    public ItemInstance(Tile tile, int count) {
        this(tile.id, count, 0);
    }

    public ItemInstance(Tile tile, int count, int auxValue) {
        this(tile.id, count, auxValue);
    }

    public ItemInstance(Item item) {
        this(item.id, 1, 0);
    }

    public ItemInstance(Item item, int count) {
        this(item.id, count, 0);
    }

    public ItemInstance(Item item, int count, int auxValue) {
        this(item.id, count, auxValue);
    }

    public ItemInstance(int id, int count, int damage) {
        this.id = id;
        this.count = count;
        this.auxValue = damage;
    }

    public ItemInstance(CompoundTag compoundTag) {
        this.load(compoundTag);
    }

    public ItemInstance remove(int count) {
        this.count -= count;
        return new ItemInstance(this.id, count, this.auxValue);
    }

    public Item getItem() {
        return Item.items[this.id];
    }

    public Icon getIcon() {
        return this.getItem().getIcon(this);
    }

    public boolean useOn(Player player, Level level, int x, int y, int z, int face) {
        boolean result = this.getItem().useOn(this, player, level, x, y, z, face);
        if (result) {
            player.awardStat(Stats.itemUsed[this.id], 1);
        }

        return result;
    }

    public float getDestroySpeed(Tile tile) {
        return this.getItem().getDestroySpeed(this, tile);
    }

    public ItemInstance use(Level level, Player player) {
        return this.getItem().use(this, level, player);
    }

    public CompoundTag save(CompoundTag compoundTag) {
        compoundTag.putShort("id", (short)this.id);
        compoundTag.putByte("Count", (byte)this.count);
        compoundTag.putShort("Damage", (short)this.auxValue);
        return compoundTag;
    }

    public void load(CompoundTag compoundTag) {
        this.id = compoundTag.getShort("id");
        this.count = compoundTag.getByte("Count");
        this.auxValue = compoundTag.getShort("Damage");
    }

    public int getMaxStackSize() {
        return this.getItem().getMaxStackSize();
    }

    public boolean isStackable() {
        return this.getMaxStackSize() > 1 && (!this.isDamageableItem() || !this.isDamaged());
    }

    public boolean isDamageableItem() {
        return Item.items[this.id].getMaxDamage() > 0;
    }

    public boolean isStackedByData() {
        return Item.items[this.id].isStackedByData();
    }

    public boolean isDamaged() {
        return this.isDamageableItem() && this.auxValue > 0;
    }

    public int getDamageValue() {
        return this.auxValue;
    }

    public int getAuxValue() {
        return this.auxValue;
    }

    public void setAuxValue(int value) {
        this.auxValue = value;
    }

    public int getMaxDamage() {
        return Item.items[this.id].getMaxDamage();
    }

    public void hurt(int i, Entity e) {
        if (this.isDamageableItem()) {
            this.auxValue += i;
            if (this.auxValue > this.getMaxDamage()) {
                if (e instanceof Player) {
                    ((Player)e).awardStat(Stats.itemBroken[this.id], 1);
                }

                this.count--;
                if (this.count < 0) {
                    this.count = 0;
                }

                this.auxValue = 0;
            }
        }
    }

    public void hurtEnemy(Mob mob, Player player) {
        boolean result = Item.items[this.id].hurtEnemy(this, mob, player);
        if (result) {
            player.awardStat(Stats.itemUsed[this.id], 1);
        }
    }

    public void mineBlock(int tile, int x, int y, int z, Player player) {
        boolean result = Item.items[this.id].mineBlock(this, tile, x, y, z, player);
        if (result) {
            player.awardStat(Stats.itemUsed[this.id], 1);
        }
    }

    public int getAttackDamage(Entity entity) {
        return Item.items[this.id].getAttackDamage(entity);
    }

    public boolean canDestroySpecial(Tile tile) {
        return Item.items[this.id].canDestroySpecial(tile);
    }

    public void snap(Player player) {
    }

    public void interactEnemy(Mob mob) {
        Item.items[this.id].interactEnemy(this, mob);
    }

    public ItemInstance copy() {
        return new ItemInstance(this.id, this.count, this.auxValue);
    }

    public static boolean matches(ItemInstance a, ItemInstance b) {
        if (a == null && b == null) {
            return true;
        } else {
            return a != null && b != null ? a.matches(b) : false;
        }
    }

    private boolean matches(ItemInstance b) {
        if (this.count != b.count) {
            return false;
        } else {
            return this.id != b.id ? false : this.auxValue == b.auxValue;
        }
    }

    public boolean sameItem(ItemInstance b) {
        return this.id == b.id && this.auxValue == b.auxValue;
    }

    public String getDescriptionId() {
        return Item.items[this.id].getDescriptionId(this);
    }

    public static ItemInstance clone(ItemInstance item) {
        return item == null ? null : item.copy();
    }

    public String toString() {
        return this.count + "x" + Item.items[this.id].getDescriptionId() + "@" + this.auxValue;
    }

    public void tickInInventory(Level level, Entity e, int slot, boolean selected) {
        if (this.popTime > 0) {
            this.popTime--;
        }

        Item.items[this.id].tickInInventory(this, level, e, slot, selected);
    }

    public void crafted(Level level, Player player) {
        player.awardStat(Stats.itemCrafted[this.id], this.count);
        Item.items[this.id].crafted(this, level, player);
    }

    public boolean matchesThis(ItemInstance b) {
        return this.id == b.id && this.count == b.count && this.auxValue == b.auxValue;
    }
}
