//! `world.entity.animal`: the animals (pig, sheep, cow, chicken, wolf) and the squid.

pub mod animal;
pub mod chicken;
pub mod cow;
pub mod pig;
pub mod sheep;
pub mod squid;
pub mod wolf;

pub use chicken::Chicken;
pub use cow::Cow;
pub use pig::Pig;
pub use sheep::Sheep;
pub use squid::Squid;
pub use wolf::Wolf;
