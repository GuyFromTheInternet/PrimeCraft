//! `FurnaceScreen`: the furnace's slots, its flame burning down and its arrow filling as it cooks (Java:
//! `net.minecraft.client.gui.inventory.FurnaceScreen`).
//!
//! The furnace's three values come from the client's stand-in for it, which the server's `ContainerSetData` keeps
//! up (`get_data`: 0 the cooking time, 1 the time the fuel burns on, 2 how long the fuel burns).

use super::abstract_container_screen::{self as acs, AbstractContainerScreen, ContainerScreenKind};
use crate::game::play::{self, Play};
use crate::gui::GuiGraphics;
use crate::gui::screen::Screen;

/// See the module docs.
#[derive(Debug, Default)]
pub struct FurnaceScreen {
    c: AbstractContainerScreen,
}

/// The furnace's values as `FurnaceTileEntity` keeps them.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct FurnaceProgress {
    /// `tickCount`: how long the item in it has cooked, to 200.
    pub tick_count: i32,
    /// `litTime`: how long the fuel burns on.
    pub lit_time: i32,
    /// `litDuration`: how long the fuel burns in all.
    pub lit_duration: i32,
}

impl FurnaceProgress {
    /// `isLit()`.
    pub fn is_lit(&self) -> bool {
        self.lit_time > 0
    }

    /// `getBurnProgress(max)`: the arrow, 0 to `max`.
    pub fn get_burn_progress(&self, max: i32) -> i32 {
        self.tick_count * max / 200
    }

    /// `getLitProgress(max)`: the flame, `max` when just lit. A duration of 0 counts as 200 (Java set the field).
    pub fn get_lit_progress(&self, max: i32) -> i32 {
        let duration = if self.lit_duration == 0 { 200 } else { self.lit_duration };
        self.lit_time * max / duration
    }
}

impl FurnaceScreen {
    /// The furnace's values now.
    pub fn progress(mc: &Play) -> FurnaceProgress {
        acs::with_container(mc, |c, level| FurnaceProgress {
            tick_count: c.get_data(level, 0),
            lit_time: c.get_data(level, 1),
            lit_duration: c.get_data(level, 2),
        })
        .unwrap_or_default()
    }
}

impl ContainerScreenKind for FurnaceScreen {
    fn container(&self) -> &AbstractContainerScreen {
        &self.c
    }

    fn container_mut(&mut self) -> &mut AbstractContainerScreen {
        &mut self.c
    }

    fn render_labels(&self, mc: &Play, g: &mut GuiGraphics<'_>) {
        g.draw(mc.i18n.get("container.furnace"), 60, 6, 4210752);
        g.draw(mc.i18n.get("container.inventory"), 8, self.c.image_height - 96 + 2, 4210752);
    }

    fn render_bg(&mut self, mc: &mut Play, g: &mut GuiGraphics<'_>, _a: f32) {
        g.color(1.0, 1.0, 1.0, 1.0);
        let (xo, yo) = (self.c.get_left_pos(), self.c.get_top_pos());
        let (w, h) = (self.c.image_width, self.c.image_height);
        let gc = self.c.base.gc;
        gc.blit_image(g, "/textures/gui/container/furnace.png", w, h, 0, 0, xo, yo, w, h);
        let furnace = Self::progress(mc);
        if furnace.is_lit() {
            // The flame burns down: only its lower p + 2 rows are drawn.
            let p = furnace.get_lit_progress(12);
            gc.blit_sprite_part(
                g,
                "container/furnace/lit_progress",
                14,
                14,
                0,
                12 - p,
                xo + 56,
                yo + 36 + 12 - p,
                14,
                p + 2,
            );
        }
        let p = furnace.get_burn_progress(24);
        gc.blit_sprite_part(g, "container/furnace/burn_progress", 24, 16, 0, 0, xo + 79, yo + 34, p + 1, 16);
    }
}

impl Screen for FurnaceScreen {
    crate::container_screen!(play::Screen::Furnace);
}
