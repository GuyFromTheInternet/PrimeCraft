//! Key codes. The game numbers keys as GLFW does (`GLFW_KEY_*`), as the Java PrimeCraft did: `options.txt` key
//! bindings, the harness's `key` command and the controls screen all use these numbers, so a Java PrimeCraft
//! `options.txt` keeps working. winit's physical key codes are translated in [`from_winit`]; like GLFW's, they name a
//! key by its place on a US keyboard, whatever the layout.

use std::collections::HashMap;
use std::sync::LazyLock;
use winit::keyboard::KeyCode;

/// No key: the key of an event that only carries a typed character (`GLFW_KEY_UNKNOWN`).
pub const KEY_NONE: i32 = -1;
pub const KEY_SPACE: i32 = 32;
pub const KEY_APOSTROPHE: i32 = 39;
pub const KEY_COMMA: i32 = 44;
pub const KEY_MINUS: i32 = 45;
pub const KEY_PERIOD: i32 = 46;
pub const KEY_SLASH: i32 = 47;
pub const KEY_0: i32 = 48;
pub const KEY_1: i32 = 49;
pub const KEY_9: i32 = 57;
pub const KEY_SEMICOLON: i32 = 59;
pub const KEY_EQUAL: i32 = 61;
pub const KEY_A: i32 = 65;
pub const KEY_Z: i32 = 90;
pub const KEY_LEFT_BRACKET: i32 = 91;
pub const KEY_BACKSLASH: i32 = 92;
pub const KEY_RIGHT_BRACKET: i32 = 93;
pub const KEY_GRAVE_ACCENT: i32 = 96;
pub const KEY_WORLD_1: i32 = 161;
pub const KEY_WORLD_2: i32 = 162;
pub const KEY_ESCAPE: i32 = 256;
pub const KEY_ENTER: i32 = 257;
pub const KEY_TAB: i32 = 258;
pub const KEY_BACKSPACE: i32 = 259;
pub const KEY_INSERT: i32 = 260;
pub const KEY_DELETE: i32 = 261;
pub const KEY_RIGHT: i32 = 262;
pub const KEY_LEFT: i32 = 263;
pub const KEY_DOWN: i32 = 264;
pub const KEY_UP: i32 = 265;
pub const KEY_PAGE_UP: i32 = 266;
pub const KEY_PAGE_DOWN: i32 = 267;
pub const KEY_HOME: i32 = 268;
pub const KEY_END: i32 = 269;
pub const KEY_CAPS_LOCK: i32 = 280;
pub const KEY_SCROLL_LOCK: i32 = 281;
pub const KEY_NUM_LOCK: i32 = 282;
pub const KEY_PRINT_SCREEN: i32 = 283;
pub const KEY_PAUSE: i32 = 284;
pub const KEY_F1: i32 = 290;
pub const KEY_F2: i32 = 291;
pub const KEY_F3: i32 = 292;
pub const KEY_F11: i32 = 300;
pub const KEY_F12: i32 = 301;
pub const KEY_KP_0: i32 = 320;
pub const KEY_KP_DECIMAL: i32 = 330;
pub const KEY_KP_DIVIDE: i32 = 331;
pub const KEY_KP_MULTIPLY: i32 = 332;
pub const KEY_KP_SUBTRACT: i32 = 333;
pub const KEY_KP_ADD: i32 = 334;
pub const KEY_KP_ENTER: i32 = 335;
pub const KEY_KP_EQUAL: i32 = 336;
pub const KEY_LEFT_SHIFT: i32 = 340;
pub const KEY_LEFT_CONTROL: i32 = 341;
pub const KEY_LEFT_ALT: i32 = 342;
pub const KEY_LEFT_SUPER: i32 = 343;
pub const KEY_RIGHT_SHIFT: i32 = 344;
pub const KEY_RIGHT_CONTROL: i32 = 345;
pub const KEY_RIGHT_ALT: i32 = 346;
pub const KEY_RIGHT_SUPER: i32 = 347;
pub const KEY_MENU: i32 = 348;
/// The highest key code (`GLFW_KEY_LAST`).
pub const KEY_LAST: i32 = 348;

