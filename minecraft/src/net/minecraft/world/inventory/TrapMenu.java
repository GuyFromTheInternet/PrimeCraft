package net.minecraft.world.inventory;

import net.minecraft.world.Container;
import net.minecraft.world.entity.player.Player;
import net.minecraft.world.level.tile.entity.DispenserTileEntity;

public class TrapMenu extends AbstractContainerMenu {
    private DispenserTileEntity trap;

    public TrapMenu(Container inventory, DispenserTileEntity trap) {
        this.trap = trap;

        for (int i = 0; i < 3; i++) {
            for (int j = 0; j < 3; j++) {
                this.addSlot(new Slot(trap, j + i * 3, 62 + j * 18, 17 + i * 18));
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
    }

    public boolean stillValid(Player player) {
        return this.trap.stillValid(player);
    }
}
