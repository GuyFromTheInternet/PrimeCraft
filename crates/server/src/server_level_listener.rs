//! What a server's level tells the players (Java: `server.ServerLevelListener`, and the sends of `ServerLevel`'s
//! overrides of `tileEvent` and `broadcastEntityEvent`).
//!
//! b1.7.3's server sent no sounds or particles: the clients make those from the blocks and events they are sent.

use crate::hub::HubRef;
use pc_core::EntityId;
use pc_core::pos::BlockPos;
use pc_protocol::ClientboundPacket;
use pc_world::block_entity::BlockEntity;
use pc_world::block_entity::mob_spawner::MobSpawnerBlockEntity;
use pc_world::entity::Entity;
use pc_world::level::LevelListener;

/// See the module docs.
pub struct ServerLevelListener {
    hub: HubRef,
    dimension: i32,
}

impl ServerLevelListener {
    pub fn new(hub: HubRef, dimension: i32) -> Self {
        ServerLevelListener { hub, dimension }
    }
}

impl LevelListener for ServerLevelListener {
    /// `tileChanged`: the view map sends it at the end of the tick.
    fn tile_changed(&mut self, x: i32, y: i32, z: i32) {
        self.hub.lock().tile_changed(x, y, z, self.dimension);
    }

    /// `entityAdded`: tracked, and shown to the players in range.
    fn entity_added_mut(&mut self, entity: &mut dyn Entity) {
        let mut hub = self.hub.lock();
        let ids = hub.player_ids_in(self.dimension);
        let (tracker, players) = hub.tracker_and_players(self.dimension);
        tracker.add_entity(entity, &ids, players);
    }

    /// `entityRemoved`.
    fn entity_removed(&mut self, entity: &dyn Entity) {
        let mut hub = self.hub.lock();
        let (tracker, players) = hub.tracker_and_players(self.dimension);
        tracker.remove_entity(entity, players);
    }

    /// `tileEntityChanged`: b1.7.3's server sent nothing (`broadcastTileEntity` was empty). A spawner's state is what
    /// the client draws it from, so its change goes out with the block's (docs/reports/WP13.md).
    fn tile_entity_changed(&mut self, x: i32, y: i32, z: i32, entity: &dyn BlockEntity) {
        if entity.as_any().downcast_ref::<MobSpawnerBlockEntity>().is_some() {
            self.hub.lock().tile_changed(x, y, z, self.dimension);
        }
    }

    /// `levelEvent`: to the players within 64 blocks, but the one who caused it.
    fn level_event(&mut self, source: Option<EntityId>, type_: i32, x: i32, y: i32, z: i32, data: i32) {
        self.hub.lock().send_to_nearby(
            source,
            x as f64,
            y as f64,
            z as f64,
            64.0,
            self.dimension,
            ClientboundPacket::LevelEvent { event: type_, x, y, z, data },
        );
    }

    /// `ServerLevel.broadcastEntityEvent`: to the entity's viewers, and itself if a player.
    fn entity_event(&mut self, id: EntityId, event: i8) {
        self.hub.lock().send_to_viewers_and_self(
            self.dimension,
            id,
            ClientboundPacket::EntityEvent { entity: id, event },
        );
    }

    /// `ServerLevel.explode`: the blocks it blew, to the players within 64 blocks, whose clients blow them too.
    fn explode(&mut self, x: f64, y: f64, z: f64, r: f32, to_blow: &[BlockPos]) {
        let packet = ClientboundPacket::Explode { x, y, z, radius: r, to_blow: to_blow.to_vec() };
        self.hub.lock().send_to_nearby(None, x, y, z, 64.0, self.dimension, packet);
    }

    /// `ServerLevel.tileEvent`: to the players within 64 blocks.
    fn tile_event(&mut self, x: i32, y: i32, z: i32, b0: i32, b1: i32) {
        self.hub.lock().send_to_nearby(
            None,
            x as f64,
            y as f64,
            z as f64,
            64.0,
            self.dimension,
            ClientboundPacket::BlockEvent { x, y, z, b0, b1 },
        );
    }
}
