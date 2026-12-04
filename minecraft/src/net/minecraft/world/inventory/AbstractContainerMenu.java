package net.minecraft.world.inventory;

import java.util.ArrayList;
import java.util.HashSet;
import java.util.List;
import java.util.Set;
import net.minecraft.world.Container;
import net.minecraft.world.entity.player.Inventory;
import net.minecraft.world.entity.player.Player;
import net.minecraft.world.item.ItemInstance;

public abstract class AbstractContainerMenu {
    public List<ItemInstance> lastSlots = new ArrayList<>();
    public List<Slot> slots = new ArrayList<>();
    public int containerId = 0;
    private short changeUid = 0;
    protected List<ContainerListener> containerListeners = new ArrayList<>();
    private Set<Player> unSynchedPlayers = new HashSet<>();

    protected void addSlot(Slot slot) {
        slot.index = this.slots.size();
        this.slots.add(slot);
        this.lastSlots.add(null);
    }

    public void broadcastChanges() {
        for (int slotIndex = 0; slotIndex < this.slots.size(); slotIndex++) {
            ItemInstance current = this.slots.get(slotIndex).getItem();
            ItemInstance expected = this.lastSlots.get(slotIndex);
            if (!ItemInstance.matches(expected, current)) {
                expected = current == null ? null : current.copy();
                this.lastSlots.set(slotIndex, expected);

                for (int i = 0; i < this.containerListeners.size(); i++) {
                    this.containerListeners.get(i).slotChanged(this, slotIndex, expected);
                }
            }
        }
    }

    public Slot getSlot(int index) {
        return this.slots.get(index);
    }

    public ItemInstance shiftClicked(int slotIndex) {
        Slot slot = this.slots.get(slotIndex);
        return slot != null ? slot.getItem() : null;
    }

    public ItemInstance clicked(int slotIndex, int buttonNum, boolean shiftDown, Player player) {
        ItemInstance copy = null;
        if (buttonNum == 0 || buttonNum == 1) {
            Inventory inventory = player.inventory;
            if (slotIndex == -999) {
                if (inventory.getCarried() != null && slotIndex == -999) {
                    if (buttonNum == 0) {
                        player.drop(inventory.getCarried());
                        inventory.setCarried(null);
                    }

                    if (buttonNum == 1) {
                        player.drop(inventory.getCarried().remove(1));
                        if (inventory.getCarried().count == 0) {
                            inventory.setCarried(null);
                        }
                    }
                }
            } else if (shiftDown) {
                ItemInstance item = this.shiftClicked(slotIndex);
                if (item != null) {
                    int count = item.count;
                    copy = item.copy();
                    Slot slot = this.slots.get(slotIndex);
                    if (slot != null && slot.getItem() != null) {
                        int newCount = slot.getItem().count;
                        if (newCount < count) {
                            this.clicked(slotIndex, buttonNum, shiftDown, player);
                        }
                    }
                }
            } else {
                Slot slot = this.slots.get(slotIndex);
                if (slot != null) {
                    slot.setChanged();
                    ItemInstance item = slot.getItem();
                    ItemInstance carried = inventory.getCarried();
                    if (item != null) {
                        copy = item.copy();
                    }

                    if (item == null) {
                        if (carried != null && slot.mayPlace(carried)) {
                            int count = buttonNum == 0 ? carried.count : 1;
                            if (count > slot.getMaxStackSize()) {
                                count = slot.getMaxStackSize();
                            }

                            slot.set(carried.remove(count));
                            if (carried.count == 0) {
                                inventory.setCarried(null);
                            }
                        }
                    } else if (carried == null) {
                        int taken = buttonNum == 0 ? item.count : (item.count + 1) / 2;
                        ItemInstance remove = slot.remove(taken);
                        inventory.setCarried(remove);
                        if (item.count == 0) {
                            slot.set(null);
                        }

                        slot.onTake(inventory.getCarried());
                    } else if (slot.mayPlace(carried)) {
                        if (item.id != carried.id || item.isStackedByData() && item.getAuxValue() != carried.getAuxValue()) {
                            if (carried.count <= slot.getMaxStackSize()) {
                                ItemInstance tmp = item;
                                slot.set(carried);
                                inventory.setCarried(tmp);
                            }
                        } else {
                            int count = buttonNum == 0 ? carried.count : 1;
                            if (count > slot.getMaxStackSize() - item.count) {
                                count = slot.getMaxStackSize() - item.count;
                            }

                            if (count > carried.getMaxStackSize() - item.count) {
                                count = carried.getMaxStackSize() - item.count;
                            }

                            carried.remove(count);
                            if (carried.count == 0) {
                                inventory.setCarried(null);
                            }

                            item.count += count;
                        }
                    } else if (item.id == carried.id
                        && carried.getMaxStackSize() > 1
                        && (!item.isStackedByData() || item.getAuxValue() == carried.getAuxValue())) {
                        int count = item.count;
                        if (count > 0 && count + carried.count <= carried.getMaxStackSize()) {
                            carried.count += count;
                            item.remove(count);
                            if (item.count == 0) {
                                slot.set(null);
                            }

                            slot.onTake(inventory.getCarried());
                        }
                    }
                }
            }
        }

        return copy;
    }

    public void removed(Player player) {
        Inventory inventory = player.inventory;
        if (inventory.getCarried() != null) {
            player.drop(inventory.getCarried());
            inventory.setCarried(null);
        }
    }

    public void slotsChanged(Container container) {
        this.broadcastChanges();
    }

    public void setItem(int index, ItemInstance item) {
        this.getSlot(index).set(item);
    }

    public void setAll(ItemInstance[] items) {
        for (int index = 0; index < items.length; index++) {
            this.getSlot(index).set(items[index]);
        }
    }

    public void setData(int id, int value) {
    }

    public short backup(Inventory inventory) {
        this.changeUid++;
        return this.changeUid;
    }

    public void deleteBackup(short changeUid) {
    }

    public void rollbackToBackup(short changeUid) {
    }

    public abstract boolean stillValid(Player player);

    protected void moveItemTo(ItemInstance source, int startSlot, int endSlot, boolean backwards) {
        int destSlot = startSlot;
        if (backwards) {
            destSlot = endSlot - 1;
        }

        if (source.isStackable()) {
            while (source.count > 0 && (!backwards && destSlot < endSlot || backwards && destSlot >= startSlot)) {
                Slot slot = this.slots.get(destSlot);
                ItemInstance item = slot.getItem();
                if (item != null && item.id == source.id && (!source.isStackedByData() || source.getAuxValue() == item.getAuxValue())) {
                    int count = item.count + source.count;
                    if (count <= source.getMaxStackSize()) {
                        source.count = 0;
                        item.count = count;
                        slot.setChanged();
                    } else if (item.count < source.getMaxStackSize()) {
                        source.count = source.count - (source.getMaxStackSize() - item.count);
                        item.count = source.getMaxStackSize();
                        slot.setChanged();
                    }
                }

                if (backwards) {
                    destSlot--;
                } else {
                    destSlot++;
                }
            }
        }

        if (source.count > 0) {
            if (backwards) {
                destSlot = endSlot - 1;
            } else {
                destSlot = startSlot;
            }

            while (!backwards && destSlot < endSlot || backwards && destSlot >= startSlot) {
                Slot slot = this.slots.get(destSlot);
                ItemInstance item = slot.getItem();
                if (item == null) {
                    slot.set(source.copy());
                    slot.setChanged();
                    source.count = 0;
                    break;
                }

                if (backwards) {
                    destSlot--;
                } else {
                    destSlot++;
                }
            }
        }
    }
}
