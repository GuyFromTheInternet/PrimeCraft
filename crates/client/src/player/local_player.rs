//! `client.player.LocalPlayer` and `client.multiplayer.MultiplayerLocalPlayer` in one: the player at the keyboard.
//!
//! Every client plays against a server, so the local player is b1.7.3's multiplayer one: it moves by its own input and
//! tells the server where it went each tick ([`LocalPlayer::send_position`]); the server decides its health, what it
//! digs and what it drops. It lives in the client level's arena like any entity and ticks with them.
//!
//! What b1.7.3's `LocalPlayer` did to the rest of the client (sounds played at the ear, a screen opened or closed, a
//! message shown, the pick-up animation) waits in [`LocalPlayer::events`] for the client to act on after the tick.
//!
//! A container's screen made its menu the player's open one as it opened (`AbstractContainerScreen.init`); here the
//! open methods do that themselves and ask for the screen. The server's container packets open them
//! ([`crate::connection`]): the blocks of a level the server runs open nothing on the client.
//!
//! Singleplayer and multiplayer differed here in two places, and the player sees what singleplayer did:
//! - the portal: singleplayer's player played `portal.travel` and waited ten ticks before the next portal when it
//!   went through, the multiplayer one neither. Both happen here; the server changes the dimension.
//! - health: singleplayer's player was hurt where it stood. Here the server's `SetHealth` hurts it, with the same
//!   flash and the same time it cannot be hurt again ([`LocalPlayer::hurt_to`]).

use super::input::{Input, InputSource};
use crate::game::play::Screen;
use pc_core::{EntityId, mth};
use pc_protocol::packet::{Animation, PlayerAction, PlayerCommand, PlayerPosition, Rotation};
use pc_protocol::{ClientLink, ServerboundPacket};
use pc_world::entity::entity::{Source, entity_ride};
use pc_world::entity::player::inventory::set_carried;
use pc_world::entity::player::player::{player_ai_step, player_tick, player_update_ai};
use pc_world::entity::player::{Player, PlayerBase, PlayerStat};
use pc_world::entity::{Entity, EntityKind, Mob};
use pc_world::inventory::{
    AbstractContainerMenu, ContainerMenu, ContainerRef, CraftingMenu, FurnaceMenu, MenuKind, TrapMenu,
};
use pc_world::level::{Level, LevelSource};
use std::sync::Arc;

/// Something the local player did that the rest of the client acts on.
#[derive(Clone, Debug, PartialEq)]
pub enum PlayerEvent {
    /// `soundEngine.playUI(name, volume, pitch)`: a sound at the ear.
    PlayUi { name: &'static str, volume: f32, pitch: f32 },
    /// `minecraft.setScreen(null)`: the screen open, if any, closes.
    CloseScreen,
    /// `minecraft.setScreen(screen)` for a container's screen, whose menu is already the player's open one.
    OpenScreen(Screen),
    /// `displayClientMessage(id)`: a line of the language file for the player to read.
    ClientMessage(String),
    /// `take(e, count)`: the player picked `item` up; play flies it to the player (`TakeAnimationParticle`).
    Took { item: EntityId },
    /// `awardStat(stat, count)`: play counts it in its stats (`PlayStats::award_from_player`).
    AwardStat(PlayerStat, i32),
    /// `aiStep`'s look at "Taking Inventory": play shows how to open the inventory while it is not taken.
    InventoryHint,
}

/// See the module docs.
pub struct LocalPlayer {
    player: PlayerBase,
    /// `input`: the keyboard's, once the client has set the level.
    pub input: Box<dyn InputSource>,
    /// `connection`: where it sends its moves. None in tests that only move it.
    connection: Option<Arc<ClientLink>>,
    last_inventory_send_time: i32,
    /// The first `SetHealth` only sets the health: it is the server's answer to joining, not a blow.
    flash_on_set_health: bool,
    x_last: f64,
    /// The box's bottom last sent.
    y_last1: f64,
    /// `y` (the eyes) last sent.
    y_last2: f64,
    z_last: f64,
    y_rot_last: f32,
    x_rot_last: f32,
    last_on_ground: bool,
    last_sneaked: bool,
    no_send_time: i32,
    /// What it did for the client to act on; the client empties it after each tick.
    pub events: Vec<PlayerEvent>,
}

pc_world::entity_deref!(LocalPlayer, player, PlayerBase);

impl LocalPlayer {
    /// `new MultiplayerLocalPlayer(minecraft, level, user, connection)`: a player at the level's spawn, in dimension 0,
    /// with an input that never moves. Its id comes from the level's counter; the client gives it the server's id
    /// before it joins the level, as b1.7.3's `handleLogin` overwrote `entityId`.
    pub fn new(level: &Level, name: &str, connection: Option<Arc<ClientLink>>) -> Self {
        // b1.7.3 asked for the player's skin here; nothing downloads skins (CLAUDE.md, rule 1).
        LocalPlayer {
            player: PlayerBase::new(level, name),
            input: Box::new(Input::default()),
            connection,
            last_inventory_send_time: 0,
            flash_on_set_health: false,
            x_last: 0.0,
            y_last1: 0.0,
            y_last2: 0.0,
            z_last: 0.0,
            y_rot_last: 0.0,
            x_rot_last: 0.0,
            last_on_ground: false,
            last_sneaked: false,
            no_send_time: 0,
            events: Vec::new(),
        }
    }

