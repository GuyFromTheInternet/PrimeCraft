//! The game modes, client side (`client.gamemode`), and `client.multiplayer.MultiPlayerGameMode`, the one the client
//! plays with: every client plays against a server.
//!
//! [`MultiPlayerGameMode`] digs a block over several ticks and tells the server when it starts and when it is
//! done; it places and uses items and hits entities at once and tells the server so. The server decides; what the
//! client changed comes back if the server does not confirm it ([`crate::level::ClientLevel`]).
//!
//! Where b1.7.3's singleplayer `SurvivalMode` and its `MultiPlayerGameMode` differed, the player sees singleplayer's:
//! - fire on the face being hit goes out at the first blow, with its fizz, at once ([`game_mode::extinguish_fire`]);
//!   multiplayer's client left it to the server, whose fizz never reached the player who caused it;
//! - letting go of the button ends the pause between two blocks (`stopDestroyBlock` set `destroyDelay` to 0), so a
//!   new click digs at once.
//!
//! Multiplayer's ways stay where the server needs them: a new block under the crosshair while digging starts digging
//! it with the server's knowledge (`startDestroyBlock`), where singleplayer started on it quietly.

pub mod creative_mode;
pub mod game_mode;
pub mod survival_mode;

use crate::player::LocalPlayer;
use pc_core::EntityId;
use pc_protocol::packet::{InteractAction, NetItem, PlayerAction};
use pc_protocol::{ClientLink, ServerboundPacket};
use pc_world::block::blocks;
use pc_world::entity::player::player::with_open_menu;
use pc_world::item::ItemStack;
use pc_world::level::Level;

/// A sound the game mode plays straight to the sound engine, without the level's hearing range: the steps of digging.
#[derive(Clone, Debug, PartialEq)]
pub struct GameModeSound {
    pub name: &'static str,
    pub x: f32,
    pub y: f32,
    pub z: f32,
    pub volume: f32,
    pub pitch: f32,
}

/// See the module docs.
#[derive(Clone, Debug)]
pub struct MultiPlayerGameMode {
    /// `CreativeMode`'s rules: blocks break at a click (`instaBuild`), the hotbar fills with blocks, longer reach.
    pub creative: bool,
    x_destroy_block: i32,
    y_destroy_block: i32,
    z_destroy_block: i32,
    destroy_progress: f32,
    o_destroy_progress: f32,
    destroy_ticks: f32,
    destroy_delay: i32,
    is_destroying: bool,
    /// The hotbar slot the server knows is selected.
    carried_item: i32,
    /// Sounds for the client to play, in order.
    pub sounds: Vec<GameModeSound>,
}

impl Default for MultiPlayerGameMode {
    fn default() -> Self {
        Self::new(false)
    }
}

/// What the game mode acts with: the link to the server, the level, and the local player taken out of it.
pub struct Ctx<'a> {
    pub link: Option<&'a ClientLink>,
    pub level: &'a mut Level,
    pub player: &'a mut LocalPlayer,
}

impl Ctx<'_> {
    fn send(&self, packet: ServerboundPacket) {
        if let Some(link) = self.link {
            let _ = link.send(packet);
        }
    }
}

impl MultiPlayerGameMode {
    pub fn new(creative: bool) -> Self {
        MultiPlayerGameMode {
            creative,
            x_destroy_block: -1,
            y_destroy_block: -1,
            z_destroy_block: -1,
            destroy_progress: 0.0,
            o_destroy_progress: 0.0,
            destroy_ticks: 0.0,
            destroy_delay: 0,
            is_destroying: false,
            carried_item: 0,
            sounds: Vec::new(),
        }
    }

    /// `instaBuild`: creative's click breaks the block; holding the button does nothing more.
    pub fn insta_build(&self) -> bool {
        self.creative
    }

    /// `canHurtPlayer`.
    pub fn can_hurt_player(&self) -> bool {
        !self.creative
    }

    /// `initPlayer`: a new player faces north.
    pub fn init_player(&self, player: &mut LocalPlayer) {
        survival_mode::init_player(player);
    }

    /// `adjustPlayer`: creative fills the hotbar.
    pub fn adjust_player(&self, player: &mut LocalPlayer) {
        if self.creative {
            creative_mode::adjust_player(player);
        }
    }

