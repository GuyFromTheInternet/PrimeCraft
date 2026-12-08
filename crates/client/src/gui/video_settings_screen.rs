//! `VideoSettingsScreen`: the graphics, the view, the light and the frame rate (Java:
//! `net.minecraft.client.gui.VideoSettingsScreen`).
//!
//! After each click the screen is laid out again at the window's size in GUI pixels, so that a change of the GUI scale
//! shows at once, as Java's did.

use super::button::Button;
use super::options_screen::{option_buttons, toggle_option_button};
use super::screen::{self, Screen, ScreenBase};
use super::{GuiGraphics, tr};
use crate::game::play::Play;
use crate::options::GameOption;

/// `OPTIONS`: the options the screen sets, in its order.
const OPTIONS: [GameOption; 13] = [
    GameOption::Graphics,
    GameOption::RenderDistance,
    GameOption::AmbientOcclusion,
    GameOption::Gamma,
    GameOption::Bloom,
    GameOption::FramerateLimit,
    GameOption::Anaglyph,
    GameOption::ViewBobbing,
    GameOption::GuiScale,
    GameOption::Anisotropy,
    GameOption::LightPollution,
    GameOption::Vsync,
    GameOption::ChunkFade,
];

/// See the module docs.
#[derive(Debug, Default)]
pub struct VideoSettingsScreen {
    base: ScreenBase,
    last_screen: Option<Box<dyn Screen>>,
    title: String,
}

impl VideoSettingsScreen {
    /// `new VideoSettingsScreen(lastScreen, options)`.
    pub fn new(last_screen: Option<Box<dyn Screen>>) -> Self {
        VideoSettingsScreen { base: ScreenBase::default(), last_screen, title: "Video Settings".into() }
    }
}

impl Screen for VideoSettingsScreen {
    crate::screen_base!();

    fn init(&mut self, mc: &mut Play) {
        self.title = tr(mc, "options.videoTitle");
        let (w, h) = (self.base.width, self.base.height);
        let mut buttons = option_buttons(mc, &OPTIONS, w, h);
        buttons.push(Button::new(200, w / 2 - 100, h / 6 + 168, tr(mc, "gui.done")));
        self.base.buttons.extend(buttons);
    }

    fn button_clicked(&mut self, mc: &mut Play, button: usize) {
        if !self.base.buttons[button].active {
            return;
        }
        toggle_option_button(mc, &mut self.base.buttons[button]);
        if self.base.buttons[button].id == 200 {
            mc.options.save();
            mc.open_screen(self.last_screen.take());
        }
        let (width, height) = mc.gui_size();
        screen::init_screen(self, mc, width, height);
    }

    fn render(&mut self, mc: &mut Play, g: &mut GuiGraphics<'_>, xm: i32, ym: i32, _a: f32) {
        screen::render_background(&self.base, mc, g, 0);
        self.base.gc.draw_centered_string(g, &self.title, self.base.width / 2, 20, 16777215);
        screen::screen_render(&mut self.base, mc, g, xm, ym);
    }
}
