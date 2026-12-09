//! `pc-harness`: the test harness (Java: `net.minecraft.client.harness`): the game run by scripts and a local socket,
//! with or without a window, with commands that build, spawn, move the camera, check and take pictures.
//!
//! The harness steps the client and the integrated server together on the game thread ([`stepped_server`]), so the
//! Java suites (`tools/harness/suites/*.txt`) run unchanged and exact runs hash the same worlds as the Java game.

pub mod args;
pub mod assert_commands;
pub mod bench_commands;
pub mod block_commands;
pub mod camera_commands;
pub mod capture_commands;
pub mod command_registry;
pub mod entity_commands;
pub mod gui_commands;
pub mod harness_camera;
pub mod harness_client;
pub mod harness_command;
pub mod harness_config;
pub mod harness_exception;
pub mod harness_main;
pub mod harness_server;
pub mod images;
pub mod meta_commands;
pub mod particle_commands;
pub mod player_commands;
pub mod registries;
pub mod reply;
pub mod script_pending;
pub mod script_runner;
pub mod self_test_commands;
pub mod sky_commands;
pub mod stepped_server;
pub mod test_harness;
pub mod tick_bench_commands;
pub mod world_commands;

pub use reply::Reply;
pub use test_harness::TestHarness;

/// Registers every command, in the order and groups `help` lists them.
pub fn register_all(r: &mut command_registry::CommandRegistry) {
    meta_commands::register(r);
    world_commands::register(r);
    block_commands::register(r);
    entity_commands::register(r);
    player_commands::register(r);
    camera_commands::register(r);
    sky_commands::register(r);
    particle_commands::register(r);
    gui_commands::register(r);
    capture_commands::register(r);
    assert_commands::register(r);
    bench_commands::register(r);
    tick_bench_commands::register(r);
    self_test_commands::register(r);
}

/// Java's `String.format(Locale.ROOT, "%.<decimals>f", v)`: the shortest digits rounded half up.
pub fn fmt_fixed(v: f64, decimals: usize) -> String {
    pc_client::options::options::format_fixed(v, decimals)
}

/// `%.2f`.
pub fn fmt2(v: f64) -> String {
    fmt_fixed(v, 2)
}
