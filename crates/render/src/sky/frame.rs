//! The sky's part of a frame, now [`crate::game_renderer`]'s (`GameRenderer`): these names stay for the sky's and the
//! terrain's tests and scenes, which draw from a camera standing still ([`SkyFrame::begin`], [`SkyFrame::finish`]).

pub use crate::game_renderer::{CameraMedium, GameRenderer as SkyFrame, SkyView, terrain_reach};
