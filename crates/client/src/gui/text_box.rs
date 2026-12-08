//! `TextBox`: a one-line field a player types into, such as a world's name or a server's address (Java:
//! `net.minecraft.client.gui.TextBox`).
//!
//! Java's box held its screen to call `focusNextBox` on Tab; here [`TextBox::key_pressed`] says so and the screen
//! calls it.

use super::gui_component::GuiComponent;
use super::gui_graphics::GuiGraphics;
use super::screen;
use pc_platform::keys;
use pc_world::shared_constants;

/// See the module docs.
#[derive(Clone, Debug, PartialEq)]
pub struct TextBox {
    pub gc: GuiComponent,
    x: i32,
    y: i32,
    w: i32,
    h: i32,
    text: String,
    max_length: usize,
    tick_count: i32,
    pub focused: bool,
    pub active: bool,
}

impl TextBox {
    /// `new TextBox(screen, font, x, y, w, h, msg)`.
    pub fn new(x: i32, y: i32, w: i32, h: i32, msg: impl Into<String>) -> Self {
        TextBox {
            gc: GuiComponent::default(),
            x,
            y,
            w,
            h,
            text: msg.into(),
            max_length: 0,
            tick_count: 0,
            focused: false,
            active: true,
        }
    }

    pub fn set_text(&mut self, text: impl Into<String>) {
        self.text = text.into();
    }

    pub fn get_text(&self) -> &str {
        &self.text
    }

    /// `tick()`: the cursor's blink.
    pub fn tick(&mut self) {
        self.tick_count += 1;
    }

    /// `keyPressed(ch, eventKey)`: a pasted text (Ctrl+V, character 22) up to 32 characters in all, Backspace, or a
    /// character the font draws. Returns true on Tab, where Java called `screen.focusNextBox()`.
    pub fn key_pressed(&mut self, ch: char, key: i32) -> bool {
        if !(self.active && self.focused) {
            return false;
        }
        let tab = ch == '\t';
        if ch == '\u{16}' {
            let msg = screen::get_clipboard().unwrap_or_default();
            // Java counted UTF-16 units.
            let len = utf16_len(&self.text) as i64;
            let msg_units: Vec<u16> = msg.encode_utf16().collect();
            let to_add = (32 - len).min(msg_units.len() as i64);
            if to_add > 0 {
                self.text.push_str(&String::from_utf16_lossy(&msg_units[..to_add as usize]));
            }
        }
        if key == keys::KEY_BACKSPACE && !self.text.is_empty() {
            self.text.pop();
        }
        if shared_constants::is_acceptable(ch) && (utf16_len(&self.text) < self.max_length || self.max_length == 0) {
            self.text.push(ch);
        }
        tab
    }

    /// `mouseClicked(mx, my, buttonNum)`: a click on the box focuses it; elsewhere, it loses the focus.
    pub fn mouse_clicked(&mut self, mx: i32, my: i32, _button_num: i32) {
        let hovered = self.active && mx >= self.x && mx < self.x + self.w && my >= self.y && my < self.y + self.h;
        self.set_focus(hovered);
    }

    pub fn set_focus(&mut self, focused: bool) {
        if focused && !self.focused {
            self.tick_count = 0;
        }
        self.focused = focused;
    }

    /// `render()`: a grey frame, a black field, and the text with a blinking cursor while focused.
    pub fn render(&self, g: &mut GuiGraphics<'_>) {
        let (x, y, w, h) = (self.x, self.y, self.w, self.h);
        self.gc.fill(g, x - 1, y - 1, x + w + 1, y + h + 1, -6250336);
        self.gc.fill(g, x, y, x + w, y + h, -16777216);
        if self.active {
            let cursor = self.focused && self.tick_count / 6 % 2 == 0;
            let text = format!("{}{}", self.text, if cursor { "_" } else { "" });
            self.gc.draw_string(g, &text, x + 4, y + (h - 8) / 2, 14737632);
        } else {
            self.gc.draw_string(g, &self.text, x + 4, y + (h - 8) / 2, 7368816);
        }
    }

    /// `setMaxLength(maxLength)`: 0 for none.
    pub fn set_max_length(&mut self, max_length: usize) {
        self.max_length = max_length;
    }

    /// Where the box is: `(x, y, w, h)`.
    pub fn bounds(&self) -> (i32, i32, i32, i32) {
        (self.x, self.y, self.w, self.h)
    }

    /// `maxLength`: 0 for none.
    pub fn max_length(&self) -> usize {
        self.max_length
    }
}

/// A string's length as Java counted it, in UTF-16 units.
pub fn utf16_len(s: &str) -> usize {
    s.encode_utf16().count()
}