/// The GLFW-numbered key for a winit physical key, or [`KEY_NONE`] for a key GLFW has no number for.
pub fn from_winit(code: KeyCode) -> i32 {
    use KeyCode::*;
    match code {
        Space => KEY_SPACE,
        Quote => KEY_APOSTROPHE,
        Comma => KEY_COMMA,
        Minus => KEY_MINUS,
        Period => KEY_PERIOD,
        Slash => KEY_SLASH,
        Digit0 => KEY_0,
        Digit1 => KEY_0 + 1,
        Digit2 => KEY_0 + 2,
        Digit3 => KEY_0 + 3,
        Digit4 => KEY_0 + 4,
        Digit5 => KEY_0 + 5,
        Digit6 => KEY_0 + 6,
        Digit7 => KEY_0 + 7,
        Digit8 => KEY_0 + 8,
        Digit9 => KEY_0 + 9,
        Semicolon => KEY_SEMICOLON,
        Equal => KEY_EQUAL,
        KeyA => KEY_A,
        KeyB => KEY_A + 1,
        KeyC => KEY_A + 2,
        KeyD => KEY_A + 3,
        KeyE => KEY_A + 4,
        KeyF => KEY_A + 5,
        KeyG => KEY_A + 6,
        KeyH => KEY_A + 7,
        KeyI => KEY_A + 8,
        KeyJ => KEY_A + 9,
        KeyK => KEY_A + 10,
        KeyL => KEY_A + 11,
        KeyM => KEY_A + 12,
        KeyN => KEY_A + 13,
        KeyO => KEY_A + 14,
        KeyP => KEY_A + 15,
        KeyQ => KEY_A + 16,
        KeyR => KEY_A + 17,
        KeyS => KEY_A + 18,
        KeyT => KEY_A + 19,
        KeyU => KEY_A + 20,
        KeyV => KEY_A + 21,
        KeyW => KEY_A + 22,
        KeyX => KEY_A + 23,
        KeyY => KEY_A + 24,
        KeyZ => KEY_A + 25,
        BracketLeft => KEY_LEFT_BRACKET,
        Backslash => KEY_BACKSLASH,
        BracketRight => KEY_RIGHT_BRACKET,
        Backquote => KEY_GRAVE_ACCENT,
        IntlBackslash => KEY_WORLD_1,
        IntlRo | IntlYen => KEY_WORLD_2,
        Escape => KEY_ESCAPE,
        Enter => KEY_ENTER,
        Tab => KEY_TAB,
        Backspace => KEY_BACKSPACE,
        Insert => KEY_INSERT,
        Delete => KEY_DELETE,
        ArrowRight => KEY_RIGHT,
        ArrowLeft => KEY_LEFT,
        ArrowDown => KEY_DOWN,
        ArrowUp => KEY_UP,
        PageUp => KEY_PAGE_UP,
        PageDown => KEY_PAGE_DOWN,
        Home => KEY_HOME,
        End => KEY_END,
        CapsLock => KEY_CAPS_LOCK,
        ScrollLock => KEY_SCROLL_LOCK,
        NumLock => KEY_NUM_LOCK,
        PrintScreen => KEY_PRINT_SCREEN,
        Pause => KEY_PAUSE,
        F1 => KEY_F1,
        F2 => KEY_F1 + 1,
        F3 => KEY_F1 + 2,
        F4 => KEY_F1 + 3,
        F5 => KEY_F1 + 4,
        F6 => KEY_F1 + 5,
        F7 => KEY_F1 + 6,
        F8 => KEY_F1 + 7,
        F9 => KEY_F1 + 8,
        F10 => KEY_F1 + 9,
        F11 => KEY_F1 + 10,
        F12 => KEY_F1 + 11,
        F13 => KEY_F1 + 12,
        F14 => KEY_F1 + 13,
        F15 => KEY_F1 + 14,
        F16 => KEY_F1 + 15,
        F17 => KEY_F1 + 16,
        F18 => KEY_F1 + 17,
        F19 => KEY_F1 + 18,
        F20 => KEY_F1 + 19,
        F21 => KEY_F1 + 20,
        F22 => KEY_F1 + 21,
        F23 => KEY_F1 + 22,
        F24 => KEY_F1 + 23,
        F25 => KEY_F1 + 24,
        Numpad0 => KEY_KP_0,
        Numpad1 => KEY_KP_0 + 1,
        Numpad2 => KEY_KP_0 + 2,
        Numpad3 => KEY_KP_0 + 3,
        Numpad4 => KEY_KP_0 + 4,
        Numpad5 => KEY_KP_0 + 5,
        Numpad6 => KEY_KP_0 + 6,
        Numpad7 => KEY_KP_0 + 7,
        Numpad8 => KEY_KP_0 + 8,
        Numpad9 => KEY_KP_0 + 9,
        NumpadDecimal | NumpadComma => KEY_KP_DECIMAL,
        NumpadDivide => KEY_KP_DIVIDE,
        NumpadMultiply | NumpadStar => KEY_KP_MULTIPLY,
        NumpadSubtract => KEY_KP_SUBTRACT,
        NumpadAdd => KEY_KP_ADD,
        NumpadEnter => KEY_KP_ENTER,
        NumpadEqual => KEY_KP_EQUAL,
        ShiftLeft => KEY_LEFT_SHIFT,
        ControlLeft => KEY_LEFT_CONTROL,
        AltLeft => KEY_LEFT_ALT,
        SuperLeft => KEY_LEFT_SUPER,
        ShiftRight => KEY_RIGHT_SHIFT,
        ControlRight => KEY_RIGHT_CONTROL,
        AltRight => KEY_RIGHT_ALT,
        SuperRight => KEY_RIGHT_SUPER,
        ContextMenu => KEY_MENU,
        _ => KEY_NONE,
    }
}

