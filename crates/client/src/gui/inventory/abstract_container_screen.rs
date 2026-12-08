//! `AbstractContainerScreen`: a menu's picture with its slots, the stack under the mouse, the name of the item
//! hovered, and clicks on the slots (Java: `net.minecraft.client.gui.inventory.AbstractContainerScreen`).
//!
//! The menu is the player's: the open container's (`container_menu`), or the inventory's while none is open. Clicks
//! go through the game mode ([`Play::click_slot`]), which tells the server. Each kind of container screen is a
//! [`ContainerScreenKind`], which draws its picture and its labels; the rest is here.

use super::super::gui_graphics::GuiGraphics;
use super::super::screen::{self, ScreenBase};
use crate::game::play::Play;
use crate::player::LocalPlayer;
use pc_platform::keys;
use pc_world::entity::Entity;
use pc_world::inventory::abstract_container_menu::AbstractContainerMenu;
use pc_world::inventory::slot::Slot;
use pc_world::level::Level;

/// What every container screen has (Java: `AbstractContainerScreen`'s fields).
#[derive(Debug)]
pub struct AbstractContainerScreen {
    pub base: ScreenBase,
    /// `imageWidth`, `imageHeight`: the picture's size; slots are placed from its top left.
    pub image_width: i32,
    pub image_height: i32,
}

impl Default for AbstractContainerScreen {
    fn default() -> Self {
        AbstractContainerScreen { base: ScreenBase::default(), image_width: 176, image_height: 166 }
    }
}

