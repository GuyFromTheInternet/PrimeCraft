//! `LanguageSelectScreen`: a button for each of the game's languages, the one in use greyed out (Java:
//! `net.minecraft.client.gui.LanguageSelectScreen`, PrimeCraft's own).
//!
//! Choosing one changes the game's language and saves it in the options, then opens the screen again so that its
//! own text is in the new language.

use super::button::Button;
use super::screen::{self, Screen, ScreenBase};
use super::{GuiGraphics, tr};
use crate::game::play::Play;

/// See the module docs.
#[derive(Debug, Default)]
pub struct LanguageSelectScreen {
    base: ScreenBase,
    last_screen: Option<Box<dyn Screen>>,
    /// The language codes, by button id.
    codes: Vec<String>,
    title: String,
    warning: String,
}

impl LanguageSelectScreen {
    /// `new LanguageSelectScreen(lastScreen, options)`.
    pub fn new(last_screen: Option<Box<dyn Screen>>) -> Self {
        LanguageSelectScreen { last_screen, ..Self::default() }
    }
}

impl Screen for LanguageSelectScreen {
    crate::screen_base!();

    fn init(&mut self, mc: &mut Play) {
        self.title = tr(mc, "options.languageTitle");
        self.warning = tr(mc, "options.languageWarning");
        self.codes.clear();
        let (w, h) = (self.base.width, self.base.height);
        for (i, (code, name)) in mc.i18n.get_languages().iter().enumerate() {
            let mut button = Button::new(i as i32, w / 2 - 100, h / 6 + 24 * i as i32, name.clone());
            button.active = code != mc.i18n.get_language();
            self.base.buttons.push(button);
            self.codes.push(code.clone());
        }
        self.base.buttons.push(Button::new(200, w / 2 - 100, h / 6 + 168, tr(mc, "gui.done")));
    }

    fn button_clicked(&mut self, mc: &mut Play, button: usize) {
        let button = &self.base.buttons[button];
        if !button.active {
            return;
        }
        if button.id == 200 {
            mc.open_screen(self.last_screen.take());
        } else if let Some(code) = usize::try_from(button.id).ok().and_then(|i| self.codes.get(i)) {
            mc.i18n.set_language(code);
            mc.options.language = mc.i18n.get_language().to_string();
            mc.options.save();
            // Build the screen again, so that its own text is in the new language too.
            let last_screen = self.last_screen.take();
            mc.open_screen(Some(Box::new(LanguageSelectScreen::new(last_screen))));
        }
    }

    fn render(&mut self, mc: &mut Play, g: &mut GuiGraphics<'_>, xm: i32, ym: i32, _a: f32) {
        screen::render_background(&self.base, mc, g, 0);
        let (w, h) = (self.base.width, self.base.height);
        self.base.gc.draw_centered_string(g, &self.title, w / 2, 20, 16777215);
        self.base.gc.draw_centered_string(g, &format!("({})", self.warning), w / 2, h / 6 + 148, 8421504);
        screen::screen_render(&mut self.base, mc, g, xm, ym);
    }
}
