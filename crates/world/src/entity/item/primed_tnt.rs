//! `world.entity.item.PrimedTnt`: lit TNT. It falls and slides for its fuse (80 ticks when lit), then explodes with
//! power 4. PrimeCraft adds a softened flash for drawing.

use crate::entity::EntityKind;
use crate::entity::entity::{Entity, EntityBase};
use crate::level::Level;
use pc_core::{mth, randoms};
use pc_nbt::CompoundTag;
use std::f32::consts::PI;

/// See the module docs.
#[derive(Clone, Debug)]
pub struct PrimedTnt {
    pub entity: EntityBase,
    /// Ticks of fuse left.
    pub life: i32,
}

crate::entity_deref!(PrimedTnt, entity, EntityBase);

impl PrimedTnt {
    /// `new PrimedTnt(level)`, for loading.
    pub fn empty(level: &Level) -> Self {
        let mut entity = EntityBase::new(level.next_entity_id());
        entity.blocks_building = true;
        entity.set_size(0.98, 0.98);
        entity.height_offset = entity.bb_height / 2.0;
        PrimedTnt { entity, life: 0 }
    }

    /// `new PrimedTnt(level, x, y, z)`: lit at a place, with a small hop in a random direction.
    pub fn new(level: &Level, x: f64, y: f64, z: f64) -> Self {
        let mut t = Self::empty(level);
        let b = &mut t.entity;
        b.set_pos(x, y, z);
        let rot = (randoms::random() * PI as f64 * 2.0) as f32;
        b.xd = (-mth::sin(rot * PI / 180.0) * 0.02) as f64;
        b.yd = 0.2f32 as f64;
        b.zd = (-mth::cos(rot * PI / 180.0) * 0.02) as f64;
        t.life = 80;
        // Where it was last tick, which it is drawn from until its first tick: where it is, as moveTo would set it.
        let b = &mut t.entity;
        b.x_old = x;
        b.xo = x;
        b.y_old = y;
        b.yo = y;
        b.z_old = z;
        b.zo = z;
        t
    }

    /// `getFlash(a)`: how white the block flashes, 0 to 1, `a` of a tick in. White for half of every ten ticks as in
    /// b1.7.3, but coming on and going off in a moment (a tick and a half up, two and a half down) rather than at once.
    pub fn get_flash(&self, a: f32) -> f32 {
        // Ticks since the fuse last stood at a whole ten; the flash is on from five to ten.
        let fuse = self.life as f32 + 1.0 - a;
        let mut since = -fuse - 10.0 * mth::floor(-fuse / 10.0) as f32;
        if since < 2.5 {
            since += 10.0;
        }
        smooth(4.25, 5.75, since) * (1.0 - smooth(8.75, 11.25, since))
    }
}

/// A smoothstep from `from` to `to`.
fn smooth(from: f32, to: f32, x: f32) -> f32 {
    let t = 0.0f32.max(1.0f32.min((x - from) / (to - from)));
    t * t * (3.0 - 2.0 * t)
}

impl Entity for PrimedTnt {
    crate::entity_common!(EntityKind::PrimedTnt);

    fn make_step_sound(&self) -> bool {
        false
    }

    fn is_pickable(&self) -> bool {
        !self.removed
    }

    fn tick(&mut self, level: &mut Level) {
        let b = &mut self.entity;
        b.xo = b.x;
        b.yo = b.y;
        b.zo = b.z;
        b.yd -= 0.04f32 as f64;
        let (xd, yd, zd) = (b.xd, b.yd, b.zd);
        self.move_(level, xd, yd, zd);
        let b = &mut self.entity;
        b.xd *= 0.98f32 as f64;
        b.yd *= 0.98f32 as f64;
        b.zd *= 0.98f32 as f64;
        if b.on_ground {
            b.xd *= 0.7f32 as f64;
            b.zd *= 0.7f32 as f64;
            b.yd *= -0.5;
        }
        let life = self.life;
        self.life -= 1;
        if life <= 0 {
            self.remove(level);
            if !level.is_online {
                let (x, y, z) = (self.x, self.y, self.z);
                level.explode(None, x, y, z, 4.0, false);
            }
        } else {
            level.add_particle("smoke", self.x, self.y + 0.5, self.z, 0.0, 0.0, 0.0);
        }
    }

    fn add_additional_save_data(&self, tag: &mut CompoundTag) {
        tag.put_byte("Fuse", self.life as i8);
    }

    fn read_additional_save_data(&mut self, tag: &CompoundTag) {
        self.life = tag.get_byte("Fuse") as i32;
    }
}
