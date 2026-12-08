//! `ProgressRenderer`: the screen between levels: a title, a status line and a bar over the dirt (Java:
//! `net.minecraft.client.ProgressRenderer`).
//!
//! Java drew it at once, from inside the job, and showed the frame itself (`window.update()`), at most every 20 ms.
//! Here a job reports to it ([`ProgressListener`]) and the client draws it in its frame while it is
//! [`ProgressRenderer::active`] and there is neither a level nor a screen. b1.7.3's check that the game was still
//! running (`StopGameException`) is the job's own affair.

use super::gui_graphics::GuiGraphics;
use super::screen_size_calculator::ScreenSizeCalculator;
use pc_world::progress::ProgressListener;

/// See the module docs.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct ProgressRenderer {
    status: String,
    title: String,
    /// `noAbort`.
    no_abort: bool,
    /// The bar, 0 to 100, or -1 for none.
    progress: i32,
    /// A job has reported and not finished: the client draws it.
    pub active: bool,
}

impl ProgressRenderer {
    /// `progressStart(title)`.
    pub fn progress_start(&mut self, title: &str) {
        self.no_abort = false;
        self.start(title);
    }

    /// `_progressStart(title)`.
    fn start(&mut self, title: &str) {
        self.title = title.to_string();
        self.active = true;
    }

    /// The job is over.
    pub fn progress_end(&mut self) {
        self.active = false;
    }

    /// The title, the status and the bar.
    pub fn state(&self) -> (&str, &str, i32) {
        (&self.title, &self.status, self.progress)
    }

    /// `progressStagePercentage`'s drawing: the dirt, the bar while there is one, and the two lines.
    pub fn render(&self, g: &mut GuiGraphics<'_>, gui_scale: i32, width: i32, height: i32) {
        let ssc = ScreenSizeCalculator::new(gui_scale, width, height);
        let (screen_width, screen_height) = (ssc.get_width(), ssc.get_height());
        let (w, h) = (screen_width as f64, screen_height as f64);
        g.textured_quad("/gui/background.png", [0.0, 0.0, w, h], 0.0, [0.0, 0.0, w / 32.0, h / 32.0], 4210752, 255);
        let i = self.progress;
        if i >= 0 {
            let (bw, bh) = (100, 2);
            let x = screen_width / 2 - bw / 2;
            let y = screen_height / 2 + 16;
            g.fill(x, y, x + bw, y + bh, 0xFF808080u32 as i32);
            g.fill(x, y, x + i, y + bh, 0xFF80FF80u32 as i32);
        }
        let font = g.font;
        g.draw_shadow(&self.title, (screen_width - font.width(&self.title)) / 2, screen_height / 2 - 4 - 16, 16777215);
        g.draw_shadow(&self.status, (screen_width - font.width(&self.status)) / 2, screen_height / 2 - 4 + 8, 16777215);
    }
}

impl ProgressListener for ProgressRenderer {
    /// `progressStartNoAbort(string)`: b1.7.3 kept the old title here, not the one it was given.
    fn progress_start_no_abort(&mut self, _title: &str) {
        self.no_abort = true;
        let title = self.title.clone();
        self.start(&title);
    }

    /// `progressStage(status)`: a new status, and the bar gone.
    fn progress_stage(&mut self, status: &str) {
        self.status = status.to_string();
        self.progress_stage_percentage(-1);
    }

    fn progress_stage_percentage(&mut self, percent: i32) {
        self.progress = percent;
        self.active = true;
    }
}
