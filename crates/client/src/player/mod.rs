//! The client's players (`client.player`, and `MultiplayerLocalPlayer` from `client.multiplayer`): the one at the
//! keyboard, and the others the server shows.

pub mod input;
pub mod keyboard_input;
pub mod local_player;
pub mod remote_player;

pub use input::{Input, InputSource};
pub use keyboard_input::{KeyboardInput, MovementKeys};
pub use local_player::{LocalPlayer, PlayerEvent};
pub use remote_player::RemotePlayer;
