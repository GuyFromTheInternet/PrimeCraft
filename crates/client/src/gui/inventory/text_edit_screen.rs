//! `TextEditScreen`: writing on a sign just placed, four lines of fifteen characters, the sign drawn large with a
//! blinking mark on the line being written (Java: `net.minecraft.client.gui.inventory.TextEditScreen`). When it
//! closes, the server is sent the text.
//!
//! The local player opens it where the sign item calls `openTextEdit` ([`crate::player::LocalPlayer`]); the sign is
//! the client's block entity at that place.

use crate::game::play::{self, Play, WindowRequest};
use crate::gui::GuiGraphics;
use crate::gui::button::Button;
use crate::gui::screen::{self, Screen, ScreenBase};
use crate::gui::text_box::utf16_len;
use pc_platform::keys;
use pc_protocol::ServerboundPacket;
use pc_render::block_entity::{BlockEntityView, SignView};
use pc_render::entity::Frame;
use pc_render::sky::NeutralLight;
use pc_world::block_entity::sign::SignBlockEntity;
use pc_world::ids::block as tile;
use pc_world::light::light_color::FULL_BRIGHT;
use pc_world::shared_constants;

/// The longest line, in UTF-16 units.
const MAX_LINE: usize = 15;

/// See the module docs.
#[derive(Debug, Default)]
pub struct TextEditScreen {
    base: ScreenBase,
    /// `title`: "Edit sign message:".
    title: String,
    /// Where the sign is.
    pub x: i32,
    pub y: i32,
    pub z: i32,
    frame: i32,
    line: i32,
}

impl TextEditScreen {
    pub fn new(x: i32, y: i32, z: i32) -> Self {
        TextEditScreen { x, y, z, ..TextEditScreen::default() }
    }

    /// The sign's four lines, as the client's level has them.
    pub fn messages(&self, mc: &Play) -> Option<[String; 4]> {
        let cl = mc.level.as_ref()?;
        let te = pc_world::level::LevelSource::get_tile_entity(&cl.level, self.x, self.y, self.z)?;
        Some(te.downcast_ref::<SignBlockEntity>()?.messages.clone())
    }

    /// Runs `f` on the sign, if it is there.
    fn with_sign<R>(&self, mc: &mut Play, f: impl FnOnce(&mut SignBlockEntity) -> R) -> Option<R> {
        let cl = mc.level.as_mut()?;
        let te = cl.level.get_tile_entity_mut(self.x, self.y, self.z)?;
        Some(f(te.downcast_mut::<SignBlockEntity>()?))
    }
}

impl Screen for TextEditScreen {
    crate::screen_base!();

    fn kind(&self) -> Option<play::Screen> {
        Some(play::Screen::TextEdit { x: self.x, y: self.y, z: self.z })
    }

    fn init(&mut self, mc: &mut Play) {
        // The constructor's title.
        self.title = mc.i18n.get("sign.edit").to_string();
        self.base.buttons.clear();
        mc.window_requests.push(WindowRequest::KeyRepeat(true));
        let (w, h) = (self.base.width, self.base.height);
        self.base.buttons.push(Button::new(0, w / 2 - 100, h / 4 + 120, mc.i18n.get("gui.done")));
    }

    /// The text goes to the server (`level.isOnline` always holds: every level is a server's).
    fn removed(&mut self, mc: &mut Play) {
        mc.window_requests.push(WindowRequest::KeyRepeat(false));
        if let (Some(lines), Some(c)) = (self.messages(mc), &mc.connection) {
            c.send(ServerboundPacket::SignUpdate { x: self.x, y: self.y, z: self.z, lines });
        }
    }

    fn tick(&mut self, _mc: &mut Play) {
        self.frame += 1;
    }

    fn button_clicked(&mut self, mc: &mut Play, button: usize) {
        let b = &self.base.buttons[button];
        if b.active && b.id == 0 {
            let (x, y, z) = (self.x, self.y, self.z);
            if let Some(cl) = &mut mc.level {
                cl.level.tile_entity_changed_at(x, y, z);
            }
            mc.open_screen(None);
        }
    }

    fn key_pressed(&mut self, mc: &mut Play, ch: char, key: i32) {
        if key == keys::KEY_UP {
            self.line = (self.line - 1) & 3;
        }
        if key == keys::KEY_DOWN || key == keys::KEY_ENTER || key == keys::KEY_KP_ENTER {
            self.line = (self.line + 1) & 3;
        }
        let line = self.line as usize;
        self.with_sign(mc, |sign| {
            let message = &mut sign.messages[line];
            if key == keys::KEY_BACKSPACE && !message.is_empty() {
                message.pop();
            }
            if shared_constants::is_acceptable(ch) && utf16_len(message) < MAX_LINE {
                message.push(ch);
            }
        });
    }

    fn render(&mut self, mc: &mut Play, g: &mut GuiGraphics<'_>, xm: i32, ym: i32, _a: f32) {
        screen::render_background(&self.base, mc, g, 0);
        let w = self.base.width;
        self.base.gc.draw_centered_string(g, &self.title, w / 2, 40, 16777215);
        g.push_matrix();
        g.translate((w / 2) as f32, 0.0, 50.0);
        let ss = 93.75;
        g.scale(-ss, -ss, -ss);
        g.rotate(180.0, 0.0, 1.0, 0.0);
        let (x, y, z) = (self.x, self.y, self.z);
        let (block, data) =
            mc.level.as_ref().map_or((0, 0), |cl| (cl.level.get_tile(x, y, z), cl.level.get_data(x, y, z)));
        let rot = if block == tile::SIGN {
            (data * 360) as f32 / 16.0
        } else {
            match data {
                2 => 180.0,
                4 => 90.0,
                5 => -90.0,
                _ => 0.0,
            }
        };
        g.rotate(rot, 0.0, 1.0, 0.0);
        g.translate(0.0, -1.0625, 0.0);
        let selected_line = if self.frame / 6 % 2 == 0 { self.line } else { -1 };
        let messages = self.messages(mc);
        let font = g.font;
        if let (Some(messages), Some(gpu), Some(cl)) = (messages, g.gpu(), &mc.level) {
            let view = BlockEntityView::Sign(SignView { messages: &messages, selected_line });
            gpu.rs.set_light(FULL_BRIGHT);
            let frame = &mut Frame {
                rs: &mut *gpu.rs,
                textures: &mut *gpu.textures,
                t: &mut *gpu.t,
                level: &cl.level,
                font,
                light: &NeutralLight,
                cover: None,
            };
            gpu.block_entities.render_at(frame, gpu.entities, &view, x, y, z, -0.5, -0.75, -0.5, 0.0);
        }
        g.pop_matrix();
        screen::screen_render(&mut self.base, mc, g, xm, ym);
    }
}
