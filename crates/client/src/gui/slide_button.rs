//! `SlideButton`: a slider for an option with a range, such as the volume or the field of view (Java:
//! `net.minecraft.client.gui.SlideButton`). It is a [`Button`] of kind [`ButtonKind::Slide`].
//!
//! It sets its option through [`SliderOptions`], which the game's options implement (WP19b's `Options`).

use super::button::{Button, ButtonKind};
use super::gui_graphics::GuiGraphics;

/// What a slider changes: the options, through one of their `Option`s (by ordinal).
pub trait SliderOptions {
    /// `options.set(option, value)`.
    fn set(&mut self, option: i32, value: f32);
    /// `options.getMessage(option)`: the slider's label for the value it now has.
    fn get_message(&self, option: i32) -> String;
    /// `options.getProgressValue(option)`: where the handle sits; an option of a few steps holds it at its step.
    fn get_progress_value(&self, option: i32) -> f32;
}

/// `new SlideButton(id, x, y, option, msg, value)`: 150 x 20.
pub fn slide_button(id: i32, x: i32, y: i32, option: i32, msg: impl Into<String>, value: f32) -> Button {
    Button { kind: ButtonKind::Slide { option, value, sliding: false }, ..Button::sized(id, x, y, 150, 20, msg) }
}

/// `SlideButton.renderBg`: while held, the value follows the mouse and the option takes it; then the handle.
pub(crate) fn render_bg(b: &mut Button, options: &mut dyn SliderOptions, g: &mut GuiGraphics<'_>, xm: i32) {
    if !b.visible {
        return;
    }
    let (x, y, w) = (b.x, b.y, b.w);
    let ButtonKind::Slide { option, value, sliding } = &mut b.kind else { return };
    if *sliding {
        *value = slide_to(xm, x, w);
        options.set(*option, *value);
        b.msg = options.get_message(*option);
        // An option of a few steps holds the handle at the step it is on.
        *value = options.get_progress_value(*option);
    }
    let handle = x + (*value * (w - 8) as f32) as i32;
    g.color(1.0, 1.0, 1.0, 1.0);
    b.gc.blit_sprite_part(g, "widget/button", 200, 20, 0, 0, handle, y, 4, 20);
    b.gc.blit_sprite_part(g, "widget/button", 200, 20, 196, 0, handle + 4, y, 4, 20);
}

/// `SlideButton.clicked`'s part once the click is on it: the handle jumps there, the option takes it, and the slider
/// is held.
pub(crate) fn clicked(b: &mut Button, options: &mut dyn SliderOptions, mx: i32) {
    let (x, w) = (b.x, b.w);
    let ButtonKind::Slide { option, value, sliding } = &mut b.kind else { return };
    *value = slide_to(mx, x, w);
    options.set(*option, *value);
    b.msg = options.get_message(*option);
    *value = options.get_progress_value(*option);
    *sliding = true;
}

/// The value at mouse x `xm` on a slider at `x`, `w` wide: 0 to 1, from 4 pixels in at each end.
fn slide_to(xm: i32, x: i32, w: i32) -> f32 {
    let value = (xm - (x + 4)) as f32 / (w - 8) as f32;
    value.clamp(0.0, 1.0)
}
