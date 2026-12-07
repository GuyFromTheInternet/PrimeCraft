//! What long jobs report their progress to: saving, converting a world, making one (Java: `util.ProgressListener`).
//!
//! The screen that shows it is the client's; the jobs are the server's and storage's. Ported early by WP10, whose
//! world conversion reports to it (WP11 owns the row).

/// `ProgressListener`.
pub trait ProgressListener {
    /// `progressStartNoAbort`: a job starts, with its title.
    fn progress_start_no_abort(&mut self, title: &str);

    /// `progressStage`: the job moves to a stage, with its status line.
    fn progress_stage(&mut self, status: &str);

    /// `progressStagePercentage`: how far the stage has gone, 0 to 100.
    fn progress_stage_percentage(&mut self, percent: i32);
}

/// A listener that ignores everything, for jobs nobody watches.
#[derive(Clone, Copy, Debug, Default)]
pub struct NoProgress;

impl ProgressListener for NoProgress {
    fn progress_start_no_abort(&mut self, _title: &str) {}

    fn progress_stage(&mut self, _status: &str) {}

    fn progress_stage_percentage(&mut self, _percent: i32) {}
}
