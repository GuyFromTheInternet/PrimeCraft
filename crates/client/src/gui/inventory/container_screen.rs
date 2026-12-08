//! `ContainerScreen`: a chest's slots over the player's inventory, as many rows as the chest has (Java:
//! `net.minecraft.client.gui.inventory.ContainerScreen`).

use super::abstract_container_screen::{self as acs, AbstractContainerScreen, ContainerScreenKind};
use crate::game::play::{self, Play};
use crate::gui::GuiGraphics;
use crate::gui::screen::Screen;

/// See the module docs.
#[derive(Debug, Default)]
pub struct ContainerScreen {
    c: AbstractContainerScreen,
    /// `containerRows`: the chest's size over 9.
    container_rows: i32,
}

impl ContainerScreen {
    /// The rows and the picture's height for a chest of `size` slots (`new ContainerScreen(inventory, container)`).
    fn lay_out(&mut self, size: i32) {
        let default_height = 222;
        let no_row_height = default_height - 108;
        self.container_rows = size / 9;
        self.c.image_height = no_row_height + self.container_rows * 18;
    }
}

impl ContainerScreenKind for ContainerScreen {
    fn container(&self) -> &AbstractContainerScreen {
        &self.c
    }

    fn container_mut(&mut self) -> &mut AbstractContainerScreen {
        &mut self.c
    }

    fn render_labels(&self, mc: &Play, g: &mut GuiGraphics<'_>) {
        let name = acs::with_container(mc, |c, level| c.get_name(level)).unwrap_or_default();
        g.draw(mc.i18n.container_name(&name), 8, 6, 4210752);
        g.draw(mc.i18n.container_name("Inventory"), 8, self.c.image_height - 96 + 2, 4210752);
    }

    fn render_bg(&mut self, _mc: &mut Play, g: &mut GuiGraphics<'_>, _a: f32) {
        g.bind_texture("/gui/container.png");
        g.color(1.0, 1.0, 1.0, 1.0);
        let (xo, yo) = (self.c.get_left_pos(), self.c.get_top_pos());
        let rows = self.container_rows;
        self.c.base.gc.blit(g, xo, yo, 0, 0, self.c.image_width, rows * 18 + 17);
        self.c.base.gc.blit(g, xo, yo + rows * 18 + 17, 0, 126, self.c.image_width, 96);
    }
}

impl Screen for ContainerScreen {
    crate::container_screen!(play::Screen::Container);

    fn init(&mut self, mc: &mut Play) {
        // The constructor's: the chest's size from the client's stand-in for it.
        let size = acs::with_container(mc, |c, level| c.get_container_size(level)).unwrap_or(27);
        self.lay_out(size);
    }
}
