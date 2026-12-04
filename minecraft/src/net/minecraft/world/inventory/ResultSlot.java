package net.minecraft.world.inventory;

import net.minecraft.stats.Achievements;
import net.minecraft.world.Container;
import net.minecraft.world.entity.player.Player;
import net.minecraft.world.item.Item;
import net.minecraft.world.item.ItemInstance;
import net.minecraft.world.level.tile.Tile;

public class ResultSlot extends Slot {
    private final Container craftSlots;
    private Player player;

    public ResultSlot(Player player, Container craftSlots, Container container, int slot, int x, int y) {
        super(container, slot, x, y);
        this.player = player;
        this.craftSlots = craftSlots;
    }

    public boolean mayPlace(ItemInstance item) {
        return false;
    }

    public void onTake(ItemInstance carried) {
        carried.crafted(this.player.level, this.player);
        if (carried.id == Tile.workBench.id) {
            this.player.awardStat(Achievements.buildWorkBench, 1);
        } else if (carried.id == Item.pickAxe_wood.id) {
            this.player.awardStat(Achievements.buildPickaxe, 1);
        } else if (carried.id == Tile.furnace.id) {
            this.player.awardStat(Achievements.buildFurnace, 1);
        } else if (carried.id == Item.hoe_wood.id) {
            this.player.awardStat(Achievements.buildHoe, 1);
        } else if (carried.id == Item.bread.id) {
            this.player.awardStat(Achievements.makeBread, 1);
        } else if (carried.id == Item.cake.id) {
            this.player.awardStat(Achievements.bakeCake, 1);
        } else if (carried.id == Item.pickAxe_stone.id) {
            this.player.awardStat(Achievements.buildBetterPickaxe, 1);
        } else if (carried.id == Item.sword_wood.id) {
            this.player.awardStat(Achievements.buildSword, 1);
        }

        for (int slot = 0; slot < this.craftSlots.getContainerSize(); slot++) {
            ItemInstance item = this.craftSlots.getItem(slot);
            if (item != null) {
                this.craftSlots.removeItem(slot, 1);
                if (item.getItem().hasCraftingRemainingItem()) {
                    this.craftSlots.setItem(slot, new ItemInstance(item.getItem().getCraftingRemainingItem()));
                }
            }
        }
    }
}
