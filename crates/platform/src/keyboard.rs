//! The keyboard: a queue of key events, each with the character it typed.
//!
//! As in the Java PrimeCraft, a key and the character it types arrive as one event, so screens handle both in one
//! `key_pressed(char, key)` call. A character that arrives without a key (from an input method) gets an event of its
//! own with the key [`KEY_NONE`]. Keys that type control characters (Tab, Enter, Backspace, Escape, Delete, and Ctrl
//! with a letter) carry those characters; Ctrl+V is character 22, which is how text boxes recognise a paste.
//!
//! Events are queued as the window delivers them and the game takes them during its tick with [`Keyboard::next`], the
//! same way for every screen and for play.

use crate::keys::*;
use std::collections::VecDeque;
use winit::keyboard::ModifiersState;

const CAPACITY: usize = 255;

/// Whether an event is a release, a press or a held key's repeat.
#[derive(Copy, Clone, Debug, PartialEq, Eq)]
pub enum KeyState {
    Release,
    Press,
    Repeat,
}

/// One key event.
#[derive(Copy, Clone, Debug, PartialEq, Eq)]
pub struct KeyEvent {
    /// The GLFW-numbered key ([`crate::keys`]), or [`KEY_NONE`] for a character alone.
    pub key: i32,
    pub state: KeyState,
    /// The character typed, or `'\0'`. Java chars, so only the Basic Multilingual Plane.
    pub character: char,
}

#[derive(Debug)]
pub struct Keyboard {
    queue: VecDeque<KeyEvent>,
    current: Option<KeyEvent>,
    repeat_events: bool,
    down: Box<[bool; KEY_LAST as usize + 1]>,
}

impl Default for Keyboard {
    fn default() -> Self {
        Self {
            queue: VecDeque::with_capacity(CAPACITY),
            current: None,
            repeat_events: false,
            down: Box::new([false; KEY_LAST as usize + 1]),
        }
    }
}

impl Keyboard {
    /// A key went down, repeated, or came up, with the text it typed (if any) and the modifiers held.
    pub(crate) fn on_key(&mut self, key: i32, pressed: bool, repeat: bool, text: Option<&str>, mods: ModifiersState) {
        if let Some(slot) = self.slot(key) {
            if !pressed && !self.down[slot] {
                // As GLFW: a key that was not down cannot come up (focus changes send these).
                return;
            }
            self.down[slot] = pressed;
        }
        if repeat && !self.repeat_events {
            return;
        }
        let state = match (pressed, repeat) {
            (false, _) => KeyState::Release,
            (true, false) => KeyState::Press,
            (true, true) => KeyState::Repeat,
        };
        let mut typed = text.into_iter().flat_map(str::chars).filter(|&c| is_typed(c));
        let control = if pressed { control_character(key, mods) } else { '\0' };
        let character = if control != '\0' {
            control
        } else if pressed {
            typed.next().unwrap_or('\0')
        } else {
            '\0'
        };
        self.push(KeyEvent { key, state, character });
        // More characters than the key can carry come as events of their own, as GLFW delivered them. A Ctrl shortcut
        // types nothing (winit still reports Ctrl+V's text as "v"), but AltGr, which Windows reports as Ctrl+Alt,
        // does: "@" on a German keyboard.
        let shortcut = control != '\0' && mods.control_key() && !mods.alt_key();
        if pressed && !shortcut {
            for c in typed {
                self.push(KeyEvent { key: KEY_NONE, state: KeyState::Press, character: c });
            }
        }
    }

    /// Text that came without a key, such as an input method's committed text.
    pub(crate) fn on_text(&mut self, text: &str) {
        for c in text.chars().filter(|&c| is_typed(c)) {
            self.push(KeyEvent { key: KEY_NONE, state: KeyState::Press, character: c });
        }
    }

    /// Every held key comes up, as when the window loses focus.
    pub(crate) fn release_all(&mut self) {
        for key in 0..=KEY_LAST {
            if self.down[key as usize] {
                self.down[key as usize] = false;
                self.push(KeyEvent { key, state: KeyState::Release, character: '\0' });
            }
        }
    }

    fn slot(&self, key: i32) -> Option<usize> {
        (0..=KEY_LAST).contains(&key).then_some(key as usize)
    }

    fn push(&mut self, event: KeyEvent) {
        if self.queue.len() == CAPACITY {
            // A full queue drops the oldest event rather than the newest; nobody reads 255 keys late anyway.
            self.queue.pop_front();
        }
        self.queue.push_back(event);
    }

