//! `world.entity.player.BedSleepingResult`: why a player could or could not lie down in a bed.

/// See the module docs.
#[derive(Copy, Clone, Debug, PartialEq, Eq)]
pub enum BedSleepingResult {
    Ok,
    NotPossibleHere,
    NotPossibleNow,
    TooFarAway,
    OtherProblem,
}