    /// `connection.send(packet)`: dropped once the link has closed, as b1.7.3's `done` connection dropped it.
    fn send(&self, packet: ServerboundPacket) {
        if let Some(c) = &self.connection {
            let _ = c.send(packet);
        }
    }

    /// `releaseAllKeys`.
    pub fn release_all_keys(&mut self) {
        self.input.release_all_keys();
    }

    /// `setKey(key, down)`.
    pub fn set_key(&mut self, key: i32, down: bool) {
        self.input.set_key(key, down);
    }

    /// `sendPosition`: every 20 ticks the inventory (which b1.7.3 never sent), a change of sneaking, then where it is:
    /// whatever changed of its place and turn, or only whether it stands on the ground.
    pub fn send_position(&mut self) {
        let t = self.last_inventory_send_time;
        self.last_inventory_send_time += 1;
        if t == 20 {
            self.ensure_has_sent_inventory();
            self.last_inventory_send_time = 0;
        }

        let sneaking = self.is_sneaking();
        if sneaking != self.last_sneaked {
            let action = if sneaking { PlayerCommand::StartSneaking } else { PlayerCommand::StopSneaking };
            self.send(ServerboundPacket::PlayerCommand { entity: self.id, action });
            self.last_sneaked = sneaking;
        }

        let xdd = self.x - self.x_last;
        let ydd1 = self.bb.y0 - self.y_last1;
        let ydd2 = self.y - self.y_last2;
        let zdd = self.z - self.z_last;
        let rydd = (self.y_rot - self.y_rot_last) as f64;
        let rxdd = (self.x_rot - self.x_rot_last) as f64;
        let mut move_ = ydd1 != 0.0 || ydd2 != 0.0 || xdd != 0.0 || zdd != 0.0;
        let rot = rydd != 0.0 || rxdd != 0.0;
        let on_ground = self.on_ground;
        let here = PlayerPosition { x: self.x, y: self.bb.y0, y_view: self.y, z: self.z };
        let turn = Rotation { y_rot: self.y_rot, x_rot: self.x_rot };
        if self.riding.is_some() {
            // b1.7.3 had these the wrong way round: the turn goes when it has not changed.
            let motion = PlayerPosition { x: self.xd, y: -999.0, y_view: -999.0, z: self.zd };
            let rot = if rot { None } else { Some(turn) };
            self.send(ServerboundPacket::MovePlayer { pos: Some(motion), rot, on_ground });
            move_ = false;
        } else if move_ && rot {
            self.send(ServerboundPacket::MovePlayer { pos: Some(here), rot: Some(turn), on_ground });
            self.no_send_time = 0;
        } else if move_ {
            self.send(ServerboundPacket::MovePlayer { pos: Some(here), rot: None, on_ground });
            self.no_send_time = 0;
        } else if rot {
            self.send(ServerboundPacket::MovePlayer { pos: None, rot: Some(turn), on_ground });
            self.no_send_time = 0;
        } else {
            self.send(ServerboundPacket::MovePlayer { pos: None, rot: None, on_ground });
            if self.last_on_ground == self.on_ground && self.no_send_time <= 200 {
                self.no_send_time += 1;
            } else {
                self.no_send_time = 0;
            }
        }

        self.last_on_ground = self.on_ground;
        if move_ {
            self.x_last = self.x;
            self.y_last1 = self.bb.y0;
            self.y_last2 = self.y;
            self.z_last = self.z;
        }
        if rot {
            self.y_rot_last = self.y_rot;
            self.x_rot_last = self.x_rot;
        }
    }

