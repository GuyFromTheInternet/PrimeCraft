//! What the chest, the dispenser and the furnace share of `world.Container`: their slots, and the bodies of
//! `removeItem`, `setItem` and the `Items` list in their NBT, which the three classes repeated word for word.
//!
//! `impl Container` for them is written when WP06's `Container` trait lands; until then each class has Java's
//! methods as inherent methods.

use crate::item::ItemStack;
use pc_nbt::{CompoundTag, ListTag};

/// `items[slot]`: the stack in a slot, `None` past the end as well as for an empty slot.
pub(crate) fn get(items: &[Option<ItemStack>], slot: i32) -> Option<&ItemStack> {
    items.get(slot as usize).and_then(|s| s.as_ref())
}

/// `removeItem(slot, count)`: the whole stack if it has `count` or fewer, else `count` taken off it. The caller
/// marks the block entity changed where Java called `setChanged`.
pub(crate) fn remove_item(items: &mut [Option<ItemStack>], slot: i32, count: i32) -> Option<ItemStack> {
    let s = items.get_mut(slot as usize)?;
    let stack = s.as_mut()?;
    if stack.count <= count {
        return s.take();
    }
    let taken = stack.remove(count);
    if stack.count == 0 {
        *s = None;
    }
    Some(taken)
}

/// `setItem(slot, item)`: a stack bigger than `max` is cut down to it.
pub(crate) fn set_item(items: &mut [Option<ItemStack>], slot: i32, item: Option<ItemStack>, max: i32) {
    let mut item = item;
    if let Some(stack) = &mut item
        && stack.count > max
    {
        stack.count = max;
    }
    items[slot as usize] = item;
}

/// The `Items` list: every stack with its slot as a byte, in slot order.
pub(crate) fn save_items(items: &[Option<ItemStack>]) -> ListTag {
    let mut tags = Vec::new();
    for (i, s) in items.iter().enumerate() {
        if let Some(s) = s {
            let mut tag = CompoundTag::new();
            tag.put_byte("Slot", i as i8);
            s.save(&mut tag);
            tags.push(tag);
        }
    }
    if tags.is_empty() { ListTag::new() } else { ListTag::from(tags) }
}

/// Reads the `Items` list into `size` new slots. `unsigned` says whether the slot byte is read as `& 255` (chest and
/// dispenser) or as a signed byte (furnace); either way a slot outside the array is skipped.
pub(crate) fn load_items(tag: &CompoundTag, size: usize, unsigned: bool) -> Vec<Option<ItemStack>> {
    let mut items: Vec<Option<ItemStack>> = vec![None; size];
    for t in tag.get_list("Items").compounds() {
        let byte = t.get_byte("Slot");
        let slot = if unsigned { (byte as i32) & 255 } else { byte as i32 };
        if slot >= 0 && (slot as usize) < items.len() {
            items[slot as usize] = Some(ItemStack::from_tag(t));
        }
    }
    items
}
