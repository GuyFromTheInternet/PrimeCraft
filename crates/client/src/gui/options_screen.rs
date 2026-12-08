//! `OptionsScreen`: the sound, the mouse and the difficulty, and the ways to the video settings, the controls and the
//! language (Java: `net.minecraft.client.gui.OptionsScreen`).
//!
//! Its option buttons are laid out two to a row, as the video settings' are ([`option_buttons`]). Each of its ways
//! on saves the options first, as Java's did.

use super::button::{Button, ButtonKind};
use super::screen::{self, Screen, ScreenBase};
use super::slide_button::slide_button;
use super::small_button::small_option_button;
use super::{GuiGraphics, controls_screen, language_select_screen, tr, video_settings_screen};
use crate::game::play::Play;
use crate::options::GameOption;

/// `OPTIONS`: the options the screen sets, in its order.
const OPTIONS: [GameOption; 5] =
    [GameOption::Music, GameOption::Sound, GameOption::InvertMouse, GameOption::Sensitivity, GameOption::Difficulty];

/// See the module docs.
#[derive(Debug, Default)]
pub struct OptionsScreen {
    base: ScreenBase,
    last_screen: Option<Box<dyn Screen>>,
    title: String,
}

impl OptionsScreen {
    /// `new OptionsScreen(lastScreen, options)`: the screen goes back to `last_screen` (none: the game, or the title
    /// screen without a level).
    pub fn new(last_screen: Option<Box<dyn Screen>>) -> Self {
        OptionsScreen { base: ScreenBase::default(), last_screen, title: "Options".into() }
    }

    /// `new OptionsScreen(this, options)` from the screen that opens it.
    pub fn with_parent(parent: Box<dyn Screen>) -> Box<dyn Screen> {
        Box::new(Self::new(Some(parent)))
    }
}

/// The buttons for `options`, two to a row from (`width / 2 - 155`, `height / 6`), 160 across and 24 down: a slider
/// for an option with a range, a small button for the rest. Each button's id is its option's.
pub fn option_buttons(mc: &Play, options: &[GameOption], width: i32, height: i32) -> Vec<Button> {
    let mut buttons = Vec::new();
    for (position, &item) in options.iter().enumerate() {
        let position = position as i32;
        let (x, y) = (width / 2 - 155 + position % 2 * 160, height / 6 + 24 * (position >> 1));
        let msg = mc.options.get_message(item, &mc.i18n);
        if !item.is_progress() {
            buttons.push(small_option_button(item.get_id(), x, y, Some(item.get_id()), msg));
        } else {
            buttons.push(slide_button(item.get_id(), x, y, item.get_id(), msg, mc.options.get_progress_value(item)));
        }
    }
    buttons
}

/// `buttonClicked`'s first part on the option screens: a small button for an option (an id under 100) steps it on,
/// and shows its new value.
pub fn toggle_option_button(mc: &mut Play, button: &mut Button) {
    let ButtonKind::Small { option } = button.kind else { return };
    if button.id >= 100 {
        return;
    }
    if let Some(item) = option.and_then(GameOption::get_item) {
        mc.options.toggle(item, 1);
    }
    if let Some(item) = GameOption::get_item(button.id) {
        button.msg = mc.options.get_message(item, &mc.i18n);
    }
}

impl Screen for OptionsScreen {
    crate::screen_base!();

    fn init(&mut self, mc: &mut Play) {
        self.title = tr(mc, "options.title");
        let (w, h) = (self.base.width, self.base.height);
        let mut buttons = option_buttons(mc, &OPTIONS, w, h);
        // Video settings and controls share a row, as the options above do, to leave a row for the language.
        buttons.push(Button::sized(101, w / 2 - 155, h / 6 + 96 + 12, 150, 20, tr(mc, "options.video")));
        buttons.push(Button::sized(100, w / 2 + 5, h / 6 + 96 + 12, 150, 20, tr(mc, "options.controls")));
        buttons.push(Button::new(102, w / 2 - 100, h / 6 + 120 + 12, tr(mc, "options.language")));
        buttons.push(Button::new(200, w / 2 - 100, h / 6 + 168, tr(mc, "gui.done")));
        self.base.buttons.extend(buttons);
    }

    fn button_clicked(&mut self, mc: &mut Play, button: usize) {
        if !self.base.buttons[button].active {
            return;
        }
        toggle_option_button(mc, &mut self.base.buttons[button]);
        match self.base.buttons[button].id {
            101 => {
                mc.options.save();
                mc.open_screen_with_parent(|p| Box::new(video_settings_screen::VideoSettingsScreen::new(Some(p))));
            }
            100 => {
                mc.options.save();
                mc.open_screen_with_parent(|p| Box::new(controls_screen::ControlsScreen::new(Some(p))));
            }
            102 => {
                mc.options.save();
                mc.open_screen_with_parent(|p| Box::new(language_select_screen::LanguageSelectScreen::new(Some(p))));
            }
            200 => {
                mc.options.save();
                mc.open_screen(self.last_screen.take());
            }
            _ => {}
        }
    }

    fn render(&mut self, mc: &mut Play, g: &mut GuiGraphics<'_>, xm: i32, ym: i32, _a: f32) {
        screen::render_background(&self.base, mc, g, 0);
        self.base.gc.draw_centered_string(g, &self.title, self.base.width / 2, 20, 16777215);
        screen::screen_render(&mut self.base, mc, g, xm, ym);
    }
}
