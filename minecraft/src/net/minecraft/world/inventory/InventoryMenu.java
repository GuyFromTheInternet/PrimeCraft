package net.minecraft.world.inventory;

import net.minecraft.world.Container;
import net.minecraft.world.entity.player.Inventory;
import net.minecraft.world.entity.player.Player;
import net.minecraft.world.item.ArmorItem;
import net.minecraft.world.item.ItemInstance;
import net.minecraft.world.item.crafting.Recipes;
import net.minecraft.world.level.tile.Tile;

public class InventoryMenu extends AbstractContainerMenu {
    public CraftingContainer craftSlots = new CraftingContainer(this, 2, 2);
    public Container resultSlots = new ResultContainer();
    public boolean active = false;

    public InventoryMenu(Inventory inventory) {
        this(inventory, true);
    }

    public InventoryMenu(Inventory inventory, boolean active) {
        this.active = active;
        this.addSlot(new ResultSlot(inventory.player, this.craftSlots, this.resultSlots, 0, 144, 36));

        for (int i = 0; i < 2; i++) {
            for (int j = 0; j < 2; j++) {
                this.addSlot(new Slot(this.craftSlots, j + i * 2, 88 + j * 18, 26 + i * 18));
            }
        }

        for (int i = 0; i < 4; i++) {
            final int slot = i;
            this.addSlot(new Slot(inventory, inventory.getContainerSize() - 1 - i, 8, 8 + i * 18) {
                public int getMaxStackSize() {
                    return 1;
                }

                public boolean mayPlace(ItemInstance item) {
                    if (item.getItem() instanceof ArmorItem) {
                        return ((ArmorItem)item.getItem()).slot == slot;
                    } else {
                        return item.getItem().id == Tile.pumpkin.id ? slot == 0 : false;
                    }
                }
            });
        }

        for (int i = 0; i < 3; i++) {
            for (int j = 0; j < 9; j++) {
                this.addSlot(new Slot(inventory, j + (i + 1) * 9, 8 + j * 18, 84 + i * 18));
            }
        }

        for (int slot = 0; slot < 9; slot++) {
            this.addSlot(new Slot(inventory, slot, 8 + slot * 18, 142));
        }

        this.slotsChanged(this.craftSlots);
    }

    public void slotsChanged(Container container) {
        this.resultSlots.setItem(0, Recipes.getInstance().getItemFor(this.craftSlots));
    }

    public void removed(Player player) {
        super.removed(player);

        for (int slot = 0; slot < 4; slot++) {
            ItemInstance item = this.craftSlots.getItem(slot);
            if (item != null) {
                player.drop(item);
                this.craftSlots.setItem(slot, null);
            }
        }
    }

    public boolean stillValid(Player player) {
        return true;
    }

    public ItemInstance shiftClicked(int slotIndex) {
        ItemInstance copy = null;
        Slot slot = this.slots.get(slotIndex);
        if (slot != null && slot.hasItem()) {
            ItemInstance item = slot.getItem();
            copy = item.copy();
            if (slotIndex == 0) {
                this.moveItemTo(item, 9, 45, true);
            } else if (slotIndex >= 9 && slotIndex < 36) {
                this.moveItemTo(item, 36, 45, false);
            } else if (slotIndex >= 36 && slotIndex < 45) {
                this.moveItemTo(item, 9, 36, false);
            } else {
                this.moveItemTo(item, 9, 45, false);
            }

            if (item.count == 0) {
                slot.set(null);
            } else {
                slot.setChanged();
            }

            if (item.count == copy.count) {
                return null;
            }

            slot.onTake(item);
        }

        return copy;
    }
}
