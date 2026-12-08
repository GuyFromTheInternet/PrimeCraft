//! `client.player.Input`: what moves the local player this tick, and where it comes from.

/// The input of one tick: strafing (`xa`, left positive), walking (`ya`, forward positive), jumping and sneaking.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Input {
    pub xa: f32,
    pub ya: f32,
    pub was_jumping: bool,
    pub jumping: bool,
    pub sneaking: bool,
}

/// Where a player's [`Input`] comes from. Java's `Input` was both the values and a source that never changes them;
/// [`KeyboardInput`](super::KeyboardInput) is the keyboard's.
pub trait InputSource: Send + Sync {
    fn input(&self) -> &Input;

    fn input_mut(&mut self) -> &mut Input;

    /// `tick(player)`: works out this tick's input.
    fn tick(&mut self) {}

    /// `releaseAllKeys`.
    fn release_all_keys(&mut self) {}

    /// `setKey(key, down)`.
    fn set_key(&mut self, key: i32, down: bool) {
        let _ = (key, down);
    }
}

impl InputSource for Input {
    fn input(&self) -> &Input {
        self
    }

    fn input_mut(&mut self) -> &mut Input {
        self
    }
}
