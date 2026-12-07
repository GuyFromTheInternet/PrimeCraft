//! `client.player.KeyboardInput`: the input from the six movement keys the options bind.

use super::input::{Input, InputSource};
use pc_platform::keys;

/// The keys `KeyboardInput` reads: `Options.keyUp`, `keyDown`, `keyLeft`, `keyRight`, `keyJump` and `keySneak`, as
/// GLFW key codes. WP19's options set them.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct MovementKeys {
    pub up: i32,
    pub down: i32,
    pub left: i32,
    pub right: i32,
    pub jump: i32,
    pub sneak: i32,
}

impl Default for MovementKeys {
    /// The options' defaults: W, S, A, D, space and left shift.
    fn default() -> Self {
        MovementKeys {
            up: keys::KEY_A + 22,
            down: keys::KEY_A + 18,
            left: keys::KEY_A,
            right: keys::KEY_A + 3,
            jump: keys::KEY_SPACE,
            sneak: keys::KEY_LEFT_SHIFT,
        }
    }
}

/// See the module docs.
#[derive(Clone, Debug, Default)]
pub struct KeyboardInput {
    input: Input,
    /// Up, down, left, right, jump, sneak; Java kept ten.
    keys: [bool; 10],
    pub bindings: MovementKeys,
}

impl KeyboardInput {
    pub fn new(bindings: MovementKeys) -> Self {
        KeyboardInput { input: Input::default(), keys: [false; 10], bindings }
    }
}

impl InputSource for KeyboardInput {
    fn input(&self) -> &Input {
        &self.input
    }

    fn input_mut(&mut self) -> &mut Input {
        &mut self.input
    }

    /// A key bound twice takes the last binding's place, as Java's chain of `if`s did.
    fn set_key(&mut self, key: i32, down: bool) {
        let b = &self.bindings;
        let mut id = -1;
        if key == b.up {
            id = 0;
        }
        if key == b.down {
            id = 1;
        }
        if key == b.left {
            id = 2;
        }
        if key == b.right {
            id = 3;
        }
        if key == b.jump {
            id = 4;
        }
        if key == b.sneak {
            id = 5;
        }
        if id >= 0 {
            self.keys[id as usize] = down;
        }
    }

    fn release_all_keys(&mut self) {
        self.keys = [false; 10];
    }

    /// Sneaking slows both ways to 0.3, through a double as Java's `(float)(xa * 0.3)` did.
    fn tick(&mut self) {
        let i = &mut self.input;
        i.xa = 0.0;
        i.ya = 0.0;
        if self.keys[0] {
            i.ya += 1.0;
        }
        if self.keys[1] {
            i.ya -= 1.0;
        }
        if self.keys[2] {
            i.xa += 1.0;
        }
        if self.keys[3] {
            i.xa -= 1.0;
        }
        i.jumping = self.keys[4];
        i.sneaking = self.keys[5];
        if i.sneaking {
            i.xa = (i.xa as f64 * 0.3) as f32;
            i.ya = (i.ya as f64 * 0.3) as f32;
        }
    }
}
