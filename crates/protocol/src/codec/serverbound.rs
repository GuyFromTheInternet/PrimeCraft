//! Each serverbound packet's layout. The ids are b1.7.3's, with 140-142 new.

use super::clientbound::{put_move_player, put_xyz, read_move_player, read_sign_lines, read_xyz};
use super::wire::{Reader, WireWrite};
use super::{Decode, DecodeError, Encode, MAX_SERVERBOUND_FRAME};
use crate::packet::{Animation, Effect, InteractAction, PlayerAction, PlayerCommand, ServerboundPacket, limits};

mod id {
    pub const KEEP_ALIVE: u8 = 0;
    /// Never changes: see the module docs of [`crate::codec`].
    pub const HELLO: u8 = 1;
    pub const CHAT: u8 = 3;
    pub const INTERACT: u8 = 7;
    pub const RESPAWN: u8 = 9;
    pub const MOVE_PLAYER: u8 = 10;
    pub const PLAYER_ACTION: u8 = 14;
    pub const USE_ITEM: u8 = 15;
    pub const SET_CARRIED_ITEM: u8 = 16;
    pub const ANIMATE: u8 = 18;
    pub const PLAYER_COMMAND: u8 = 19;
    pub const INPUT: u8 = 27;
    pub const CONTAINER_CLOSE: u8 = 101;
    pub const CONTAINER_CLICK: u8 = 102;
    pub const CONTAINER_ACK: u8 = 106;
    pub const SIGN_UPDATE: u8 = 130;
    pub const PAUSE: u8 = 140;
    pub const EFFECT: u8 = 141;
    pub const GIVE_ITEM: u8 = 142;
    /// Never changes.
    pub const DISCONNECT: u8 = 255;
}

/// `Input`'s flags.
const JUMPING: u8 = 1;
const SNEAKING: u8 = 2;

impl Encode for ServerboundPacket {
    fn encode(&self, out: &mut Vec<u8>) {
        use ServerboundPacket as P;
        match self {
            P::Hello { protocol, username } => {
                out.put_u8(id::HELLO);
                out.put_var_i32(*protocol);
                out.put_str(username);
            }
            P::KeepAlive { id } => {
                out.put_u8(id::KEEP_ALIVE);
                out.put_var_i64(*id);
            }
            P::Disconnect { reason } => {
                out.put_u8(id::DISCONNECT);
                out.put_str(reason);
            }
            P::Chat { message } => {
                out.put_u8(id::CHAT);
                out.put_str(message);
            }
            P::MovePlayer { pos, rot, on_ground } => {
                out.put_u8(id::MOVE_PLAYER);
                put_move_player(out, pos, rot, *on_ground);
            }
            P::Input { xa, ya, jumping, sneaking, x_rot, y_rot } => {
                out.put_u8(id::INPUT);
                out.put_f32(*xa);
                out.put_f32(*ya);
                out.put_u8(if *jumping { JUMPING } else { 0 } | if *sneaking { SNEAKING } else { 0 });
                out.put_f32(*x_rot);
                out.put_f32(*y_rot);
            }
            P::PlayerAction { action, x, y, z, face } => {
                out.put_u8(id::PLAYER_ACTION);
                out.put_u8(action.id());
                put_xyz(out, *x, *y, *z);
                out.put_var_i32(*face);
            }
            P::UseItem { x, y, z, face, item } => {
                out.put_u8(id::USE_ITEM);
                put_xyz(out, *x, *y, *z);
                out.put_var_i32(*face);
                out.put_opt_item(*item);
            }
            P::SetCarriedItem { slot } => {
                out.put_u8(id::SET_CARRIED_ITEM);
                out.put_var_i32(*slot);
            }
            P::Interact { source, target, action } => {
                out.put_u8(id::INTERACT);
                out.put_entity(*source);
                out.put_entity(*target);
                out.put_u8(action.id());
            }
            P::Animate { entity, action } => {
                out.put_u8(id::ANIMATE);
                out.put_entity(*entity);
                out.put_u8(action.id());
            }
            P::PlayerCommand { entity, action } => {
                out.put_u8(id::PLAYER_COMMAND);
                out.put_entity(*entity);
                out.put_u8(action.id());
            }
            P::Respawn { dimension } => {
                out.put_u8(id::RESPAWN);
                out.put_var_i32(*dimension);
            }
            P::ContainerClick { container, slot, button, uid, shift_down, item } => {
                out.put_u8(id::CONTAINER_CLICK);
                out.put_var_i32(*container);
                out.put_var_i32(*slot);
                out.put_var_i32(*button);
                out.put_var_i32(*uid as i32);
                out.put_bool(*shift_down);
                out.put_opt_item(*item);
            }
            P::ContainerClose { container } => {
                out.put_u8(id::CONTAINER_CLOSE);
                out.put_var_i32(*container);
            }
            P::ContainerAck { container, uid, accepted } => {
                out.put_u8(id::CONTAINER_ACK);
                out.put_var_i32(*container);
                out.put_var_i32(*uid as i32);
                out.put_bool(*accepted);
            }
            P::SignUpdate { x, y, z, lines } => {
                out.put_u8(id::SIGN_UPDATE);
                put_xyz(out, *x, *y, *z);
                for line in lines {
                    out.put_str(line);
                }
            }
            P::Pause { paused } => {
                out.put_u8(id::PAUSE);
                out.put_bool(*paused);
            }
            P::Effect { effect } => {
                out.put_u8(id::EFFECT);
                out.put_u8(effect.id());
            }
            P::GiveItem { item } => {
                out.put_u8(id::GIVE_ITEM);
                out.put_item(*item);
            }
        }
    }
}

