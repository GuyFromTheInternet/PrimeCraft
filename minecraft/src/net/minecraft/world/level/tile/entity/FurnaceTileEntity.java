package net.minecraft.world.level.tile.entity;

import com.mojang.nbt.CompoundTag;
import com.mojang.nbt.ListTag;
import net.minecraft.world.Container;
import net.minecraft.world.entity.player.Player;
import net.minecraft.world.item.Item;
import net.minecraft.world.item.ItemInstance;
import net.minecraft.world.item.crafting.FurnaceRecipes;
import net.minecraft.world.level.material.Material;
import net.minecraft.world.level.tile.FurnaceTile;
import net.minecraft.world.level.tile.Tile;

public class FurnaceTileEntity extends TileEntity implements Container {
    private ItemInstance[] items = new ItemInstance[3];
    public int litTime = 0;
    public int litDuration = 0;
    public int tickCount = 0;

    public int getContainerSize() {
        return this.items.length;
    }

    public ItemInstance getItem(int slot) {
        return this.items[slot];
    }

    public ItemInstance removeItem(int slot, int count) {
        if (this.items[slot] != null) {
            if (this.items[slot].count <= count) {
                ItemInstance item = this.items[slot];
                this.items[slot] = null;
                return item;
            }

            ItemInstance i = this.items[slot].remove(count);
            if (this.items[slot].count == 0) {
                this.items[slot] = null;
            }

            return i;
        } else {
            return null;
        }
    }

    public void setItem(int slot, ItemInstance item) {
        this.items[slot] = item;
        if (item != null && item.count > this.getMaxStackSize()) {
            item.count = this.getMaxStackSize();
        }
    }

    public String getName() {
        return "Furnace";
    }

    public void load(CompoundTag base) {
        super.load(base);
        ListTag inventoryList = base.getList("Items");
        this.items = new ItemInstance[this.getContainerSize()];

        for (int i = 0; i < inventoryList.size(); i++) {
            CompoundTag tag = (CompoundTag)inventoryList.get(i);
            byte slot = tag.getByte("Slot");
            if (slot >= 0 && slot < this.items.length) {
                this.items[slot] = new ItemInstance(tag);
            }
        }

        this.litTime = base.getShort("BurnTime");
        this.tickCount = base.getShort("CookTime");
        this.litDuration = this.getBurnDuration(this.items[1]);
    }

    public void save(CompoundTag base) {
        super.save(base);
        base.putShort("BurnTime", (short)this.litTime);
        base.putShort("CookTime", (short)this.tickCount);
        ListTag listTag = new ListTag();

        for (int i = 0; i < this.items.length; i++) {
            if (this.items[i] != null) {
                CompoundTag tag = new CompoundTag();
                tag.putByte("Slot", (byte)i);
                this.items[i].save(tag);
                listTag.add(tag);
            }
        }

        base.put("Items", listTag);
    }

    public int getMaxStackSize() {
        return 64;
    }

    public int getBurnProgress(int max) {
        return this.tickCount * max / 200;
    }

    public int getLitProgress(int max) {
        if (this.litDuration == 0) {
            this.litDuration = 200;
        }

        return this.litTime * max / this.litDuration;
    }

    public boolean isLit() {
        return this.litTime > 0;
    }

    public void tick() {
        boolean wasLit = this.litTime > 0;
        boolean changed = false;
        if (this.litTime > 0) {
            this.litTime--;
        }

        if (!this.level.isOnline) {
            if (this.litTime == 0 && this.canBurn()) {
                this.litDuration = this.litTime = this.getBurnDuration(this.items[1]);
                if (this.litTime > 0) {
                    changed = true;
                    if (this.items[1] != null) {
                        this.items[1].count--;
                        if (this.items[1].count == 0) {
                            this.items[1] = null;
                        }
                    }
                }
            }

            if (this.isLit() && this.canBurn()) {
                this.tickCount++;
                if (this.tickCount == 200) {
                    this.tickCount = 0;
                    this.burn();
                    changed = true;
                }
            } else {
                this.tickCount = 0;
            }

            if (wasLit != this.litTime > 0) {
                changed = true;
                FurnaceTile.setLit(this.litTime > 0, this.level, this.x, this.y, this.z);
            }
        }

        if (changed) {
            this.setChanged();
        }
    }

    private boolean canBurn() {
        if (this.items[0] == null) {
            return false;
        } else {
            ItemInstance burnResult = FurnaceRecipes.getInstance().getResult(this.items[0].getItem().id);
            if (burnResult == null) {
                return false;
            } else if (this.items[2] == null) {
                return true;
            } else if (!this.items[2].sameItem(burnResult)) {
                return false;
            } else {
                return this.items[2].count < this.getMaxStackSize() && this.items[2].count < this.items[2].getMaxStackSize()
                    ? true
                    : this.items[2].count < burnResult.getMaxStackSize();
            }
        }
    }

    public void burn() {
        if (this.canBurn()) {
            ItemInstance result = FurnaceRecipes.getInstance().getResult(this.items[0].getItem().id);
            if (this.items[2] == null) {
                this.items[2] = result.copy();
            } else if (this.items[2].id == result.id) {
                this.items[2].count++;
            }

            this.items[0].count--;
            if (this.items[0].count <= 0) {
                this.items[0] = null;
            }
        }
    }

    private int getBurnDuration(ItemInstance itemInstance) {
        if (itemInstance == null) {
            return 0;
        } else {
            int id = itemInstance.getItem().id;
            if (id < 256 && Tile.tiles[id].material == Material.wood) {
                return 300;
            } else if (id == Item.stick.id) {
                return 100;
            } else if (id == Item.coal.id) {
                return 1600;
            } else if (id == Item.bucket_lava.id) {
                return 20000;
            } else {
                return id == Tile.sapling.id ? 100 : 0;
            }
        }
    }

    public boolean stillValid(Player player) {
        return this.level.getTileEntity(this.x, this.y, this.z) != this ? false : !(player.distanceToSqr(this.x + 0.5, this.y + 0.5, this.z + 0.5) > 64.0);
    }
}
