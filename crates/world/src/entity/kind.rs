//! Which class an entity is: [`EntityKind`] stands for Java's `getClass()` and [`EntityClass`] for the class literals
//! that `instanceof`, `getEntitiesOfClass` and `countInstanceOf` test against.

/// An entity's concrete class. Player classes outside pc-world (the local player, the server's player) all report
/// [`EntityKind::Player`]: the game never told them apart by class.
#[derive(Copy, Clone, Debug, PartialEq, Eq, Hash)]
pub enum EntityKind {
    Item,
    Painting,
    Arrow,
    Snowball,
    ThrownEgg,
    Fireball,
    FishingHook,
    PrimedTnt,
    FallingBlock,
    Minecart,
    Boat,
    Lightning,
    /// `Mob` itself, which b1.7.3 can make ("Mob", 48).
    Mob,
    /// `Monster` itself, which b1.7.3 can make ("Monster", 49).
    Monster,
    Creeper,
    Skeleton,
    Spider,
    Giant,
    Zombie,
    PigZombie,
    Slime,
    Ghast,
    Pig,
    Sheep,
    Cow,
    Chicken,
    Wolf,
    Squid,
    Player,
    /// Anything else: test stand-ins.
    Other,
}

impl EntityKind {
    /// `instanceof Mob`.
    pub const fn is_mob(self) -> bool {
        self.is_pathfinder_mob()
            || matches!(self, EntityKind::Mob | EntityKind::Slime | EntityKind::Ghast | EntityKind::Player)
    }

    /// `instanceof PathfinderMob`: the monsters, the animals and the squid.
    pub const fn is_pathfinder_mob(self) -> bool {
        self.is_monster() || self.is_animal() || self.is_water_animal()
    }

    /// `instanceof Monster`.
    pub const fn is_monster(self) -> bool {
        matches!(
            self,
            EntityKind::Monster
                | EntityKind::Creeper
                | EntityKind::Skeleton
                | EntityKind::Spider
                | EntityKind::Giant
                | EntityKind::Zombie
                | EntityKind::PigZombie
        )
    }

    /// `instanceof Enemy`: the monsters, the slime and the ghast.
    pub const fn is_enemy(self) -> bool {
        self.is_monster() || matches!(self, EntityKind::Slime | EntityKind::Ghast)
    }

    /// `instanceof Animal`.
    pub const fn is_animal(self) -> bool {
        matches!(self, EntityKind::Pig | EntityKind::Sheep | EntityKind::Cow | EntityKind::Chicken | EntityKind::Wolf)
    }

    /// `instanceof WaterAnimal`.
    pub const fn is_water_animal(self) -> bool {
        matches!(self, EntityKind::Squid)
    }

    /// `instanceof FlyingMob`.
    pub const fn is_flying_mob(self) -> bool {
        matches!(self, EntityKind::Ghast)
    }

    /// `instanceof Player`.
    pub const fn is_player(self) -> bool {
        matches!(self, EntityKind::Player)
    }
}

/// A class an entity can be tested against: an abstract base, or a concrete class.
#[derive(Copy, Clone, Debug, PartialEq, Eq, Hash)]
pub enum EntityClass {
    /// `Entity.class`.
    Entity,
    Mob,
    PathfinderMob,
    /// `Monster.class`: `Monster` and its subclasses.
    Monster,
    Enemy,
    Animal,
    WaterAnimal,
    FlyingMob,
    Player,
    /// One concrete class, such as `Wolf.class`.
    Kind(EntityKind),
}

impl EntityClass {
    /// `isAssignableFrom(kind's class)`.
    pub const fn matches(self, kind: EntityKind) -> bool {
        match self {
            EntityClass::Entity => true,
            EntityClass::Mob => kind.is_mob(),
            EntityClass::PathfinderMob => kind.is_pathfinder_mob(),
            EntityClass::Monster => kind.is_monster(),
            EntityClass::Enemy => kind.is_enemy(),
            EntityClass::Animal => kind.is_animal(),
            EntityClass::WaterAnimal => kind.is_water_animal(),
            EntityClass::FlyingMob => kind.is_flying_mob(),
            EntityClass::Player => kind.is_player(),
            EntityClass::Kind(k) => k as u8 == kind as u8,
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_class_tree_is_b173s() {
        assert!(EntityKind::PigZombie.is_monster() && EntityKind::PigZombie.is_enemy());
        assert!(
            EntityKind::Slime.is_enemy() && !EntityKind::Slime.is_monster() && !EntityKind::Slime.is_pathfinder_mob()
        );
        assert!(
            EntityKind::Ghast.is_mob() && EntityKind::Ghast.is_flying_mob() && !EntityKind::Ghast.is_pathfinder_mob()
        );
        assert!(EntityKind::Wolf.is_animal() && !EntityKind::Squid.is_animal() && EntityKind::Squid.is_water_animal());
        assert!(EntityKind::Player.is_mob() && !EntityKind::Player.is_pathfinder_mob());
        assert!(!EntityKind::Boat.is_mob());
        assert!(EntityClass::Kind(EntityKind::Wolf).matches(EntityKind::Wolf));
        assert!(!EntityClass::Kind(EntityKind::Wolf).matches(EntityKind::Pig));
    }
}
