//! `world.item.RecordingItem`: a music disc, which goes into an empty jukebox.

use super::{Item, ItemProps, ItemStack, item_props};
use crate::block::blocks;
use crate::block::record_player::RecordPlayerBlock;
use crate::entity::Entity;
use crate::ids::block as tile;
use crate::level::Level;

pub struct RecordingItem {
    props: ItemProps,
    pub recording: &'static str,
}

impl RecordingItem {
    /// Stacks of one.
    pub fn new(n: i32, recording: &'static str) -> Self {
        RecordingItem { props: ItemProps::new(n).set_max_stack_size(1), recording }
    }
}

impl Item for RecordingItem {
    item_props!();

    /// `useOn`: on an empty jukebox (data 0), the disc goes in and plays (level event 1005 with the disc's id).
    fn use_on(
        &self,
        stack: &mut ItemStack,
        player: &mut dyn Entity,
        level: &mut Level,
        x: i32,
        y: i32,
        z: i32,
        face: i32,
    ) -> bool {
        let _ = (player, face);
        if level.get_tile(x, y, z) != tile::RECORD_PLAYER || level.get_data(x, y, z) != 0 {
            return false;
        }
        if level.is_online {
            return true;
        }
        let jukebox = blocks().block(tile::RECORD_PLAYER).downcast_ref::<RecordPlayerBlock>();
        jukebox.expect("block 84 is the jukebox").set_recording(level, x, y, z, self.props.id);
        level.level_event(None, 1005, x, y, z, self.props.id);
        stack.count -= 1;
        true
    }
}
