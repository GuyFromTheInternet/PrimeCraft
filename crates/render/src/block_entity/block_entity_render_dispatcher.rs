//! `client.renderer.tileentity.TileEntityRenderDispatcher`: draws the block entities near the camera, each in the light
//! of its block, with the renderer for its kind.

use super::mob_spawner::MobSpawnerRenderer;
use super::sign::SignRenderer;
use super::{BlockEntityView, piston_piece, view_of};
use crate::entity::{EntityRenderDispatcher, Frame};
use pc_world::block_entity::BlockEntity;
use pc_world::entity::Entity;
use pc_world::level::LevelSource;

/// See the module docs.
#[derive(Default)]
pub struct BlockEntityRenderDispatcher {
    /// `playerRotY` and `playerRotX`: where the camera's mob looks, at this frame's partial tick.
    pub player_rot_y: f32,
    pub player_rot_x: f32,
    /// `xPlayer` to `zPlayer`: where the camera's mob is, which block entities are measured from.
    pub x_player: f64,
    pub y_player: f64,
    pub z_player: f64,
    /// `xOff` to `zOff`: where the camera is, which block entities are drawn from. The level renderer sets them.
    pub x_off: f64,
    pub y_off: f64,
    pub z_off: f64,
    sign: SignRenderer,
    spawner: MobSpawnerRenderer,
}

impl BlockEntityRenderDispatcher {
    pub fn new() -> Self {
        Self::default()
    }

    /// `prepare(level, textures, font, player, a)`: where the camera's mob is for this frame.
    pub fn prepare(&mut self, player: &dyn Entity, a: f32) {
        let b = player.base();
        let ad = a as f64;
        self.player_rot_y = b.y_rot_o + (b.y_rot - b.y_rot_o) * a;
        self.player_rot_x = b.x_rot_o + (b.x_rot - b.x_rot_o) * a;
        self.x_player = b.x_old + (b.x - b.x_old) * ad;
        self.y_player = b.y_old + (b.y - b.y_old) * ad;
        self.z_player = b.z_old + (b.z - b.z_old) * ad;
    }

    /// `render(e, a)`: the block entity, if it is drawn and within 64 blocks, in the light of its block.
    pub fn render(
        &mut self,
        frame: &mut Frame<'_>,
        entities: &mut EntityRenderDispatcher,
        e: &dyn BlockEntity,
        a: f32,
    ) {
        let Some(view) = view_of(e) else { return };
        let b = e.base();
        self.render_view(frame, entities, &view, b.x, b.y, b.z, a);
    }

    /// [`BlockEntityRenderDispatcher::render`] for a block entity given as its view, at block (`x`, `y`, `z`).
    #[allow(clippy::too_many_arguments)]
    pub fn render_view(
        &mut self,
        frame: &mut Frame<'_>,
        entities: &mut EntityRenderDispatcher,
        view: &BlockEntityView<'_>,
        x: i32,
        y: i32,
        z: i32,
        a: f32,
    ) {
        let xd = x as f64 + 0.5 - self.x_player;
        let yd = y as f64 + 0.5 - self.y_player;
        let zd = z as f64 + 0.5 - self.z_player;
        if xd * xd + yd * yd + zd * zd < 4096.0 {
            // `// WP16:` `WorldLight.setLight`.
            let light = frame.level.get_light_color(x, y, z, 0);
            frame.rs.set_light(light);
            frame.rs.color3(1.0, 1.0, 1.0);
            let (xo, yo, zo) = (x as f64 - self.x_off, y as f64 - self.y_off, z as f64 - self.z_off);
            self.render_at(frame, entities, view, x, y, z, xo, yo, zo, a);
        }
    }

    /// `render(entity, x, y, z, a)`: the block entity at block (`bx`, `by`, `bz`), drawn at (`x`, `y`, `z`).
    #[allow(clippy::too_many_arguments)]
    pub fn render_at(
        &mut self,
        frame: &mut Frame<'_>,
        entities: &mut EntityRenderDispatcher,
        view: &BlockEntityView<'_>,
        bx: i32,
        by: i32,
        bz: i32,
        x: f64,
        y: f64,
        z: f64,
        a: f32,
    ) {
        match view {
            BlockEntityView::Sign(sign) => self.sign.render(frame, sign, bx, by, bz, x, y, z),
            BlockEntityView::MobSpawner(spawner) => self.spawner.render(frame, entities, spawner, x, y, z, a),
            BlockEntityView::PistonPiece(piece) => {
                let icons = entities.icons().clone();
                let settings = entities.camera.options.mesh;
                piston_piece::render(frame, &icons, settings, piece, bx, by, bz, x, y, z, a);
            }
        }
    }
}