    /// Moves to the next queued event; false when there is none.
    pub fn next(&mut self) -> bool {
        self.current = self.queue.pop_front();
        self.current.is_some()
    }

    /// The next queued event, for code that prefers it whole.
    pub fn next_event(&mut self) -> Option<KeyEvent> {
        self.next().then(|| self.current.unwrap())
    }

    pub fn event_key(&self) -> i32 {
        self.current.map_or(KEY_NONE, |e| e.key)
    }

    /// True for a press (or a repeat, when repeats are on), false for a release.
    pub fn event_key_state(&self) -> bool {
        self.current.is_some_and(|e| e.state != KeyState::Release)
    }

    pub fn is_repeat_event(&self) -> bool {
        self.current.is_some_and(|e| e.state == KeyState::Repeat)
    }

    pub fn event_character(&self) -> char {
        self.current.map_or('\0', |e| e.character)
    }

    pub fn is_key_down(&self, key: i32) -> bool {
        self.slot(key).is_some_and(|slot| self.down[slot])
    }

    pub fn is_shift_down(&self) -> bool {
        self.is_key_down(KEY_LEFT_SHIFT) || self.is_key_down(KEY_RIGHT_SHIFT)
    }

    /// Whether a held key keeps producing events, as text boxes want. Off by default.
    pub fn enable_repeat_events(&mut self, enable: bool) {
        self.repeat_events = enable;
    }

    /// Drops every queued event, such as keys pressed while a screen was being replaced.
    pub fn clear_events(&mut self) {
        self.queue.clear();
        self.current = None;
    }
}

/// A character the game may receive as typed text: Java's char range, and no control characters, which come from
/// [`control_character`] instead.
fn is_typed(c: char) -> bool {
    (c as u32) <= 0xFFFF && !c.is_control()
}

/// The character a key types that the platform leaves out of its text input, or `'\0'`.
fn control_character(key: i32, mods: ModifiersState) -> char {
    if mods.control_key() && (KEY_A..=KEY_Z).contains(&key) {
        return char::from_u32((key - KEY_A + 1) as u32).unwrap_or('\0');
    }
    match key {
        KEY_TAB => '\t',
        KEY_ENTER | KEY_KP_ENTER => '\r',
        KEY_BACKSPACE => '\u{8}',
        KEY_ESCAPE => '\u{1b}',
        KEY_DELETE => '\u{7f}',
        _ => '\0',
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn characters_ride_on_their_keys() {
        let mut k = Keyboard::default();
        k.on_key(KEY_A, true, false, Some("a"), ModifiersState::empty());
        k.on_key(KEY_A + 21, true, false, Some("v"), ModifiersState::CONTROL);
        k.on_key(KEY_A, false, false, None, ModifiersState::empty());
        k.on_text("ж");
        // AltGr+Q on a German keyboard: the Ctrl+Q control character, then the "@" it typed.
        k.on_key(KEY_A + 16, true, false, Some("@"), ModifiersState::CONTROL | ModifiersState::ALT);
        assert!(k.next());
        assert_eq!((k.event_key(), k.event_character(), k.event_key_state()), (KEY_A, 'a', true));
        assert!(k.next());
        assert_eq!(k.event_character(), '\u{16}', "Ctrl+V is character 22");
        assert!(k.next());
        assert!(!k.event_key_state());
        assert!(k.next());
        assert_eq!((k.event_key(), k.event_character()), (KEY_NONE, 'ж'));
        assert!(k.next());
        assert_eq!((k.event_key(), k.event_character()), (KEY_A + 16, '\u{11}'));
        assert!(k.next());
        assert_eq!((k.event_key(), k.event_character()), (KEY_NONE, '@'));
        assert!(!k.next());
    }

    #[test]
    fn repeats_only_when_asked() {
        let mut k = Keyboard::default();
        k.on_key(KEY_BACKSPACE, true, false, None, ModifiersState::empty());
        k.on_key(KEY_BACKSPACE, true, true, None, ModifiersState::empty());
        assert!(k.next() && !k.next());
        k.enable_repeat_events(true);
        k.on_key(KEY_BACKSPACE, true, true, None, ModifiersState::empty());
        assert!(k.next() && k.is_repeat_event());
    }

    #[test]
    fn release_without_press_is_dropped() {
        let mut k = Keyboard::default();
        k.on_key(KEY_SPACE, false, false, None, ModifiersState::empty());
        assert!(!k.next());
        k.on_key(KEY_SPACE, true, false, Some(" "), ModifiersState::empty());
        k.release_all();
        assert!(k.next() && k.next() && !k.event_key_state());
        assert!(!k.is_key_down(KEY_SPACE));
    }
}
