//! `world.entity.monster`: the monsters, the slime and the ghast. Java's `Enemy` marker is
//! [`crate::entity::EntityKind::is_enemy`].

pub mod creeper;
pub mod ghast;
pub mod giant;
pub mod monster;
pub mod pig_zombie;
pub mod skeleton;
pub mod slime;
pub mod spider;
pub mod zombie;

pub use creeper::Creeper;
pub use ghast::Ghast;
pub use giant::Giant;
pub use monster::{Monster, MonsterBase, PlainMonster};
pub use pig_zombie::PigZombie;
pub use skeleton::Skeleton;
pub use slime::Slime;
pub use spider::Spider;
pub use zombie::Zombie;
