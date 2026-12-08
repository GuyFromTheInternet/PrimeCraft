//! `TrapScreen`: the dispenser's 3 x 3 slots over the player's inventory (Java:
//! `net.minecraft.client.gui.inventory.TrapScreen`).

use super::abstract_container_screen::{AbstractContainerScreen, ContainerScreenKind};
use crate::game::play::{self, Play};
use crate::gui::GuiGraphics;
use crate::gui::screen::Screen;

/// See the module docs.
#[derive(Debug, Default)]
pub struct TrapScreen {
    c: AbstractContainerScreen,
}

impl ContainerScreenKind for TrapScreen {
    fn container(&self) -> &AbstractContainerScreen {
        &self.c
    }

    fn container_mut(&mut self) -> &mut AbstractContainerScreen {
        &mut self.c
    }

    fn render_labels(&self, mc: &Play, g: &mut GuiGraphics<'_>) {
        g.draw(mc.i18n.get("container.dispenser"), 60, 6, 4210752);
        g.draw(mc.i18n.get("container.inventory"), 8, self.c.image_height - 96 + 2, 4210752);
    }

    fn render_bg(&mut self, _mc: &mut Play, g: &mut GuiGraphics<'_>, _a: f32) {
        g.bind_texture("/gui/trap.png");
        g.color(1.0, 1.0, 1.0, 1.0);
        let (xo, yo) = (self.c.get_left_pos(), self.c.get_top_pos());
        self.c.base.gc.blit(g, xo, yo, 0, 0, self.c.image_width, self.c.image_height);
    }
}

impl Screen for TrapScreen {
    crate::container_screen!(play::Screen::Trap);
}
