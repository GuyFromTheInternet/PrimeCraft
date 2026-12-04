package net.minecraft.world.inventory;

import net.minecraft.world.Container;
import net.minecraft.world.entity.player.Inventory;
import net.minecraft.world.entity.player.Player;
import net.minecraft.world.item.ItemInstance;
import net.minecraft.world.item.crafting.Recipes;
import net.minecraft.world.level.Level;
import net.minecraft.world.level.tile.Tile;

public class CraftingMenu extends AbstractContainerMenu {
    public CraftingContainer craftSlots = new CraftingContainer(this, 3, 3);
    public Container resultSlots = new ResultContainer();
    private Level level;
    private int x;
    private int y;
    private int z;

    public CraftingMenu(Inventory inventory, Level level, int x, int y, int z) {
        this.level = level;
        this.x = x;
        this.y = y;
        this.z = z;
        this.addSlot(new ResultSlot(inventory.player, this.craftSlots, this.resultSlots, 0, 124, 35));

        for (int i = 0; i < 3; i++) {
            for (int j = 0; j < 3; j++) {
                this.addSlot(new Slot(this.craftSlots, j + i * 3, 30 + j * 18, 17 + i * 18));
            }
        }

        for (int i = 0; i < 3; i++) {
            for (int j = 0; j < 9; j++) {
                this.addSlot(new Slot(inventory, j + i * 9 + 9, 8 + j * 18, 84 + i * 18));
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
        if (!this.level.isOnline) {
            for (int slot = 0; slot < 9; slot++) {
                ItemInstance item = this.craftSlots.getItem(slot);
                if (item != null) {
                    player.drop(item);
                }
            }
        }
    }

    public boolean stillValid(Player player) {
        return this.level.getTile(this.x, this.y, this.z) != Tile.workBench.id
            ? false
            : !(player.distanceToSqr(this.x + 0.5, this.y + 0.5, this.z + 0.5) > 64.0);
    }

    public ItemInstance shiftClicked(int slotIndex) {
        ItemInstance copy = null;
        Slot slot = this.slots.get(slotIndex);
        if (slot != null && slot.hasItem()) {
            ItemInstance item = slot.getItem();
            copy = item.copy();
            if (slotIndex == 0) {
                this.moveItemTo(item, 10, 46, true);
            } else if (slotIndex >= 10 && slotIndex < 37) {
                this.moveItemTo(item, 37, 46, false);
            } else if (slotIndex >= 37 && slotIndex < 46) {
                this.moveItemTo(item, 10, 37, false);
            } else {
                this.moveItemTo(item, 10, 46, false);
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