    /// `getPickRange`.
    pub fn get_pick_range(&self) -> f32 {
        if self.creative { game_mode::PICK_RANGE } else { survival_mode::PICK_RANGE }
    }

    /// `destroyBlock`: the block breaks, and the held tool wears.
    pub fn destroy_block(&mut self, ctx: &mut Ctx, x: i32, y: i32, z: i32, face: i32) -> bool {
        let _ = face;
        survival_mode::destroy_block(ctx.level, ctx.player, x, y, z)
    }

    /// `startDestroyBlock`: a click on a block. The server hears it; the block hears the blow; a block that breaks
    /// in one blow (or any, in creative) breaks, else digging starts on it.
    pub fn start_destroy_block(&mut self, ctx: &mut Ctx, x: i32, y: i32, z: i32, face: i32) {
        if self.is_destroying && x == self.x_destroy_block && y == self.y_destroy_block && z == self.z_destroy_block {
            return;
        }
        ctx.send(ServerboundPacket::PlayerAction { action: PlayerAction::StartDestroy, x, y, z, face });
        // Singleplayer's: the fire on that face goes out now, and the player hears it.
        game_mode::extinguish_fire(ctx.level, Some(ctx.player.id), x, y, z, face);
        let t = ctx.level.get_tile(x, y, z);
        let block = blocks().get(t);
        if t > 0
            && self.destroy_progress == 0.0
            && let Some(b) = block
        {
            b.attack(ctx.level, x, y, z, ctx.player);
        }
        let one_blow = block.is_some_and(|b| b.get_destroy_progress(ctx.level, ctx.player) >= 1.0);
        if t > 0 && (self.creative || one_blow) {
            self.destroy_block(ctx, x, y, z, face);
        } else {
            self.is_destroying = true;
            self.x_destroy_block = x;
            self.y_destroy_block = y;
            self.z_destroy_block = z;
            self.destroy_progress = 0.0;
            self.o_destroy_progress = 0.0;
            self.destroy_ticks = 0.0;
        }
    }

    /// `stopDestroyBlock`: the button let go. Singleplayer's: the pause before the next block ends too.
    pub fn stop_destroy_block(&mut self) {
        self.destroy_progress = 0.0;
        self.is_destroying = false;
        self.destroy_delay = 0;
    }

    /// `continueDestroyBlock`: a tick of digging with the button held. The block wears by its destroy progress, with
    /// a step sound every fourth tick; when it is through, the server hears it and the block breaks, and the next
    /// block waits five ticks. A new block under the crosshair starts over on it.
    pub fn continue_destroy_block(&mut self, ctx: &mut Ctx, x: i32, y: i32, z: i32, face: i32) {
        if !self.is_destroying {
            return;
        }
        self.ensure_has_sent_carried_item(ctx);
        if self.destroy_delay > 0 {
            self.destroy_delay -= 1;
            return;
        }
        if x != self.x_destroy_block || y != self.y_destroy_block || z != self.z_destroy_block {
            self.start_destroy_block(ctx, x, y, z, face);
            return;
        }
        let t = ctx.level.get_tile(x, y, z);
        let Some(tile) = blocks().get(t).filter(|_| t != 0) else {
            self.is_destroying = false;
            return;
        };
        self.destroy_progress += tile.get_destroy_progress(ctx.level, ctx.player);
        if self.destroy_ticks % 4.0 == 0.0 {
            let sound = tile.props().sound_type;
            self.sounds.push(GameModeSound {
                name: sound.get_step_sound(),
                x: x as f32 + 0.5,
                y: y as f32 + 0.5,
                z: z as f32 + 0.5,
                volume: (sound.get_volume() + 1.0) / 8.0,
                pitch: sound.get_pitch() * 0.5,
            });
        }
        self.destroy_ticks += 1.0;
        if self.destroy_progress >= 1.0 {
            self.is_destroying = false;
            ctx.send(ServerboundPacket::PlayerAction { action: PlayerAction::StopDestroy, x, y, z, face });
            self.destroy_block(ctx, x, y, z, face);
            self.destroy_progress = 0.0;
            self.o_destroy_progress = 0.0;
            self.destroy_ticks = 0.0;
            self.destroy_delay = 5;
        }
    }

