//! `Screen`: a page of the interface over the level or the menu background, with its buttons, which takes the mouse
//! and the keyboard while it is open (Java: `net.minecraft.client.gui.Screen`).
//!
//! A screen is a [`Screen`] trait object; what every screen has is in its [`ScreenBase`], and the Java base class's
//! bodies are the `screen_*` functions, which a screen's own method calls where Java called `super`. The game is
//! [`Play`], Java's `minecraft` as the screens saw it: the level, the player, the options, the HUD and the font.
//!
//! Opening a screen from inside another's event (`minecraft.setScreen(new X())` in `buttonClicked`) waits until the
//! event is over: the screen that is handling it is out of the game's hands meanwhile ([`Play::with_screen`]). Then the
//! old screen is removed and the new one laid out, in Java's order. A screen that hands itself to the next as the one
//! to go back to (`new OptionsScreen(this, ...)`) does so with [`Play::open_screen_with_parent`].

use super::button::Button;
use super::gui_component::GuiComponent;
use super::gui_graphics::GuiGraphics;
use super::screen_particle_engine::ScreenParticleEngine;
use crate::game::play::{self, Play, SoundCall};
use pc_platform::keys;
use pc_platform::{KeyEvent, KeyState, MouseEvent};
use std::any::Any;
use std::fmt;

/// Makes a screen with the one it goes back to (`new OptionsScreen(this, ...)`).
pub type WithParent = Box<dyn FnOnce(Box<dyn Screen>) -> Box<dyn Screen>>;

/// A screen made with the one it goes back to, as a plain function.
pub type MakeWithParent = fn(Box<dyn Screen>) -> Box<dyn Screen>;

/// What every screen has (Java: `Screen`'s fields).
#[derive(Debug, Default)]
pub struct ScreenBase {
    pub gc: GuiComponent,
    /// The screen's size in GUI pixels.
    pub width: i32,
    pub height: i32,
    pub buttons: Vec<Button>,
    /// `passEvents`: play also reads the mouse and keyboard while it is open (the inventory).
    pub pass_events: bool,
    /// `particles`: the screen's own particles, made new at each `init`.
    pub particles: ScreenParticleEngine,
    /// `clickedButton`: the button the mouse went down on, by index, until it comes up.
    clicked_button: Option<usize>,
}

/// See the module docs. The methods are Java's, with the game passed in where Java read `this.minecraft`.
pub trait Screen: Any {
    fn base(&self) -> &ScreenBase;
    fn base_mut(&mut self) -> &mut ScreenBase;

    /// Which of the screens play knows by name this is, if any (WP13's [`play::Screen`]): for play, the harness and
    /// tests. Menus are none of them.
    fn kind(&self) -> Option<play::Screen> {
        None
    }

    /// `init()`: lays the screen out for its size; the buttons were cleared first.
    fn init(&mut self, _mc: &mut Play) {}

    /// `render(xm, ym, a)`: the screen, with the mouse at (xm, ym) in GUI pixels.
    fn render(&mut self, mc: &mut Play, g: &mut GuiGraphics<'_>, xm: i32, ym: i32, a: f32) {
        screen_render(self.base_mut(), mc, g, xm, ym);
        let _ = a;
    }

    /// `keyPressed(eventCharacter, eventKey)`: Escape closes the screen.
    fn key_pressed(&mut self, mc: &mut Play, ch: char, key: i32) {
        screen_key_pressed(mc, ch, key);
    }

    /// `mouseClicked(x, y, buttonNum)`: the left button presses a button.
    fn mouse_clicked(&mut self, mc: &mut Play, x: i32, y: i32, button_num: i32) {
        for i in screen_mouse_clicked(self.base_mut(), mc, x, y, button_num) {
            self.button_clicked(mc, i);
        }
    }

    /// `mouseReleased(x, y, buttonNum)`: the button held lets go.
    fn mouse_released(&mut self, _mc: &mut Play, x: i32, y: i32, button_num: i32) {
        screen_mouse_released(self.base_mut(), x, y, button_num);
    }

    /// `buttonClicked(button)`: the button at this index in `buttons` was pressed.
    fn button_clicked(&mut self, _mc: &mut Play, _button: usize) {}

    /// `tick()`: once a client tick while open.
    fn tick(&mut self, _mc: &mut Play) {}

    /// `removed()`: the screen closes, or another replaces it.
    fn removed(&mut self, _mc: &mut Play) {}

    /// `isPauseScreen()`: whether it stops a singleplayer world.
    fn is_pause_screen(&self) -> bool {
        true
    }

    /// A container screen's picture and where it is (`AbstractContainerScreen`'s fields), for the harness and tests.
    fn container(&self) -> Option<&crate::gui::inventory::abstract_container_screen::AbstractContainerScreen> {
        None
    }

    /// `instanceof TitleScreen`: opening it clears the chat.
    fn is_title_screen(&self) -> bool {
        false
    }

    /// `instanceof ErrorScreen`: once open, no other screen replaces it.
    fn is_error_screen(&self) -> bool {
        false
    }

    /// `confirmResult(result, id)`: what a confirmation screen this one opened was answered.
    fn confirm_result(&mut self, _mc: &mut Play, _result: bool, _id: i32) {}