    /// `ensureHasSentInventory`: empty in b1.7.3.
    fn ensure_has_sent_inventory(&mut self) {}

    /// `minecraft.setScreen(screen)` for a container's screen: the screen it replaces goes (a workbench's screen
    /// lets its menu hear it, `CraftingScreen.removed`, which throws out the carried stack), and the new screen's
    /// `init` makes `menu` the open one.
    fn open_menu(&mut self, level: &mut Level, menu: AbstractContainerMenu, screen: Screen) {
        if let Some(mut old) = self.player.container_menu.take()
            && matches!(old.kind, MenuKind::Crafting(_))
        {
            old.removed(self, level);
        }
        self.player.container_menu = Some(Box::new(menu));
        self.events.push(PlayerEvent::OpenScreen(screen));
    }

    /// `drop()`: the server drops the held item.
    pub fn drop_item(&mut self) {
        self.send(ServerboundPacket::PlayerAction { action: PlayerAction::DropItem, x: 0, y: 0, z: 0, face: 0 });
    }

    /// `chat(message)`.
    pub fn chat(&mut self, message: &str) {
        self.send(ServerboundPacket::Chat { message: message.to_owned() });
    }

    /// `swing()`: the arm swings, and the server shows the others.
    pub fn swing(&mut self) {
        self.player.swing();
        self.send(ServerboundPacket::Animate { entity: self.id, action: Animation::SwingArm });
    }

    /// `hurtTo(health)`: the health the server sent. The first only sets it; after that, a loss is a blow (the flash,
    /// the time it cannot be hurt) and a gain gives half that time.
    pub fn hurt_to(&mut self, level: &mut Level, new_health: i32) {
        if !self.flash_on_set_health {
            self.health = new_health;
            self.flash_on_set_health = true;
            return;
        }
        let dmg = self.health - new_health;
        if dmg <= 0 {
            self.health = new_health;
            if dmg < 0 {
                self.invulnerable_time = self.invulnerable_duration / 2;
            }
        } else {
            self.last_hurt = dmg;
            self.last_health = self.health;
            self.invulnerable_time = self.invulnerable_duration;
            self.actually_hurt(level, dmg);
            self.hurt_time = 10;
            self.hurt_duration = 10;
        }
    }