struct Names {
    names: HashMap<i32, String>,
    by_name: HashMap<String, i32>,
    from_lwjgl2: HashMap<i32, i32>,
}

static NAMES: LazyLock<Names> = LazyLock::new(|| {
    let mut n = Names { names: HashMap::new(), by_name: HashMap::new(), from_lwjgl2: HashMap::new() };
    let mut key = |glfw: i32, lwjgl2: i32, name: &str| {
        n.names.insert(glfw, name.to_owned());
        n.by_name.insert(name.to_owned(), glfw);
        if lwjgl2 > 0 {
            n.from_lwjgl2.insert(lwjgl2, glfw);
        }
    };
    key(KEY_ESCAPE, 1, "ESCAPE");
    for (i, digit) in "1234567890".chars().enumerate() {
        let glfw = if i == 9 { KEY_0 } else { KEY_1 + i as i32 };
        key(glfw, 2 + i as i32, &digit.to_string());
    }
    // Letters by their LWJGL 2 codes, which follow the rows of a US keyboard.
    for (row, first) in [("QWERTYUIOP", 16), ("ASDFGHJKL", 30), ("ZXCVBNM", 44)] {
        for (i, c) in row.chars().enumerate() {
            key(KEY_A + (c as i32 - 'A' as i32), first + i as i32, &c.to_string());
        }
    }
    key(KEY_MINUS, 12, "MINUS");
    key(KEY_EQUAL, 13, "EQUALS");
    key(KEY_BACKSPACE, 14, "BACK");
    key(KEY_TAB, 15, "TAB");
    key(KEY_LEFT_BRACKET, 26, "LBRACKET");
    key(KEY_RIGHT_BRACKET, 27, "RBRACKET");
    key(KEY_ENTER, 28, "RETURN");
    key(KEY_LEFT_CONTROL, 29, "LCONTROL");
    key(KEY_SEMICOLON, 39, "SEMICOLON");
    key(KEY_APOSTROPHE, 40, "APOSTROPHE");
    key(KEY_GRAVE_ACCENT, 41, "GRAVE");
    key(KEY_LEFT_SHIFT, 42, "LSHIFT");
    key(KEY_BACKSLASH, 43, "BACKSLASH");
    key(KEY_COMMA, 51, "COMMA");
    key(KEY_PERIOD, 52, "PERIOD");
    key(KEY_SLASH, 53, "SLASH");
    key(KEY_RIGHT_SHIFT, 54, "RSHIFT");
    key(KEY_KP_MULTIPLY, 55, "MULTIPLY");
    key(KEY_LEFT_ALT, 56, "LMENU");
    key(KEY_SPACE, 57, "SPACE");
    key(KEY_CAPS_LOCK, 58, "CAPITAL");
    for i in 0..10 {
        key(KEY_F1 + i, 59 + i, &format!("F{}", i + 1));
    }
    key(KEY_NUM_LOCK, 69, "NUMLOCK");
    key(KEY_SCROLL_LOCK, 70, "SCROLL");
    for (i, code) in [82, 79, 80, 81, 75, 76, 77, 71, 72, 73].into_iter().enumerate() {
        key(KEY_KP_0 + i as i32, code, &format!("NUMPAD{i}"));
    }
    key(KEY_KP_SUBTRACT, 74, "SUBTRACT");
    key(KEY_KP_ADD, 78, "ADD");
    key(KEY_KP_DECIMAL, 83, "DECIMAL");
    key(KEY_F11, 87, "F11");
    key(KEY_F12, 88, "F12");
    key(KEY_F1 + 12, 100, "F13");
    key(KEY_F1 + 13, 101, "F14");
    key(KEY_F1 + 14, 102, "F15");
    for i in 15..25 {
        key(KEY_F1 + i, 0, &format!("F{}", i + 1));
    }
    key(KEY_KP_EQUAL, 141, "NUMPADEQUALS");
    key(KEY_KP_ENTER, 156, "NUMPADENTER");
    key(KEY_RIGHT_CONTROL, 157, "RCONTROL");
    key(KEY_KP_DIVIDE, 181, "DIVIDE");
    key(KEY_PRINT_SCREEN, 183, "SYSRQ");
    key(KEY_RIGHT_ALT, 184, "RMENU");
    key(KEY_PAUSE, 197, "PAUSE");
    key(KEY_HOME, 199, "HOME");
    key(KEY_UP, 200, "UP");
    key(KEY_PAGE_UP, 201, "PRIOR");
    key(KEY_LEFT, 203, "LEFT");
    key(KEY_RIGHT, 205, "RIGHT");
    key(KEY_END, 207, "END");
    key(KEY_DOWN, 208, "DOWN");
    key(KEY_PAGE_DOWN, 209, "NEXT");
    key(KEY_INSERT, 210, "INSERT");
    key(KEY_DELETE, 211, "DELETE");
    key(KEY_LEFT_SUPER, 219, "LMETA");
    key(KEY_RIGHT_SUPER, 220, "RMETA");
    key(KEY_MENU, 221, "APPS");
    key(KEY_WORLD_1, 0, "WORLD1");
    key(KEY_WORLD_2, 0, "WORLD2");
    n
});