    /// `focusNextBox()`: Tab in a text box.
    fn focus_next_box(&mut self) {}

    /// `mouseEvent()`: a mouse event, at its place on the screen.
    fn mouse_event(&mut self, mc: &mut Play, event: &MouseEvent) {
        let (xm, ym) = mc.to_gui(event.x, event.y, self.base());
        if event.state {
            self.mouse_clicked(mc, xm, ym, event.button);
        } else {
            self.mouse_released(mc, xm, ym, event.button);
        }
    }

    /// `keyboardEvent()`: a key going down (or repeating) is pressed on the screen; F11 changes the window instead.
    fn keyboard_event(&mut self, mc: &mut Play, event: &KeyEvent) {
        if event.state != KeyState::Release {
            if event.key == keys::KEY_F11 {
                mc.window_requests.push(play::WindowRequest::ToggleFullscreen);
                return;
            }
            self.key_pressed(mc, event.character, event.key);
        }
    }

    fn as_any(&self) -> &dyn Any;
    fn as_any_mut(&mut self) -> &mut dyn Any;
}

impl fmt::Debug for dyn Screen {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self.kind() {
            Some(kind) => write!(f, "{kind:?}"),
            None => write!(f, "Screen({} buttons)", self.base().buttons.len()),
        }
    }
}

/// Implements [`Screen::base`], [`Screen::base_mut`], [`Screen::as_any`] and [`Screen::as_any_mut`] for a screen
/// whose [`ScreenBase`] is in the field `base`.
#[macro_export]
macro_rules! screen_base {
    () => {
        fn base(&self) -> &$crate::gui::screen::ScreenBase {
            &self.base
        }
        fn base_mut(&mut self) -> &mut $crate::gui::screen::ScreenBase {
            &mut self.base
        }
        fn as_any(&self) -> &dyn std::any::Any {
            self
        }
        fn as_any_mut(&mut self) -> &mut dyn std::any::Any {
            self
        }
    };
}

/// `Screen.init(minecraft, width, height)`: the size, new particles, no buttons, then the screen's own `init`.
pub fn init_screen(screen: &mut dyn Screen, mc: &mut Play, width: i32, height: i32) {
    let base = screen.base_mut();
    base.particles = ScreenParticleEngine::default();
    base.width = width;
    base.height = height;
    base.buttons.clear();
    screen.init(mc);
}

/// `Screen.render`: the buttons.
pub fn screen_render(base: &mut ScreenBase, mc: &mut Play, g: &mut GuiGraphics<'_>, xm: i32, ym: i32) {
    for button in &mut base.buttons {
        button.render(mc, g, xm, ym);
    }
}

/// `Screen.keyPressed`: Escape closes the screen and takes the mouse back.
pub fn screen_key_pressed(mc: &mut Play, _ch: char, key: i32) {
    if key == keys::KEY_ESCAPE {
        mc.open_screen(None);
        mc.grab_mouse();
    }
}

/// `Screen.mouseClicked`: each button under a left click is held and clicks. Returns the indices of the buttons that
/// clicked, for [`Screen::button_clicked`].
pub fn screen_mouse_clicked(base: &mut ScreenBase, mc: &mut Play, x: i32, y: i32, button_num: i32) -> Vec<usize> {
    let mut clicked = Vec::new();
    if button_num == 0 {
        for (i, button) in base.buttons.iter_mut().enumerate() {
            if button.clicked(mc, x, y) {
                base.clicked_button = Some(i);
                mc.sounds.push(SoundCall::Ui { name: "random.click".into(), volume: 1.0, pitch: 1.0 });
                clicked.push(i);
            }
        }
    }
    clicked
}

/// `Screen.mouseReleased`: the held button lets go.
pub fn screen_mouse_released(base: &mut ScreenBase, x: i32, y: i32, button_num: i32) {
    if let Some(i) = base.clicked_button
        && button_num == 0
    {
        if let Some(button) = base.buttons.get_mut(i) {
            button.released(x, y);
        }
        base.clicked_button = None;
    }
}

/// `Screen.renderBackground(vo)`: a dark veil over the level, or the dirt with no level.
pub fn render_background(base: &ScreenBase, mc: &Play, g: &mut GuiGraphics<'_>, vo: i32) {
    if mc.level.is_some() {
        base.gc.fill_gradient(g, 0, 0, base.width, base.height, -1072689136, -804253680);
    } else {
        render_dirt_background(base, g, vo);
    }
}

/// `Screen.renderDirtBackground(vo)`: the background texture tiled over the screen, 32 GUI pixels a tile, darkened.
pub fn render_dirt_background(base: &ScreenBase, g: &mut GuiGraphics<'_>, vo: i32) {
    let (w, h) = (base.width as f64, base.height as f64);
    g.textured_quad(
        "/gui/background.png",
        [0.0, 0.0, w, h],
        0.0,
        [0.0, vo as f64, w / 32.0, h / 32.0 + vo as f64],
        4210752,
        255,
    );
}

/// `Screen.getClipboard()`: the system clipboard's text; none when it holds no text or cannot be read, where Java
/// caught the exception.
pub fn get_clipboard() -> Option<String> {
    arboard::Clipboard::new().ok()?.get_text().ok()
}
