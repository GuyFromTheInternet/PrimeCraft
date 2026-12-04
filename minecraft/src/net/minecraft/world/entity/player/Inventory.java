package net.minecraft.world.entity.player;

import com.mojang.nbt.CompoundTag;
import com.mojang.nbt.ListTag;
import net.minecraft.world.Container;
import net.minecraft.world.entity.Entity;
import net.minecraft.world.item.ArmorItem;
import net.minecraft.world.item.ItemInstance;
import net.minecraft.world.level.tile.Tile;

public class Inventory implements Container {
    public ItemInstance[] items = new ItemInstance[36];
    public ItemInstance[] armor = new ItemInstance[4];
    public int selected = 0;
    public Player player;
    private ItemInstance carried;
    public boolean changed = false;

    public Inventory(Player player) {
        this.player = player;
    }

    public ItemInstance getSelected() {
        return this.selected < 9 && this.selected >= 0 ? this.items[this.selected] : null;
    }

    private int getSlot(int tileId) {
        for (int i = 0; i < this.items.length; i++) {
            if (this.items[i] != null && this.items[i].id == tileId) {
                return i;
            }
        }

        return -1;
    }

    private int getSlotWithRemainingSpace(ItemInstance item) {
        for (int i = 0; i < this.items.length; i++) {
            if (this.items[i] != null
                && this.items[i].id == item.id
                && this.items[i].isStackable()
                && this.items[i].count < this.items[i].getMaxStackSize()
                && this.items[i].count < this.getMaxStackSize()
                && (!this.items[i].isStackedByData() || this.items[i].getAuxValue() == item.getAuxValue())) {
                return i;
            }
        }

        return -1;
    }

    private int getFreeSlot() {
        for (int i = 0; i < this.items.length; i++) {
            if (this.items[i] == null) {
                return i;
            }
        }

        return -1;
    }

    public void grabTexture(int tileId, boolean creative) {
        int slot = this.getSlot(tileId);
        if (slot >= 0 && slot < 9) {
            this.selected = slot;
        }
    }

    public void swapPaint(int wheel) {
        if (wheel > 0) {
            wheel = 1;
        }

        if (wheel < 0) {
            wheel = -1;
        }

        this.selected -= wheel;

        while (this.selected < 0) {
            this.selected += 9;
        }

        while (this.selected >= 9) {
            this.selected -= 9;
        }
    }

    private int addResource(ItemInstance itemInstance) {
        int type = itemInstance.id;
        int count = itemInstance.count;
        int slot = this.getSlotWithRemainingSpace(itemInstance);
        if (slot < 0) {
            slot = this.getFreeSlot();
        }

        if (slot < 0) {
            return count;
        }

        if (this.items[slot] == null) {
            this.items[slot] = new ItemInstance(type, 0, itemInstance.getAuxValue());
        }

        int toAdd = count;
        if (toAdd > this.items[slot].getMaxStackSize() - this.items[slot].count) {
            toAdd = this.items[slot].getMaxStackSize() - this.items[slot].count;
        }

        if (toAdd > this.getMaxStackSize() - this.items[slot].count) {
            toAdd = this.getMaxStackSize() - this.items[slot].count;
        }

        if (toAdd == 0) {
            return count;
        }

        count -= toAdd;
        this.items[slot].count += toAdd;
        this.items[slot].popTime = 5;
        return count;
    }

    public void tick() {
        for (int i = 0; i < this.items.length; i++) {
            if (this.items[i] != null) {
                this.items[i].tickInInventory(this.player.level, this.player, i, this.selected == i);
            }
        }
    }

    public boolean removeResource(int type) {
        int slot = this.getSlot(type);
        if (slot < 0) {
            return false;
        }

        if (--this.items[slot].count <= 0) {
            this.items[slot] = null;
        }

        return true;
    }

    public boolean add(ItemInstance item) {
        if (item.isDamaged()) {
            int freeSlot = this.getFreeSlot();
            if (freeSlot >= 0) {
                this.items[freeSlot] = ItemInstance.clone(item);
                this.items[freeSlot].popTime = 5;
                item.count = 0;
                return true;
            } else {
                return false;
            }
        } else {
            int count;
            do {
                count = item.count;
                item.count = this.addResource(item);
            } while (item.count > 0 && item.count < count);

            return item.count < count;
        }
    }

    public ItemInstance removeItem(int slot, int count) {
        ItemInstance[] pile = this.items;
        if (slot >= this.items.length) {
            pile = this.armor;
            slot -= this.items.length;
        }

        if (pile[slot] != null) {
            if (pile[slot].count <= count) {
                ItemInstance item = pile[slot];
                pile[slot] = null;
                return item;
            }

            ItemInstance i = pile[slot].remove(count);
            if (pile[slot].count == 0) {
                pile[slot] = null;
            }

            return i;
        } else {
            return null;
        }
    }