    /// `checkInTile(x, y, z)`: inside a solid block, it is pushed toward the nearest open side, by 0.1 a tick.
    fn check_in_tile(&mut self, level: &Level, x: f64, y: f64, z: f64) -> bool {
        let x_tile = mth::floor_f64(x);
        let y_tile = mth::floor_f64(y);
        let z_tile = mth::floor_f64(z);
        let xd = x - x_tile as f64;
        let yd = z - z_tile as f64;
        let solid = |x, y, z| level.is_solid_tile(x, y, z);
        if solid(x_tile, y_tile, z_tile) || solid(x_tile, y_tile + 1, z_tile) {
            let north = !solid(x_tile - 1, y_tile, z_tile) && !solid(x_tile - 1, y_tile + 1, z_tile);
            let east = !solid(x_tile + 1, y_tile, z_tile) && !solid(x_tile + 1, y_tile + 1, z_tile);
            let up = !solid(x_tile, y_tile, z_tile - 1) && !solid(x_tile, y_tile + 1, z_tile - 1);
            let down = !solid(x_tile, y_tile, z_tile + 1) && !solid(x_tile, y_tile + 1, z_tile + 1);
            let mut dir = -1;
            let mut closest = 9999.0;
            if north && xd < closest {
                closest = xd;
                dir = 0;
            }
            if east && 1.0 - xd < closest {
                closest = 1.0 - xd;
                dir = 1;
            }
            if up && yd < closest {
                closest = yd;
                dir = 4;
            }
            if down && 1.0 - yd < closest {
                dir = 5;
            }
            let speed = 0.1f32 as f64;
            match dir {
                0 => self.xd = -speed,
                1 => self.xd = speed,
                4 => self.zd = -speed,
                5 => self.zd = speed,
                _ => {}
            }
        }
        false
    }

    /// `LocalPlayer.aiStep`'s own part, before `Player.aiStep`: the portal's swirl, the input, the slide when
    /// sneaking, and the pushes out of blocks.
    fn local_ai_step(&mut self, level: &mut Level) {
        // The "open your inventory" achievement's popup until it is taken.
        self.events.push(PlayerEvent::InventoryHint);
        self.o_portal_time = self.portal_time;
        if self.is_inside_portal {
            if !level.is_online && self.riding.is_some() {
                entity_ride(level, self, None);
            }
            self.events.push(PlayerEvent::CloseScreen);
            if self.portal_time == 0.0 {
                let pitch = self.random.next_float() * 0.4 + 0.8;
                self.events.push(PlayerEvent::PlayUi { name: "portal.trigger", volume: 1.0, pitch });
            }
            self.portal_time += 0.0125;
            if self.portal_time >= 1.0 {
                self.portal_time = 1.0;
                // Singleplayer's: the server takes it to the other dimension (WP11), and sends `Respawn`.
                self.changing_dimension_delay = 10;
                let pitch = self.random.next_float() * 0.4 + 0.8;
                self.events.push(PlayerEvent::PlayUi { name: "portal.travel", volume: 1.0, pitch });
            }
            self.is_inside_portal = false;
        } else {
            if self.portal_time > 0.0 {
                self.portal_time -= 0.05;
            }
            if self.portal_time < 0.0 {
                self.portal_time = 0.0;
            }
        }
        if self.changing_dimension_delay > 0 {
            self.changing_dimension_delay -= 1;
        }

        self.input.tick();
        if self.input.input().sneaking && self.y_slide_offset < 0.2 {
            self.y_slide_offset = 0.2;
        }

        let w = self.bb_width as f64 * 0.35;
        let (x, y, z) = (self.x, self.bb.y0 + 0.5, self.z);
        self.check_in_tile(level, x - w, y, z + w);
        self.check_in_tile(level, x - w, y, z - w);
        self.check_in_tile(level, x + w, y, z - w);
        self.check_in_tile(level, x + w, y, z + w);
    }
}

impl Entity for LocalPlayer {
    pc_world::entity_common!(EntityKind::Player);
    pc_world::entity_as_player!();

    /// Only where its chunk is there; b1.7.3's chunk cache said every chunk was, and so does the client's level
    /// ([`Level::entities_everywhere`]). Then it tells the server where it went.
    fn tick(&mut self, level: &mut Level) {
        let (x, z) = (mth::floor_f64(self.x), mth::floor_f64(self.z));
        if level.entities_everywhere || level.has_chunk_at(x, 64, z) {
            player_tick(self, level);
            self.send_position();
        }
    }

    /// The server hurts it.
    fn hurt(&mut self, level: &mut Level, source: Source<'_>, damage: i32) -> bool {
        let _ = (level, source, damage);
        false
    }

