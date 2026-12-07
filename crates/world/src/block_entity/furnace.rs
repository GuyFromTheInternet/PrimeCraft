//! `world.level.tile.entity.FurnaceTileEntity`: a furnace's three slots (input, fuel, result), its fire and its
//! cooking (Java: `FurnaceTileEntity`).

use super::{BlockEntity, BlockEntityBase, block_entity_load, block_entity_save, container};
use crate::block::{blocks, furnace};
use crate::entity::Entity;
use crate::ids::{block as tile, item};
use crate::item::ItemStack;
use crate::item::crafting::FurnaceRecipes;
use crate::level::Level;
use crate::material;
use pc_nbt::CompoundTag;
use std::any::Any;

/// See the module docs.
#[derive(Clone, Debug)]
pub struct FurnaceBlockEntity {
    pub base: BlockEntityBase,
    items: Vec<Option<ItemStack>>,
    /// Ticks of fire left.
    pub lit_time: i32,
    /// How long the last fuel burnt for, for the flame in the menu.
    pub lit_duration: i32,
    /// Ticks the input has cooked, up to 200.
    pub tick_count: i32,
}

impl Default for FurnaceBlockEntity {
    fn default() -> Self {
        Self::new()
    }
}

/// `FurnaceRecipes.getInstance().getResult(id)`: what one of the input makes.
fn furnace_result(id: i32) -> Option<ItemStack> {
    FurnaceRecipes::get_instance().get_result(id).cloned()
}

impl FurnaceBlockEntity {
    pub fn new() -> Self {
        FurnaceBlockEntity {
            base: BlockEntityBase::default(),
            items: vec![None; 3],
            lit_time: 0,
            lit_duration: 0,
            tick_count: 0,
        }
    }

    pub fn get_container_size(&self) -> i32 {
        self.items.len() as i32
    }

    pub fn get_item(&self, slot: i32) -> Option<&ItemStack> {
        container::get(&self.items, slot)
    }

    /// `removeItem`. Unlike the chest's, it does not mark the furnace changed.
    pub fn remove_item(&mut self, slot: i32, count: i32) -> Option<ItemStack> {
        container::remove_item(&mut self.items, slot, count)
    }

    /// `setItem`. Unlike the chest's, it does not mark the furnace changed.
    pub fn set_item(&mut self, slot: i32, item: Option<ItemStack>) {
        let max = self.get_max_stack_size();
        container::set_item(&mut self.items, slot, item, max);
    }

    pub fn get_name(&self) -> &'static str {
        "Furnace"
    }

    pub fn get_max_stack_size(&self) -> i32 {
        64
    }

    /// `setChanged`: the level hears of it at the next block entity tick (see [`BlockEntityBase::changed`]).
    pub fn set_changed(&mut self) {
        self.base.changed = true;
    }

    pub fn still_valid(&self, level: &Level, player: &dyn Entity) -> bool {
        super::still_valid(self, level, player)
    }

    /// `getBurnProgress(max)`: the arrow in the menu.
    pub fn get_burn_progress(&self, max: i32) -> i32 {
        self.tick_count * max / 200
    }

    /// `getLitProgress(max)`: the flame in the menu. A duration of 0 becomes 200, as Java set it here.
    pub fn get_lit_progress(&mut self, max: i32) -> i32 {
        if self.lit_duration == 0 {
            self.lit_duration = 200;
        }
        self.lit_time * max / self.lit_duration
    }

    pub fn is_lit(&self) -> bool {
        self.lit_time > 0
    }

    /// `canBurn`: there is input with a result, and room for it.
    fn can_burn(&self) -> bool {
        let Some(input) = &self.items[0] else { return false };
        let Some(result) = furnace_result(input.id) else { return false };
        match &self.items[2] {
            None => true,
            Some(out) if !out.same_item(&result) => false,
            Some(out) => {
                if out.count < self.get_max_stack_size() && out.count < out.get_max_stack_size() {
                    true
                } else {
                    out.count < result.get_max_stack_size()
                }
            }
        }
    }

    /// `burn`: one input becomes one result.
    pub fn burn(&mut self) {
        if !self.can_burn() {
            return;
        }
        let Some(input) = &self.items[0] else { return };
        let Some(result) = furnace_result(input.id) else { return };
        match &mut self.items[2] {
            None => self.items[2] = Some(result.copy()),
            Some(out) if out.id == result.id => out.count += 1,
            Some(_) => {}
        }
        if let Some(input) = &mut self.items[0] {
            input.count -= 1;
            if input.count <= 0 {
                self.items[0] = None;
            }
        }
    }

    /// `getBurnDuration(item)`: how many ticks a fuel burns. Any wooden block burns 300.
    pub fn get_burn_duration(item: Option<&ItemStack>) -> i32 {
        let Some(item) = item else { return 0 };
        let id = item.id;
        if id < 256 && blocks().get(id).is_some_and(|b| *b.material() == material::WOOD) {
            300
        } else if id == item::STICK {
            100
        } else if id == item::COAL {
            1600
        } else if id == item::BUCKET_LAVA {
            20000
        } else if id == tile::SAPLING {
            100
        } else {
            0
        }
    }
}