/// A kind of container screen: its picture and its labels (Java's subclasses' `renderBg` and `renderLabels`).
pub trait ContainerScreenKind {
    fn container(&self) -> &AbstractContainerScreen;
    fn container_mut(&mut self) -> &mut AbstractContainerScreen;
    /// `renderBg(a)`: the picture, in GUI pixels.
    fn render_bg(&mut self, mc: &mut Play, g: &mut GuiGraphics<'_>, a: f32);
    /// `renderLabels()`: the titles, from the picture's top left.
    fn render_labels(&self, _mc: &Play, _g: &mut GuiGraphics<'_>) {}
    /// What a screen does after its `render`, with the mouse there (the inventory's player looks at it).
    fn rendered(&mut self, _xm: i32, _ym: i32) {}
}

impl AbstractContainerScreen {
    /// `getLeftPos()`: the picture's left edge; slots are placed from it.
    pub fn get_left_pos(&self) -> i32 {
        (self.base.width - self.image_width) / 2
    }

    /// `getTopPos()`: the picture's top edge.
    pub fn get_top_pos(&self) -> i32 {
        (self.base.height - self.image_height) / 2
    }

    /// `isHovering(slot, xm, ym)`: whether the mouse is on the slot or the pixel round it.
    pub fn is_hovering(&self, slot: &Slot, xm: i32, ym: i32) -> bool {
        let xm = xm - self.get_left_pos();
        let ym = ym - self.get_top_pos();
        xm >= slot.x - 1 && xm < slot.x + 16 + 1 && ym >= slot.y - 1 && ym < slot.y + 16 + 1
    }

    /// `findSlot(x, y)`: the first of the menu's slots under (x, y), by its index in the menu.
    pub fn find_slot(&self, menu: &AbstractContainerMenu, x: i32, y: i32) -> Option<i32> {
        menu.slots.iter().find(|s| self.is_hovering(s, x, y)).map(|s| s.index)
    }

    /// The slot a click at (x, y) means, as `mouseClicked` worked it out: a slot's index, -999 outside the picture,
    /// or -1 for nothing.
    pub fn clicked_slot(&self, menu: &AbstractContainerMenu, x: i32, y: i32) -> i32 {
        let (xo, yo) = (self.get_left_pos(), self.get_top_pos());
        let clicked_outside = x < xo || y < yo || x >= xo + self.image_width || y >= yo + self.image_height;
        let mut slot_num = self.find_slot(menu, x, y).unwrap_or(-1);
        if clicked_outside {
            slot_num = -999;
        }
        slot_num
    }
}

/// The menu the screen shows: the open container's, or the inventory's while none is open.
pub fn open_menu(p: &LocalPlayer) -> Option<&AbstractContainerMenu> {
    p.container_menu.as_deref().or(p.inventory_menu.as_deref())
}

/// `AbstractContainerScreen.render`: the dark veil, the picture, each slot (the one under the mouse lit), the stack
/// the mouse carries, the labels, and the hovered item's name.
pub fn container_render<S: ContainerScreenKind + ?Sized>(
    s: &mut S,
    mc: &mut Play,
    g: &mut GuiGraphics<'_>,
    xm: i32,
    ym: i32,
    a: f32,
) {
    screen::render_background(&s.container().base, mc, g, 0);
    let c = s.container();
    let (xo, yo) = (c.get_left_pos(), c.get_top_pos());
    s.render_bg(mc, g, a);
    g.push_matrix();
    g.rotate(120.0, 1.0, 0.0, 0.0);
    g.lighting_on();
    g.pop_matrix();
    g.push_matrix();
    g.translate(xo as f32, yo as f32, 0.0);
    g.color(1.0, 1.0, 1.0, 1.0);
    let c = s.container();
    let mut hovered_item = None;
    let mut carried = None;
    if let (Some(cl), Some(p)) = (&mc.level, mc.player_ref())
        && let Some(menu) = open_menu(p)
    {
        let mut hovered = None;
        for (i, slot) in menu.slots.iter().enumerate() {
            render_slot(c, g, slot, menu.slot_get(i as i32, p, &cl.level));
            if c.is_hovering(slot, xm, ym) {
                hovered = Some(i);
                g.disable_lighting();
                g.disable_depth_test();
                let (x0, y0) = (slot.x, slot.y);
                c.base.gc.fill_gradient(g, x0, y0, x0 + 16, y0 + 16, -2130706433, -2130706433);
                g.enable_lighting();
                g.enable_depth_test();
            }
        }
        carried = p.inventory.carried.clone();
        if let Some(i) = hovered {
            hovered_item = menu.slot_get(i as i32, p, &cl.level).cloned();
        }
    }
    if let Some(carried) = &carried {
        g.translate(0.0, 0.0, 32.0);
        g.render_gui_item(Some(carried), xm - xo - 8, ym - yo - 8);
        g.render_gui_item_decorations(Some(carried), xm - xo - 8, ym - yo - 8);
    }
    g.lighting_off();
    g.disable_lighting();
    g.disable_depth_test();
    s.render_labels(mc, g);
    if carried.is_none()
        && let Some(item) = hovered_item
    {
        let id = item.get_description_id().unwrap_or_default();
        let name = super::super::chat_screen::java_trim(mc.i18n.get_element_name(&id));
        if !name.is_empty() {
            let x = xm - xo + 12;
            let y = ym - yo - 12;
            let w = g.font.width(&name);
            let c = s.container();
            c.base.gc.fill_gradient(g, x - 3, y - 3, x + w + 3, y + 8 + 3, -1073741824, -1073741824);
            g.draw_shadow(&name, x, y, -1);
        }
    }
    g.pop_matrix();
    screen::screen_render(&mut s.container_mut().base, mc, g, xm, ym);
    g.enable_lighting();
    g.enable_depth_test();
}

/// `renderSlot(slot)`: the stack in it, or the empty slot's icon (none in b1.7.3).
fn render_slot(
    c: &AbstractContainerScreen,
    g: &mut GuiGraphics<'_>,
    slot: &Slot,
    item: Option<&pc_world::item::ItemStack>,
) {
    let (x, y) = (slot.x, slot.y);
    if item.is_none()
        && let Some(icon) = slot.get_no_item_icon()
    {
        g.disable_lighting();
        c.base.gc.blit_icon(g, x, y, icon, 16, 16);
        g.enable_lighting();
        return;
    }
    g.render_gui_item(item, x, y);
    g.render_gui_item_decorations(item, x, y);
}

/// `AbstractContainerScreen.mouseClicked`: the buttons, then with the left or right button a slot, or outside the
/// picture to throw the carried stack; Shift moves a stack across.
pub fn container_mouse_clicked<S: ContainerScreenKind + ?Sized>(
    s: &mut S,
    mc: &mut Play,
    x: i32,
    y: i32,
    button_num: i32,
) -> Vec<usize> {
    let clicked = screen::screen_mouse_clicked(&mut s.container_mut().base, mc, x, y, button_num);
    if button_num == 0 || button_num == 1 {
        let slot_num = match mc.player_ref().and_then(open_menu) {
            Some(menu) => s.container().clicked_slot(menu, x, y),
            None => -1,
        };
        if slot_num != -1 {
            let shift_down = slot_num != -999 && mc.shift_down;
            mc.click_slot(slot_num, button_num, shift_down);
        }
    }
    clicked
}

/// `AbstractContainerScreen.keyPressed`: Escape or the inventory key closes the container.
pub fn container_key_pressed(mc: &mut Play, key: i32) {
    if key == keys::KEY_ESCAPE || key == mc.options.key(crate::options::Options::KEY_INVENTORY) {
        mc.close_container();
    }
}

/// `AbstractContainerScreen.tick`: a dead or removed player closes the container.
pub fn container_tick(mc: &mut Play) {
    let gone = mc.player_ref().is_none_or(|p| !p.is_alive() || p.removed);
    if gone && mc.player.is_some() {
        mc.close_container();
    }
}

/// The level and the menu's other container, for a screen's labels and data.
pub fn with_container<R>(
    mc: &Play,
    f: impl FnOnce(&pc_world::inventory::container::ContainerRef, &Level) -> R,
) -> Option<R> {
    let cl = mc.level.as_ref()?;
    let menu = mc.player_ref()?.container_menu.as_deref()?;
    Some(f(menu.kind.container()?, &cl.level))
}

/// Implements [`super::super::Screen`] for a [`ContainerScreenKind`] whose [`AbstractContainerScreen`] is in the field
/// `c`, with the screen's kind; the body may add more methods.
#[macro_export]
macro_rules! container_screen {
    ($kind:expr) => {
        fn base(&self) -> &$crate::gui::screen::ScreenBase {
            &self.c.base
        }
        fn base_mut(&mut self) -> &mut $crate::gui::screen::ScreenBase {
            &mut self.c.base
        }
        fn as_any(&self) -> &dyn std::any::Any {
            self
        }
        fn as_any_mut(&mut self) -> &mut dyn std::any::Any {
            self
        }
        fn kind(&self) -> Option<$crate::game::play::Screen> {
            Some($kind)
        }
        fn container(&self) -> Option<&$crate::gui::inventory::abstract_container_screen::AbstractContainerScreen> {
            Some(&self.c)
        }
        fn render(
            &mut self,
            mc: &mut $crate::game::play::Play,
            g: &mut $crate::gui::GuiGraphics<'_>,
            xm: i32,
            ym: i32,
            a: f32,
        ) {
            $crate::gui::inventory::abstract_container_screen::container_render(self, mc, g, xm, ym, a);
            self.rendered(xm, ym);
        }
        fn mouse_clicked(&mut self, mc: &mut $crate::game::play::Play, x: i32, y: i32, button_num: i32) {
            let clicked =
                $crate::gui::inventory::abstract_container_screen::container_mouse_clicked(self, mc, x, y, button_num);
            for i in clicked {
                self.button_clicked(mc, i);
            }
        }
        fn mouse_released(&mut self, _mc: &mut $crate::game::play::Play, _x: i32, _y: i32, _button_num: i32) {}
        fn key_pressed(&mut self, mc: &mut $crate::game::play::Play, _ch: char, key: i32) {
            $crate::gui::inventory::abstract_container_screen::container_key_pressed(mc, key);
        }
        fn tick(&mut self, mc: &mut $crate::game::play::Play) {
            $crate::gui::inventory::abstract_container_screen::container_tick(mc);
        }
        fn is_pause_screen(&self) -> bool {
            false
        }
    };
}
