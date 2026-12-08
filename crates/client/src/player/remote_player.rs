//! `client.player.RemotePlayer`: another player, as the server shows it. It does not move by itself: it slides to
//! where the server says over a few ticks, walks its legs by how far it went, and bobs.

use pc_core::{java, mth};
use pc_world::entity::entity::Source;
use pc_world::entity::player::player::{player_tick, player_update_ai};
use pc_world::entity::player::{Player, PlayerBase};
use pc_world::entity::{Entity, EntityKind, Mob};
use pc_world::item::ItemStack;
use pc_world::level::Level;

/// See the module docs.
pub struct RemotePlayer {
    player: PlayerBase,
    l_steps: i32,
    lx: f64,
    ly: f64,
    lz: f64,
    lyr: f64,
    lxr: f64,
}

pc_world::entity_deref!(RemotePlayer, player, PlayerBase);

impl RemotePlayer {
    /// `new RemotePlayer(level, name)`: its place is its feet (no eye height, no foot size), it moves only where it
    /// is put, and it is drawn ten times as far as other entities.
    pub fn new(level: &Level, name: &str) -> Self {
        let mut player = PlayerBase::new(level, name);
        player.height_offset = 0.0;
        player.foot_size = 0.0;
        // b1.7.3 asked for the player's skin here; nothing downloads skins (CLAUDE.md, rule 1).
        player.no_physics = true;
        player.bed_offset_y = 0.25;
        player.view_scale = 10.0;
        RemotePlayer { player, l_steps: 0, lx: 0.0, ly: 0.0, lz: 0.0, lyr: 0.0, lxr: 0.0 }
    }
}

impl Entity for RemotePlayer {
    pc_world::entity_common!(EntityKind::Player);
    pc_world::entity_as_player!();

    /// The server hurts it; the blow counts as taken.
    fn hurt(&mut self, level: &mut Level, source: Source<'_>, damage: i32) -> bool {
        let _ = (level, source, damage);
        true
    }

    /// `lerpTo`: where to slide to, over `steps` ticks.
    fn lerp_to(&mut self, level: &Level, x: f64, y: f64, z: f64, y_rot: f32, x_rot: f32, steps: i32) {
        let _ = level;
        self.lx = x;
        self.ly = y;
        self.lz = z;
        self.lyr = y_rot as f64;
        self.lxr = x_rot as f64;
        self.l_steps = steps;
    }

    /// The player's tick, then the legs walk as fast as it slid.
    fn tick(&mut self, level: &mut Level) {
        self.bed_offset_y = 0.0;
        player_tick(self, level);
        self.walk_anim_speed_o = self.walk_anim_speed;
        let xxd = self.x - self.xo;
        let zzd = self.z - self.zo;
        let mut wst = mth::sqrt_f64(xxd * xxd + zzd * zzd) * 4.0;
        if wst > 1.0 {
            wst = 1.0;
        }
        self.walk_anim_speed += (wst - self.walk_anim_speed) * 0.4;
        self.walk_anim_pos += self.walk_anim_speed;
    }

    /// `setEquippedSlot`: what it holds (slot 0) or wears (1 to 4); `item` -1 for nothing.
    fn set_equipped_slot(&mut self, slot: i32, item: i32, aux_value: i32) {
        let stack = (item >= 0).then(|| ItemStack::new(item, 1, aux_value));
        if slot == 0 {
            let selected = self.inventory.selected as usize;
            if let Some(s) = self.inventory.items.get_mut(selected) {
                *s = stack;
            }
        } else if let Some(s) = self.inventory.armor.get_mut((slot - 1) as usize) {
            *s = stack;
        }
    }
}

impl Mob for RemotePlayer {
    pc_world::mob_common!();

    /// The arm's swing, a step of the slide, and the bob.
    fn ai_step(&mut self, level: &mut Level) {
        player_update_ai(self, level);
        if self.l_steps > 0 {
            let steps = self.l_steps as f64;
            let xt = self.x + (self.lx - self.x) / steps;
            let yt = self.y + (self.ly - self.y) / steps;
            let zt = self.z + (self.lz - self.z) / steps;
            let mut yrd = self.lyr - self.y_rot as f64;
            while yrd < -180.0 {
                yrd += 360.0;
            }
            while yrd >= 180.0 {
                yrd -= 360.0;
            }
            self.y_rot = (self.y_rot as f64 + yrd / steps) as f32;
            self.x_rot = (self.x_rot as f64 + (self.lxr - self.x_rot as f64) / steps) as f32;
            self.l_steps -= 1;
            self.set_pos(xt, yt, zt);
            let (y_rot, x_rot) = (self.y_rot, self.x_rot);
            self.set_rot(y_rot, x_rot);
        }

        self.o_bob = self.bob;
        let mut t_bob = mth::sqrt_f64(self.xd * self.xd + self.zd * self.zd);
        let mut t_tilt = java::atan(-self.yd * 0.2f32 as f64) as f32 * 15.0;
        if t_bob > 0.1 {
            t_bob = 0.1;
        }
        if !self.on_ground || self.health <= 0 {
            t_bob = 0.0;
        }
        if self.on_ground || self.health <= 0 {
            t_tilt = 0.0;
        }
        self.bob += (t_bob - self.bob) * 0.4;
        self.tilt += (t_tilt - self.tilt) * 0.8;
    }
}

impl Player for RemotePlayer {
    fn player(&self) -> &PlayerBase {
        &self.player
    }

    fn player_mut(&mut self) -> &mut PlayerBase {
        &mut self.player
    }

    fn prepare_for_tick(&mut self, level: &mut Level) {
        let _ = level;
    }

    /// Its place is its feet, so its eyes stay there when it gets up.
    fn set_default_head_height(&mut self) {
        self.height_offset = 0.0;
    }
}
