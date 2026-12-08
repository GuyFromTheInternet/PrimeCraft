//! `world.level.LevelListener`: what the level tells its listeners (the renderer, the server's player tracking, test
//! recorders). The methods do nothing by default, so a listener implements only what it cares about.
//!
//! A listener gets no access to the level while it is told; one that needs the level records what it was told and
//! acts on it afterwards. The order of calls is the level's, as in b1.7.3.

use crate::block_entity::BlockEntity;
use crate::entity::Entity;
use pc_core::EntityId;
use pc_core::pos::BlockPos;

/// See the module docs.
#[allow(unused_variables)]
pub trait LevelListener: Send {
    fn tile_changed(&mut self, x: i32, y: i32, z: i32) {}

    fn set_tiles_dirty(&mut self, x0: i32, y0: i32, z0: i32, x1: i32, y1: i32, z1: i32) {}

    /// The light engine changed light in the section at section position `(x, y, z)`, or on the edge of a section
    /// beside it (WP08). Where b1.7.3 called `tileChanged` for every place its light updates set, the engine reports
    /// each section once per [`Level::update_lights`](crate::level::Level::update_lights). By default it marks the
    /// section's blocks dirty.
    fn section_light_changed(&mut self, x: i32, y: i32, z: i32) {
        self.set_tiles_dirty(x * 16, y * 16, z * 16, x * 16 + 15, y * 16 + 15, z * 16 + 15);
    }

    fn play_sound(&mut self, name: &str, x: f64, y: f64, z: f64, volume: f32, pitch: f32) {}

    fn add_particle(&mut self, name: &str, x: f64, y: f64, z: f64, xa: f64, ya: f64, za: f64) {}

    fn entity_added(&mut self, entity: &dyn Entity) {}

    /// [`LevelListener::entity_added`] with the entity open to change, which the level calls. The server's tracker
    /// needs it: b1.7.3's moved a dropped item onto the packet's grid of 32nds as it sent the item (WP11).
    fn entity_added_mut(&mut self, entity: &mut dyn Entity) {
        self.entity_added(entity);
    }

    fn entity_removed(&mut self, entity: &dyn Entity) {}

    fn sky_color_changed(&mut self) {}

    fn play_streaming_music(&mut self, name: &str, x: i32, y: i32, z: i32) {}

    fn tile_entity_changed(&mut self, x: i32, y: i32, z: i32, entity: &dyn BlockEntity) {}

    /// `levelEvent(source, type, x, y, z, data)`: `source` is the player who caused it, if one did.
    fn level_event(&mut self, source: Option<EntityId>, type_: i32, x: i32, y: i32, z: i32, data: i32) {}

    /// `broadcastEntityEvent(e, event)`: the server's level sends the event to the players who see the entity.
    fn entity_event(&mut self, id: EntityId, event: i8) {}

    /// An explosion at `(x, y, z)` of radius `r` has blown `to_blow`, in Java's order, and removed them
    /// ([`Level::explode`](crate::level::Level::explode)). The server sends the `Explode` packet to the players within
    /// 64 blocks, as `ServerLevel.explode` did.
    fn explode(&mut self, x: f64, y: f64, z: f64, r: f32, to_blow: &[BlockPos]) {}

    /// `tileEvent(x, y, z, b0, b1)`: a block's event (a note, a piston, a chest's lid), which the server's level sends
    /// to the players near it (WP11).
    fn tile_event(&mut self, x: i32, y: i32, z: i32, b0: i32, b1: i32) {}
}