    /// `render(a)`: how far the block being dug is broken at the partial tick, 0 to 1, for the cracks and the
    /// `gui.progress`, which b1.7.3 kept and never drew.
    pub fn destroy_progress(&self, a: f32) -> f32 {
        if self.destroy_progress <= 0.0 {
            0.0
        } else {
            self.o_destroy_progress + (self.destroy_progress - self.o_destroy_progress) * a
        }
    }

    /// `tick`: the server learns of a new hotbar slot, and the progress is kept for drawing between ticks. b1.7.3
    /// ticked the music here too; the client does it right after ([`pc_audio::SoundEngine::play_music_tick`]).
    pub fn tick(&mut self, ctx: &mut Ctx) {
        self.ensure_has_sent_carried_item(ctx);
        self.o_destroy_progress = self.destroy_progress;
    }

    /// `ensureHasSentCarriedItem`.
    fn ensure_has_sent_carried_item(&mut self, ctx: &mut Ctx) {
        let new_item = ctx.player.inventory.selected;
        if new_item != self.carried_item {
            self.carried_item = new_item;
            ctx.send(ServerboundPacket::SetCarriedItem { slot: self.carried_item });
        }
    }

    /// `useItemOn`: a right click on a block. The server hears it with the held stack, then the block or the item
    /// acts here too.
    pub fn use_item_on(&mut self, ctx: &mut Ctx, x: i32, y: i32, z: i32, face: i32) -> bool {
        self.ensure_has_sent_carried_item(ctx);
        let item = NetItem::of(ctx.player.inventory.get_selected());
        ctx.send(ServerboundPacket::UseItem { x, y, z, face, item });
        game_mode::use_item_on(ctx.player, ctx.level, x, y, z, face)
    }

    /// `useItem`: a right click in the air, sent at -1, -1, -1 face 255.
    pub fn use_item(&mut self, ctx: &mut Ctx) -> bool {
        self.ensure_has_sent_carried_item(ctx);
        let item = NetItem::of(ctx.player.inventory.get_selected());
        ctx.send(ServerboundPacket::UseItem { x: -1, y: -1, z: -1, face: 255, item });
        game_mode::use_item(ctx.player, ctx.level)
    }

    /// `attack(player, entity)`.
    pub fn attack(&mut self, ctx: &mut Ctx, target: EntityId) {
        self.ensure_has_sent_carried_item(ctx);
        let source = ctx.player.id;
        ctx.send(ServerboundPacket::Interact { source, target, action: InteractAction::Attack });
        game_mode::attack(ctx.player, ctx.level, target);
    }

    /// `interact(player, entity)`.
    pub fn interact(&mut self, ctx: &mut Ctx, target: EntityId) {
        self.ensure_has_sent_carried_item(ctx);
        let source = ctx.player.id;
        ctx.send(ServerboundPacket::Interact { source, target, action: InteractAction::Use });
        game_mode::interact(ctx.player, ctx.level, target);
    }

    /// `handleInventoryMouseClick(containerId, slotNum, buttonNum, shiftDown, player)`: the open menu numbers the
    /// change (`backup`), makes the click at once, and tells the server the click, its number and what the slot held;
    /// the server answers with `ContainerAck`. What the slot held, if anything.
    pub fn handle_inventory_mouse_click(
        &mut self,
        ctx: &mut Ctx,
        container_id: i32,
        slot: i32,
        button: i32,
        shift_down: bool,
    ) -> Option<ItemStack> {
        let (uid, clicked) = with_open_menu(ctx.player, ctx.level, |menu, p, level| {
            let uid = menu.backup();
            (uid, menu.clicked(slot, button, shift_down, p, level))
        })?;
        let item = NetItem::of(clicked.as_ref());
        ctx.send(ServerboundPacket::ContainerClick { container: container_id, slot, button, uid, shift_down, item });
        clicked
    }

    /// `handleCloseInventory(containerId, player)`: nothing in multiplayer. Singleplayer's let the menu hear it
    /// closed; here the server's menu hears it, from the player's `ContainerClose`.
    pub fn handle_close_inventory(&mut self, container_id: i32) {
        let _ = container_id;
    }
}
