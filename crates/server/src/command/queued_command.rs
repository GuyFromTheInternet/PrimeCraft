//! A command waiting for the end of the tick (Java: `net.minecraft.server.QueuedCommand`).

use super::CommandIssuer;

/// See the module docs.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct QueuedCommand {
    pub command: String,
    pub issuer: CommandIssuer,
}

impl QueuedCommand {
    pub fn new(command: impl Into<String>, issuer: CommandIssuer) -> Self {
        QueuedCommand { command: command.into(), issuer }
    }
}
