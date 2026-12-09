//! `pc-harness`: the test harness (Java: `net.minecraft.client.harness`): the game run by scripts and a local socket,
//! with or without a window, with commands that build, spawn, move the camera, check and take pictures.
//!
//! The harness steps the client and the integrated server together on the game thread ([`stepped_server`]), so the
//! Java suites (`tools/harness/suites/*.txt`) run unchanged and exact runs hash the same worlds as the Java game.

pub mod args;
pub mod command_registry;
pub mod gui_commands;
pub mod harness_client;
pub mod harness_command;
pub mod harness_config;
pub mod harness_exception;
pub mod harness_main;
pub mod harness_server;
pub mod meta_commands;
pub mod registries;
pub mod reply;
pub mod script_pending;
pub mod script_runner;
pub mod stepped_server;
pub mod test_harness;

pub use reply::Reply;
pub use test_harness::TestHarness;

/// Registers every command, in the order and groups `help` lists them.
pub fn register_all(r: &mut command_registry::CommandRegistry) {
    meta_commands::register(r);
}