/// A key's name for the controls screen and the harness, in the style b1.7.3 showed: "W", "LSHIFT", "F3".
pub fn key_name(key: i32) -> String {
    NAMES.names.get(&key).cloned().unwrap_or_else(|| format!("KEY{key}"))
}

/// The key with the given name (see [`key_name`]), case ignored; [`KEY_NONE`] if there is none.
pub fn key_index(name: &str) -> i32 {
    NAMES.by_name.get(&name.to_uppercase()).copied().unwrap_or(KEY_NONE)
}

/// The key for a code saved before PrimeCraft moved to LWJGL 3, when `options.txt` held LWJGL 2 codes;
/// [`KEY_NONE`] for a code LWJGL 2 never had.
pub fn from_lwjgl2(code: i32) -> i32 {
    NAMES.from_lwjgl2.get(&code).copied().unwrap_or(KEY_NONE)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn names_round_trip() {
        assert_eq!(key_name(KEY_A + 22), "W");
        assert_eq!(key_index("lshift"), KEY_LEFT_SHIFT);
        assert_eq!(key_name(KEY_F3), "F3");
        assert_eq!(from_lwjgl2(17), KEY_A + 22);
        assert_eq!(from_winit(KeyCode::KeyW), KEY_A + 22);
        assert_eq!(key_name(9999), "KEY9999");
    }
}
