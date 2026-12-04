package net.minecraft.world.inventory;

import net.minecraft.stats.Achievements;
import net.minecraft.world.Container;
import net.minecraft.world.entity.player.Player;
import net.minecraft.world.item.Item;
import net.minecraft.world.item.ItemInstance;

public class FurnaceResultSlot extends Slot {
    private Player player;

    public FurnaceResultSlot(Player player, Container container, int slot, int x, int y) {
        super(container, slot, x, y);
        this.player = player;
    }

    public boolean mayPlace(ItemInstance item) {
        return false;
    }

    public void onTake(ItemInstance carried) {
        carried.crafted(this.player.level, this.player);
        if (carried.id == Item.ironIngot.id) {
            this.player.awardStat(Achievements.acquireIron, 1);
        }

        if (carried.id == Item.fish_cooked.id) {
            this.player.awardStat(Achievements.cookFish, 1);
        }

        super.onTake(carried);
    }
}