impl Decode for ServerboundPacket {
    const MAX_FRAME: usize = MAX_SERVERBOUND_FRAME;

    fn decode(payload: &[u8]) -> Result<Self, DecodeError> {
        use ServerboundPacket as P;
        let mut r = Reader::new(payload);
        let packet = match r.u8()? {
            id::HELLO => P::Hello { protocol: r.var_i32()?, username: r.str(limits::USERNAME)? },
            id::KEEP_ALIVE => P::KeepAlive { id: r.var_i64()? },
            id::DISCONNECT => P::Disconnect { reason: r.str(limits::REASON)? },
            id::CHAT => P::Chat { message: r.str(limits::CHAT)? },
            id::MOVE_PLAYER => {
                let (pos, rot, on_ground) = read_move_player(&mut r)?;
                P::MovePlayer { pos, rot, on_ground }
            }
            id::INPUT => {
                let xa = r.f32()?;
                let ya = r.f32()?;
                let flags = r.u8()?;
                if flags & !(JUMPING | SNEAKING) != 0 {
                    return Err(DecodeError::Invalid("unknown input flags"));
                }
                P::Input {
                    xa,
                    ya,
                    jumping: flags & JUMPING != 0,
                    sneaking: flags & SNEAKING != 0,
                    x_rot: r.f32()?,
                    y_rot: r.f32()?,
                }
            }
            id::PLAYER_ACTION => {
                let action = PlayerAction::from_id(r.u8()?).ok_or(DecodeError::Invalid("an unknown player action"))?;
                let (x, y, z) = read_xyz(&mut r)?;
                P::PlayerAction { action, x, y, z, face: r.var_i32()? }
            }
            id::USE_ITEM => {
                let (x, y, z) = read_xyz(&mut r)?;
                P::UseItem { x, y, z, face: r.var_i32()?, item: r.opt_item()? }
            }
            id::SET_CARRIED_ITEM => P::SetCarriedItem { slot: r.var_i32()? },
            id::INTERACT => P::Interact {
                source: r.entity()?,
                target: r.entity()?,
                action: InteractAction::from_id(r.u8()?).ok_or(DecodeError::Invalid("an unknown interaction"))?,
            },
            id::ANIMATE => P::Animate {
                entity: r.entity()?,
                action: Animation::from_id(r.u8()?).ok_or(DecodeError::Invalid("an unknown animation"))?,
            },
            id::PLAYER_COMMAND => P::PlayerCommand {
                entity: r.entity()?,
                action: PlayerCommand::from_id(r.u8()?).ok_or(DecodeError::Invalid("an unknown player command"))?,
            },
            id::RESPAWN => P::Respawn { dimension: r.var_i32()? },
            id::CONTAINER_CLICK => P::ContainerClick {
                container: r.var_i32()?,
                slot: r.var_i32()?,
                button: r.var_i32()?,
                uid: r.var_i16()?,
                shift_down: r.bool()?,
                item: r.opt_item()?,
            },
            id::CONTAINER_CLOSE => P::ContainerClose { container: r.var_i32()? },
            id::CONTAINER_ACK => P::ContainerAck { container: r.var_i32()?, uid: r.var_i16()?, accepted: r.bool()? },
            id::SIGN_UPDATE => {
                let (x, y, z) = read_xyz(&mut r)?;
                P::SignUpdate { x, y, z, lines: read_sign_lines(&mut r)? }
            }
            id::PAUSE => P::Pause { paused: r.bool()? },
            id::EFFECT => {
                P::Effect { effect: Effect::from_id(r.u8()?).ok_or(DecodeError::Invalid("an unknown effect"))? }
            }
            id::GIVE_ITEM => P::GiveItem { item: r.item()? },
            other => return Err(DecodeError::UnknownPacket(other)),
        };
        r.finish()?;
        Ok(packet)
    }
}