    fn is_sneaking(&self) -> bool {
        self.input.input().sneaking && !self.player_is_sleeping
    }
}

impl Mob for LocalPlayer {
    pc_world::mob_common!();

    fn actually_hurt(&mut self, level: &mut Level, dmg: i32) {
        let _ = level;
        self.health -= dmg;
    }

    /// `updateAi`: the arm's swing, then the input.
    fn update_ai(&mut self, level: &mut Level) {
        player_update_ai(self, level);
        let input = *self.input.input();
        self.xxa = input.xa;
        self.yya = input.ya;
        self.jumping = input.jumping;
    }

    fn ai_step(&mut self, level: &mut Level) {
        self.local_ai_step(level);
        player_ai_step(self, level);
    }
}

impl Player for LocalPlayer {
    fn player(&self) -> &PlayerBase {
        &self.player
    }

    fn player_mut(&mut self) -> &mut PlayerBase {
        &mut self.player
    }

    fn prepare_for_tick(&mut self, level: &mut Level) {
        let _ = level;
    }

    /// The server hears which menu closed (0, the inventory's, when no other is open) and throws out the carried
    /// stack and a crafting grid's; here the carried stack goes, the inventory's menu is the open one again, and the
    /// screen closes. The menu itself is not told: multiplayer's `handleCloseInventory` did nothing.
    fn close_container(&mut self, level: &mut Level) {
        let _ = level;
        let container = self.player.container_menu.as_ref().map_or(0, |m| m.container_id);
        self.send(ServerboundPacket::ContainerClose { container });
        set_carried(self, None);
        self.player.container_menu = None;
        self.events.push(PlayerEvent::CloseScreen);
    }

    /// `openContainer(container)`: the chest's screen, on the client's stand-in for the server's chest.
    fn open_container(&mut self, level: &mut Level, name: &str, size: i32, container: ContainerRef) {
        let _ = name;
        self.open_menu(level, ContainerMenu::with_size(container, size), Screen::Container);
    }

    /// `startCrafting(x, y, z)`: the workbench's screen.
    fn start_crafting(&mut self, level: &mut Level, x: i32, y: i32, z: i32) {
        self.open_menu(level, CraftingMenu::new(x, y, z), Screen::Crafting);
    }

    /// `openFurnace(furnace)`: the furnace's screen.
    fn open_furnace(&mut self, level: &mut Level, furnace: ContainerRef) {
        self.open_menu(level, FurnaceMenu::new(furnace), Screen::Furnace);
    }

    /// `openTextEdit(sign)`: the screen for writing on the sign just placed here.
    fn open_text_edit(&mut self, level: &mut Level, x: i32, y: i32, z: i32) {
        let _ = level;
        self.events.push(PlayerEvent::OpenScreen(Screen::TextEdit { x, y, z }));
    }

    /// `openTrap(trap)`: the dispenser's screen.
    fn open_trap(&mut self, level: &mut Level, trap: ContainerRef) {
        self.open_menu(level, TrapMenu::new(trap), Screen::Trap);
    }

    fn take(&mut self, level: &mut Level, e: EntityId, org_count: i32) {
        let _ = (level, org_count);
        self.events.push(PlayerEvent::Took { item: e });
    }

    /// The death screen's button: the server sends it back to life.
    fn respawn(&mut self, level: &mut Level) {
        let _ = level;
        self.ensure_has_sent_inventory();
        self.send(ServerboundPacket::Respawn { dimension: self.dimension });
    }

    fn display_client_message(&mut self, message_id: &str) {
        self.events.push(PlayerEvent::ClientMessage(message_id.to_owned()));
    }

    /// Play counts the statistics the client keeps itself (`PlayStats::award_from_player`); the server sends the rest.
    fn award_stat(&mut self, stat: PlayerStat, count: i32) {
        self.events.push(PlayerEvent::AwardStat(stat, count));
    }

    /// The server drops what the player throws.
    fn really_drop(&mut self, level: &mut Level, item: pc_world::entity::item::ItemEntity) {
        let _ = (level, item);
    }
}