container::impl_container!(FurnaceBlockEntity, {
    /// The furnace's progress as `FurnaceMenu` numbers it: 0 `tickCount`, 1 `litTime`, 2 `litDuration`.
    fn get_data(&self, id: i32) -> i32 {
        match id {
            0 => self.tick_count,
            1 => self.lit_time,
            2 => self.lit_duration,
            _ => 0,
        }
    }

    /// `FurnaceMenu.setData` on the client: the three values the server sent.
    fn set_data(&mut self, id: i32, value: i32) {
        match id {
            0 => self.tick_count = value,
            1 => self.lit_time = value,
            2 => self.lit_duration = value,
            _ => {}
        }
    }
});

impl BlockEntity for FurnaceBlockEntity {
    fn base(&self) -> &BlockEntityBase {
        &self.base
    }

    fn base_mut(&mut self) -> &mut BlockEntityBase {
        &mut self.base
    }

    fn save_id(&self) -> &'static str {
        "Furnace"
    }

    fn as_any(&self) -> &dyn Any {
        self
    }

    fn as_any_mut(&mut self) -> &mut dyn Any {
        self
    }

    fn load(&mut self, tag: &CompoundTag) {
        block_entity_load(&mut self.base, tag);
        self.items = container::load_items(tag, self.get_container_size() as usize, false);
        self.lit_time = tag.get_short("BurnTime") as i32;
        self.tick_count = tag.get_short("CookTime") as i32;
        self.lit_duration = Self::get_burn_duration(self.items[1].as_ref());
    }

    fn save(&self, tag: &mut CompoundTag) {
        block_entity_save(self.save_id(), &self.base, tag);
        tag.put_short("BurnTime", self.lit_time as i16);
        tag.put_short("CookTime", self.tick_count as i16);
        tag.put_list("Items", container::save_items(&self.items));
    }

    /// `tick`: the fire burns down; new fuel is taken when there is something to cook; the input cooks for 200
    /// ticks; the block turns lit or unlit when the fire starts or goes out.
    fn tick(&mut self, level: &mut Level) {
        let was_lit = self.lit_time > 0;
        let mut changed = false;
        if self.lit_time > 0 {
            self.lit_time -= 1;
        }
        if !level.is_online {
            if self.lit_time == 0 && self.can_burn() {
                self.lit_time = Self::get_burn_duration(self.items[1].as_ref());
                self.lit_duration = self.lit_time;
                if self.lit_time > 0 {
                    changed = true;
                    if let Some(fuel) = &mut self.items[1] {
                        fuel.count -= 1;
                        if fuel.count == 0 {
                            self.items[1] = None;
                        }
                    }
                }
            }
            if self.is_lit() && self.can_burn() {
                self.tick_count += 1;
                if self.tick_count == 200 {
                    self.tick_count = 0;
                    self.burn();
                    changed = true;
                }
            } else {
                self.tick_count = 0;
            }
            if was_lit != (self.lit_time > 0) {
                changed = true;
                let b = &self.base;
                furnace::set_lit(self.lit_time > 0, level, b.x, b.y, b.z);
            }
        }
        if changed {
            level.tile_entity_changed(self.base.x, self.base.y, self.base.z, self);
        }
    }
}
