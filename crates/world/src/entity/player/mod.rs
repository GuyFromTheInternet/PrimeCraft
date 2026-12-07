//! The player (Java: `net.minecraft.world.entity.player`): what the local player and the server's players share.

pub mod bed_sleeping_result;
pub mod inventory;
pub mod player;

pub use bed_sleeping_result::BedSleepingResult;
pub use inventory::Inventory;
pub use player::{Player, PlayerBase, PlayerStat};
