//! `SmallButton`: a 150 x 20 button, often for one of the options (Java: `net.minecraft.client.gui.SmallButton`).
//! It is a [`Button`] of kind [`ButtonKind::Small`].

use super::button::{Button, ButtonKind};

/// `new SmallButton(id, x, y, msg)`: 150 x 20, for no option.
pub fn small_button(id: i32, x: i32, y: i32, msg: impl Into<String>) -> Button {
    small_option_button(id, x, y, None, msg)
}

/// `new SmallButton(id, x, y, width, height, msg)`.
pub fn small_button_sized(id: i32, x: i32, y: i32, w: i32, h: i32, msg: impl Into<String>) -> Button {
    Button { kind: ButtonKind::Small { option: None }, ..Button::sized(id, x, y, w, h, msg) }
}

/// `new SmallButton(id, x, y, option, msg)`: 150 x 20, for an option (its ordinal in WP19b's `Options.Option`).
pub fn small_option_button(id: i32, x: i32, y: i32, option: Option<i32>, msg: impl Into<String>) -> Button {
    Button { kind: ButtonKind::Small { option }, ..Button::sized(id, x, y, 150, 20, msg) }
}
