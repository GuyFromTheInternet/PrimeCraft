//! `client.MouseHandler`: steers the camera with the mouse. It holds the cursor while playing and reads how far it
//! moved each frame; [`turn`] turns the player by it, as `GameRenderer.render` did.

use pc_core::mth::SmoothFloat;
use pc_platform::Mouse;
use pc_world::entity::EntityBase;

/// See the module docs.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct MouseHandler {
    /// Movement since the last poll in pixels, positive to the right.
    pub xd: f32,
    /// Movement since the last poll in pixels, positive upwards.
    pub yd: f32,
}

impl MouseHandler {
    /// `grab`: the window holds the cursor (the caller grabs it); what moved before does not count.
    pub fn grab(&mut self) {
        self.xd = 0.0;
        self.yd = 0.0;
    }

    /// `poll`: what the mouse moved since the last poll.
    pub fn poll(&mut self, mouse: &mut Mouse) {
        self.xd = mouse.get_dx();
        self.yd = -mouse.get_dy();
    }
}

/// The options the turning reads (`Options.sensitivity`, `invertYMouse`, `smoothCamera`). WP19's options fill them.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct TurnOptions {
    /// 0 to 1.
    pub sensitivity: f32,
    pub invert_y_mouse: bool,
    pub smooth_camera: bool,
}

impl Default for TurnOptions {
    fn default() -> Self {
        TurnOptions { sensitivity: 0.5, invert_y_mouse: false, smooth_camera: false }
    }
}

/// The smooth camera's easing, one per axis (`GameRenderer.smoothTurnX` and `smoothTurnY`).
#[derive(Clone, Debug, Default)]
pub struct SmoothTurn {
    pub x: SmoothFloat,
    pub y: SmoothFloat,
}

/// `GameRenderer.render`'s turning: the mouse's movement, scaled by the sensitivity cubed, turns the player.
pub fn turn(handler: &MouseHandler, options: &TurnOptions, smooth: &mut SmoothTurn, player: &mut EntityBase) {
    let ss = options.sensitivity * 0.6 + 0.2;
    let sens = ss * ss * ss * 8.0;
    let mut xo = handler.xd * sens;
    let mut yo = handler.yd * sens;
    let y_axis = if options.invert_y_mouse { -1.0 } else { 1.0 };
    if options.smooth_camera {
        xo = smooth.x.get_new_delta_value(xo, 0.05 * sens);
        yo = smooth.y.get_new_delta_value(yo, 0.05 * sens);
    }
    player.turn(xo, yo * y_axis);
}