    public void setItem(int slot, ItemInstance item) {
        ItemInstance[] pile = this.items;
        if (slot >= pile.length) {
            slot -= pile.length;
            pile = this.armor;
        }

        pile[slot] = item;
    }

    public float getDestroySpeed(Tile tile) {
        float speed = 1.0F;
        if (this.items[this.selected] != null) {
            speed *= this.items[this.selected].getDestroySpeed(tile);
        }

        return speed;
    }

    public ListTag<CompoundTag> save(ListTag<CompoundTag> listTag) {
        for (int i = 0; i < this.items.length; i++) {
            if (this.items[i] != null) {
                CompoundTag tag = new CompoundTag();
                tag.putByte("Slot", (byte)i);
                this.items[i].save(tag);
                listTag.add(tag);
            }
        }

        for (int i = 0; i < this.armor.length; i++) {
            if (this.armor[i] != null) {
                CompoundTag tag = new CompoundTag();
                tag.putByte("Slot", (byte)(i + 100));
                this.armor[i].save(tag);
                listTag.add(tag);
            }
        }

        return listTag;
    }

    public void load(ListTag<CompoundTag> inventoryList) {
        this.items = new ItemInstance[36];
        this.armor = new ItemInstance[4];

        for (int i = 0; i < inventoryList.size(); i++) {
            CompoundTag tag = inventoryList.get(i);
            int slot = tag.getByte("Slot") & 255;
            ItemInstance item = new ItemInstance(tag);
            if (item.getItem() != null) {
                if (slot >= 0 && slot < this.items.length) {
                    this.items[slot] = item;
                }

                if (slot >= 100 && slot < this.armor.length + 100) {
                    this.armor[slot - 100] = item;
                }
            }
        }
    }

    public int getContainerSize() {
        return this.items.length + 4;
    }

    public ItemInstance getItem(int slot) {
        ItemInstance[] pile = this.items;
        if (slot >= pile.length) {
            slot -= pile.length;
            pile = this.armor;
        }

        return pile[slot];
    }

    public String getName() {
        return "Inventory";
    }

    public int getMaxStackSize() {
        return 64;
    }

    public int getAttackDamage(Entity entity) {
        ItemInstance item = this.getItem(this.selected);
        return item != null ? item.getAttackDamage(entity) : 1;
    }

    public boolean canDestroy(Tile tile) {
        if (tile.material.isAlwaysDestroyable()) {
            return true;
        }

        ItemInstance item = this.getItem(this.selected);
        return item != null ? item.canDestroySpecial(tile) : false;
    }

    public ItemInstance getArmor(int layer) {
        return this.armor[layer];
    }

    public int getArmorValue() {
        int defense = 0;
        int left = 0;
        int max = 0;

        for (int i = 0; i < this.armor.length; i++) {
            if (this.armor[i] != null && this.armor[i].getItem() instanceof ArmorItem) {
                int itemMax = this.armor[i].getMaxDamage();
                int damage = this.armor[i].getDamageValue();
                int itemLeft = itemMax - damage;
                left += itemLeft;
                max += itemMax;
                int itemDefense = ((ArmorItem)this.armor[i].getItem()).defense;
                defense += itemDefense;
            }
        }

        return max == 0 ? 0 : (defense - 1) * left / max + 1;
    }

    public void hurtArmor(int i) {
        for (int j = 0; j < this.armor.length; j++) {
            if (this.armor[j] != null && this.armor[j].getItem() instanceof ArmorItem) {
                this.armor[j].hurt(i, this.player);
                if (this.armor[j].count == 0) {
                    this.armor[j].snap(this.player);
                    this.armor[j] = null;
                }
            }
        }
    }

    public void dropAll() {
        for (int i = 0; i < this.items.length; i++) {
            if (this.items[i] != null) {
                this.player.drop(this.items[i], true);
                this.items[i] = null;
            }
        }

        for (int i = 0; i < this.armor.length; i++) {
            if (this.armor[i] != null) {
                this.player.drop(this.armor[i], true);
                this.armor[i] = null;
            }
        }
    }

    public void setChanged() {
        this.changed = true;
    }

    public void setCarried(ItemInstance carried) {
        this.carried = carried;
        this.player.carriedChanged(carried);
    }

    public ItemInstance getCarried() {
        return this.carried;
    }

    public boolean stillValid(Player player) {
        return this.player.removed ? false : !(player.distanceToSqr(this.player) > 64.0);
    }

    public boolean contains(ItemInstance b) {
        for (int i = 0; i < this.armor.length; i++) {
            if (this.armor[i] != null && this.armor[i].matchesThis(b)) {
                return true;
            }
        }

        for (int i = 0; i < this.items.length; i++) {
            if (this.items[i] != null && this.items[i].matchesThis(b)) {
                return true;
            }
        }

        return false;
    }
}
