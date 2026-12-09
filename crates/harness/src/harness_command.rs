//! One harness command, and the unfinished part of one that waits (Java: `HarnessCommand`).

use crate::args::Args;
use crate::harness_exception::HResult;
use crate::reply::Reply;
use crate::test_harness::TestHarness;

/// The unfinished part of a command that has to wait for ticks, frames or the renderer.
pub trait Pending {
    /// Called on the game thread after each drawn frame. Returns true when the command is complete.
    fn poll(&mut self, h: &mut TestHarness, out: &mut Reply) -> HResult<bool>;

    /// Whether the game should draw as fast as it can while this waits, rather than at the idle frame rate.
    fn busy(&self) -> bool {
        false
    }
}

/// A closure is a pending command that is not busy.
impl<F> Pending for F
where
    F: FnMut(&mut TestHarness, &mut Reply) -> HResult<bool>,
{
    fn poll(&mut self, h: &mut TestHarness, out: &mut Reply) -> HResult<bool> {
        self(h, out)
    }
}

/// A closure that waits busily: the game draws as fast as it can meanwhile.
pub struct Busy<F>(pub F);

impl<F> Pending for Busy<F>
where
    F: FnMut(&mut TestHarness, &mut Reply) -> HResult<bool>,
{
    fn poll(&mut self, h: &mut TestHarness, out: &mut Reply) -> HResult<bool> {
        (self.0)(h, out)
    }

    fn busy(&self) -> bool {
        true
    }
}

/// What running a command gives: `None` when it is complete, or the part that waits, which the harness polls after
/// each later frame until it reports completion; no other command runs in between.
pub type CommandResult = HResult<Option<Box<dyn Pending>>>;

/// One harness command. Runs on the game thread between frames.
pub type HarnessCommand = fn(&mut TestHarness, &mut Args, &mut Reply) -> CommandResult;

/// A command that is complete.
pub fn done() -> CommandResult {
    Ok(None)
}

/// A command that waits.
pub fn pending(p: impl Pending + 'static) -> CommandResult {
    Ok(Some(Box::new(p)))
}
