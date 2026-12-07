//! The weather's drawing side (Java: `client.renderer.Wind`, `SnowFall` and `GameRenderer.renderWeather`): the wind in
//! the open, the falling snow flake by flake, and the rain's streaks. What the rain makes on the ground (splashes,
//! its sound) is the client's (`pc_client::weather`).

pub mod snow_fall;
pub mod weather_renderer;
pub mod wind;
