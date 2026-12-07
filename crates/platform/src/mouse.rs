//! The mouse. Positions are in framebuffer pixels with the origin at the top left, so they match the size the game
//! renders at even where the desktop scales windows. While the mouse is grabbed the cursor is hidden and held, and only
//! its movement counts ([`Mouse::get_dx`], [`Mouse::get_dy`]), taken unaccelerated from the device.
//!
//! Button presses, releases and wheel turns are queued as the window delivers them, and the game takes them during
//! its tick with [`Mouse::next`].

use std::collections::VecDeque;

const CAPACITY: usize = 127;
/// Buttons 0 left, 1 right, 2 middle, then the side buttons; GLFW's numbering.
pub const BUTTONS: usize = 8;

/// One mouse event: a button (0 left, 1 right, 2 middle) or, with button -1, a wheel turn.
#[derive(Copy, Clone, Debug, PartialEq, Eq)]
pub struct MouseEvent {
    pub button: i32,
    pub state: bool,
    /// Whole wheel notches, positive away from the user; 0 for a button event.
    pub wheel: i32,
    pub x: i32,
    pub y: i32,
}

#[derive(Debug, Default)]
pub struct Mouse {
    queue: VecDeque<MouseEvent>,
    current: Option<MouseEvent>,
    buttons: [bool; BUTTONS],
    x: f64,
    y: f64,
    placed: bool,
    move_x: f64,
    move_y: f64,
    wheel: f64,
    pub(crate) grabbed: bool,
}

impl Mouse {
    /// The cursor moved to `(x, y)` in framebuffer pixels. While grabbed, movement comes from
    /// [`Mouse::on_raw_motion`] instead: a held cursor stops at the window's edges.
    pub(crate) fn on_cursor_moved(&mut self, x: f64, y: f64) {
        if self.placed && !self.grabbed {
            self.move_x += x - self.x;
            self.move_y += y - self.y;
        }
        self.x = x;
        self.y = y;
        self.placed = true;
    }

    /// Unaccelerated movement from the device, counted only while grabbed.
    pub(crate) fn on_raw_motion(&mut self, dx: f64, dy: f64) {
        if self.grabbed {
            self.move_x += dx;
            self.move_y += dy;
        }
    }

    pub(crate) fn on_button(&mut self, button: i32, down: bool) {
        if !(0..BUTTONS as i32).contains(&button) {
            return;
        }
        self.buttons[button as usize] = down;
        self.push(button, down, 0);
    }

    /// The wheel turned by `notches` (fractions allowed, positive away from the user).
    pub(crate) fn on_scroll(&mut self, notches: f64) {
        self.wheel += notches;
        let whole = self.wheel as i32;
        if whole != 0 {
            // Trackpads scroll in fractions of a notch; the game counts whole notches, so the rest waits for more.
            self.wheel -= whole as f64;
            self.push(-1, false, whole);
        }
    }

    /// Every held button comes up, as when the window loses focus.
    pub(crate) fn release_all(&mut self) {
        for button in 0..BUTTONS {
            if self.buttons[button] {
                self.buttons[button] = false;
                self.push(button as i32, false, 0);
            }
        }
    }

    /// Forgets where the cursor was, so the jump of a grab or release does not count as movement.
    pub(crate) fn reset_motion(&mut self) {
        self.placed = false;
        self.move_x = 0.0;
        self.move_y = 0.0;
    }

    fn push(&mut self, button: i32, state: bool, wheel: i32) {
        if self.queue.len() == CAPACITY {
            self.queue.pop_front();
        }
        self.queue.push_back(MouseEvent { button, state, wheel, x: self.x as i32, y: self.y as i32 });
    }

    /// Moves to the next queued event; false when there is none.
    pub fn next(&mut self) -> bool {
        self.current = self.queue.pop_front();
        self.current.is_some()
    }

    /// The button of the event: 0 left, 1 right, 2 middle; -1 for a wheel turn.
    pub fn event_button(&self) -> i32 {
        self.current.map_or(-1, |e| e.button)
    }

    pub fn event_button_state(&self) -> bool {
        self.current.is_some_and(|e| e.state)
    }

    /// Whole wheel notches of the event, positive away from the user; 0 for a button event.
    pub fn event_dwheel(&self) -> i32 {
        self.current.map_or(0, |e| e.wheel)
    }

    pub fn event_x(&self) -> i32 {
        self.current.map_or(self.x(), |e| e.x)
    }

    pub fn event_y(&self) -> i32 {
        self.current.map_or(self.y(), |e| e.y)
    }

    /// The cursor's position in framebuffer pixels from the left.
    pub fn x(&self) -> i32 {
        self.x as i32
    }

    /// The cursor's position in framebuffer pixels from the top.
    pub fn y(&self) -> i32 {
        self.y as i32
    }

    /// Horizontal movement since the last call, in pixels, positive to the right.
    pub fn get_dx(&mut self) -> f32 {
        std::mem::take(&mut self.move_x) as f32
    }

    /// Vertical movement since the last call, in pixels, positive downwards.
    pub fn get_dy(&mut self) -> f32 {
        std::mem::take(&mut self.move_y) as f32
    }

    pub fn is_button_down(&self, button: i32) -> bool {
        (0..BUTTONS as i32).contains(&button) && self.buttons[button as usize]
    }

    pub fn is_grabbed(&self) -> bool {
        self.grabbed
    }

    /// Drops every queued event.
    pub fn clear_events(&mut self) {
        self.queue.clear();
        self.current = None;
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn wheel_counts_whole_notches() {
        let mut m = Mouse::default();
        m.on_scroll(0.4);
        assert!(!m.next());
        m.on_scroll(0.7);
        assert!(m.next());
        assert_eq!((m.event_button(), m.event_dwheel()), (-1, 1));
    }

    #[test]
    fn grabbed_motion_is_raw() {
        let mut m = Mouse::default();
        m.on_cursor_moved(10.0, 10.0);
        m.on_cursor_moved(15.0, 12.0);
        assert_eq!((m.get_dx(), m.get_dy()), (5.0, 2.0));
        m.grabbed = true;
        m.on_cursor_moved(500.0, 500.0);
        m.on_raw_motion(3.0, -4.0);
        assert_eq!((m.get_dx(), m.get_dy()), (3.0, -4.0));
        assert_eq!(m.get_dx(), 0.0);
    }
}
