//! `InventoryScreen`: the player's inventory, armour and 2 x 2 grid, with the player turning to look at the mouse
//! (Java: `net.minecraft.client.gui.inventory.InventoryScreen`). Opening it counts towards "Taking Inventory".

use super::abstract_container_screen::{AbstractContainerScreen, ContainerScreenKind};
use crate::game::play::{self, Play};
use crate::gui::GuiGraphics;
use crate::gui::screen::Screen;
use pc_render::entity::Frame;
use pc_render::sky::NeutralLight;
use pc_world::entity::player::PlayerStat;
use pc_world::light::light_color::FULL_BRIGHT;

/// See the module docs.
#[derive(Debug)]
pub struct InventoryScreen {
    c: AbstractContainerScreen,
    /// Where the mouse was last drawn at, for the player's gaze.
    x_mouse: f32,
    y_mouse: f32,
    /// The constructor's award is made once, at the first `init`.
    awarded: bool,
}

impl Default for InventoryScreen {
    fn default() -> Self {
        let mut c = AbstractContainerScreen::default();
        c.base.pass_events = true;
        InventoryScreen { c, x_mouse: 0.0, y_mouse: 0.0, awarded: false }
    }
}

impl ContainerScreenKind for InventoryScreen {
    fn container(&self) -> &AbstractContainerScreen {
        &self.c
    }

    fn container_mut(&mut self) -> &mut AbstractContainerScreen {
        &mut self.c
    }

    fn render_labels(&self, mc: &Play, g: &mut GuiGraphics<'_>) {
        g.draw(mc.i18n.get("container.crafting"), 86, 16, 4210752);
    }

    /// The picture, then the player drawn 30 times a block's size, turned towards the mouse.
    fn render_bg(&mut self, mc: &mut Play, g: &mut GuiGraphics<'_>, _a: f32) {
        g.bind_texture("/gui/inventory.png");
        g.color(1.0, 1.0, 1.0, 1.0);
        let (xo, yo) = (self.c.get_left_pos(), self.c.get_top_pos());
        self.c.base.gc.blit(g, xo, yo, 0, 0, self.c.image_width, self.c.image_height);
        g.push_matrix();
        g.translate((xo + 51) as f32, (yo + 75) as f32, 50.0);
        let ss = 30.0;
        g.scale(-ss, ss, ss);
        g.rotate(180.0, 0.0, 0.0, 1.0);
        let xd = (xo + 51) as f32 - self.x_mouse;
        let yd = (yo + 75 - 50) as f32 - self.y_mouse;
        g.rotate(135.0, 0.0, 1.0, 0.0);
        g.lighting_on();
        g.rotate(-135.0, 0.0, 1.0, 0.0);
        g.rotate(-((yd / 40.0).atan()) * 20.0, 1.0, 0.0, 0.0);
        let font = g.font;
        if let Some(gpu) = g.gpu() {
            mc.with_player(|p, cl| {
                let (oybr, oyr, oxr) = (p.y_body_rot, p.y_rot, p.x_rot);
                p.y_body_rot = (xd / 40.0).atan() * 20.0;
                p.y_rot = (xd / 40.0).atan() * 40.0;
                p.x_rot = -((yd / 40.0).atan()) * 20.0;
                p.min_brightness = 1.0;
                let rs = &mut *gpu.rs;
                rs.translate(0.0, p.height_offset, 0.0);
                rs.set_light(FULL_BRIGHT);
                gpu.entities.camera.player_rot_y = 180.0;
                let frame = &mut Frame {
                    rs,
                    textures: &mut *gpu.textures,
                    t: &mut *gpu.t,
                    level: &cl.level,
                    font,
                    light: &NeutralLight,
                    cover: None,
                };
                gpu.entities.render_at(frame, &*p, 0.0, 0.0, 0.0, 0.0, 1.0);
                p.min_brightness = 0.0;
                p.y_body_rot = oybr;
                p.y_rot = oyr;
                p.x_rot = oxr;
            });
        }
        g.pop_matrix();
        g.lighting_off();
    }

    /// `render`'s end: where the mouse is, for the next frame's gaze.
    fn rendered(&mut self, xm: i32, ym: i32) {
        self.x_mouse = xm as f32;
        self.y_mouse = ym as f32;
    }
}

impl Screen for InventoryScreen {
    crate::container_screen!(play::Screen::Inventory);

    fn init(&mut self, mc: &mut Play) {
        if !self.awarded {
            self.awarded = true;
            mc.stats.award_from_player(PlayerStat::OpenInventory, 1);
        }
        self.c.base.buttons.clear();
    }

    fn button_clicked(&mut self, mc: &mut Play, button: usize) {
        let id = self.c.base.buttons[button].id;
        if id == 0 {
            mc.open_screen(Some(crate::gui::achievement_screen()));
        }
        if id == 1 {
            mc.open_screen_with_parent(crate::gui::statistics_screen);
        }
    }
}
