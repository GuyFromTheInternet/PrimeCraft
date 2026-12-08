//! `ScrolledSelectionList`: a list of rows that scrolls by dragging and by its bar, with one row selected (Java:
//! `net.minecraft.client.gui.ScrolledSelectionList`): the worlds, the languages, the texture packs, the statistics.
//!
//! The Java class was abstract: each screen's inner subclass gave the rows. Here [`ScrolledSelectionList`] holds the
//! list's state and the screen passes its rows as a [`ListItems`].

use super::button::Button;
use super::gui_graphics::GuiGraphics;

/// The rows of a list: Java's abstract methods and the ones a subclass could override.
pub trait ListItems {
    /// `getNumberOfItems()`.
    fn get_number_of_items(&self) -> i32;
    /// `selectItem(item, doubleClick)`.
    fn select_item(&mut self, item: i32, double_click: bool);
    /// `isSelectedItem(item)`.
    fn is_selected_item(&self, item: i32) -> bool;
    /// `renderBackground()`.
    fn render_background(&mut self, g: &mut GuiGraphics<'_>);
    /// `renderItem(i, x, y, h, t)`: row `i`, its top left at (x, y), `h` high.
    fn render_item(&mut self, g: &mut GuiGraphics<'_>, i: i32, x: i32, y: i32, h: i32);
    /// `renderHeader(x, y, t)`.
    fn render_header(&mut self, _g: &mut GuiGraphics<'_>, _x: i32, _y: i32) {}
    /// `clickedHeader(headerMouseX, headerMouseY)`.
    fn clicked_header(&mut self, _header_mouse_x: i32, _header_mouse_y: i32) {}
    /// `renderDecorations(mouseX, mouseY)`, with the list it is drawn in.
    fn render_decorations(
        &mut self,
        _g: &mut GuiGraphics<'_>,
        _list: &ScrolledSelectionList,
        _mouse_x: i32,
        _mouse_y: i32,
    ) {
    }
    /// `getMaxPosition()`, if the list's own is not right: the rows' height and the header's.
    fn get_max_position(&self, list: &ScrolledSelectionList) -> i32 {
        self.get_number_of_items() * list.item_height + list.header_height
    }
}

/// See the module docs.
#[derive(Clone, Debug, PartialEq)]
pub struct ScrolledSelectionList {
    width: i32,
    height: i32,
    pub y0: i32,
    pub y1: i32,
    x1: i32,
    x0: i32,
    pub item_height: i32,
    up_id: i32,
    down_id: i32,
    /// Where the mouse was when it last dragged the list; -1 with the button up, -2 when not dragging.
    pub y_drag: f32,
    pub scroll_per_drag_pixel: f32,
    /// `yo`: how far the list is scrolled.
    pub yo: f32,
    last_selection: i32,
    last_selection_time: i64,
    render_selection: bool,
    do_render_header: bool,
    pub header_height: i32,
}

impl ScrolledSelectionList {
    /// `new ScrolledSelectionList(minecraft, width, height, y0, y1, itemHeight)`: rows `item_height` apart between y0
    /// and y1, across the screen.
    pub fn new(width: i32, height: i32, y0: i32, y1: i32, item_height: i32) -> Self {
        ScrolledSelectionList {
            width,
            height,
            y0,
            y1,
            x1: width,
            x0: 0,
            item_height,
            up_id: 0,
            down_id: 0,
            y_drag: -2.0,
            scroll_per_drag_pixel: 0.0,
            yo: 0.0,
            last_selection: -1,
            last_selection_time: 0,
            render_selection: true,
            do_render_header: false,
            header_height: 0,
        }
    }

    pub fn set_render_selection(&mut self, render_selection: bool) {
        self.render_selection = render_selection;
    }

    /// `setRenderHeader(renderHeader, headerHeight)`.
    pub fn set_render_header(&mut self, render_header: bool, header_height: i32) {
        self.do_render_header = render_header;
        self.header_height = if render_header { header_height } else { 0 };
    }

    /// `getItemAtPosition(x, y)`: the row under (x, y), or -1.
    pub fn get_item_at_position(&self, items: &dyn ListItems, x: i32, y: i32) -> i32 {
        let x0 = self.width / 2 - 110;
        let x1 = self.width / 2 + 110;
        let click_slot_pos = y - self.y0 - self.header_height + self.yo as i32 - 4;
        let slot = click_slot_pos / self.item_height;
        if x >= x0 && x <= x1 && slot >= 0 && click_slot_pos >= 0 && slot < items.get_number_of_items() {
            slot
        } else {
            -1
        }
    }

    /// `init(buttons, upId, downId)`: which of the screen's buttons scroll the list.
    pub fn init(&mut self, _buttons: &[Button], up_id: i32, down_id: i32) {
        self.up_id = up_id;
        self.down_id = down_id;
    }

    /// `capYPosition()`: the scroll held between the top and the bottom (or, for a list shorter than its window,
    /// halfway: b1.7.3's `max /= 2` on a negative bound, which centres nothing and is kept).
    fn cap_y_position(&mut self, items: &dyn ListItems) {
        let mut max = items.get_max_position(self) - (self.y1 - self.y0 - 4);
        if max < 0 {
            max /= 2;
        }
        if self.yo < 0.0 {
            self.yo = 0.0;
        }
        if self.yo > max as f32 {
            self.yo = max as f32;
        }
    }

    /// `buttonClicked(button)`: the up and down buttons scroll by two thirds of a row.
    pub fn button_clicked(&mut self, items: &dyn ListItems, button: &Button) {
        if !button.active {
            return;
        }
        if button.id == self.up_id {
            self.yo -= (self.item_height * 2 / 3) as f32;
            self.y_drag = -2.0;
            self.cap_y_position(items);
        } else if button.id == self.down_id {
            self.yo += (self.item_height * 2 / 3) as f32;
            self.y_drag = -2.0;
            self.cap_y_position(items);
        }
    }

    /// `render`'s part that reads the mouse: with the left button down, a press on a row selects it (twice within
    /// 250 ms is a double click), on the header clicks it, and on the bar or the rows starts a drag, which then
    /// scrolls. `now_ms` is `System.currentTimeMillis()`.
    pub fn take_mouse(&mut self, items: &mut dyn ListItems, mouse_down: bool, xm: i32, ym: i32, now_ms: i64) {
        let item_count = items.get_number_of_items();
        let x = self.width / 2 + 124;
        let x2 = x + 6;
        if mouse_down {
            if self.y_drag == -1.0 {
                let mut drag = true;
                if ym >= self.y0 && ym <= self.y1 {
                    let x_item0 = self.width / 2 - 110;
                    let x_item1 = self.width / 2 + 110;
                    let y_list = ym - self.y0 - self.header_height + self.yo as i32 - 4;
                    let slot = y_list / self.item_height;
                    if xm >= x_item0 && xm <= x_item1 && slot >= 0 && y_list >= 0 && slot < item_count {
                        let double_click = slot == self.last_selection && now_ms - self.last_selection_time < 250;
                        items.select_item(slot, double_click);
                        self.last_selection = slot;
                        self.last_selection_time = now_ms;
                    } else if xm >= x_item0 && xm <= x_item1 && y_list < 0 {
                        items.clicked_header(xm - x_item0, ym - self.y0 + self.yo as i32 - 4);
                        drag = false;
                    }
                    if xm >= x && xm <= x2 {
                        self.scroll_per_drag_pixel = -1.0;
                        let mut max = items.get_max_position(self) - (self.y1 - self.y0 - 4);
                        if max < 1 {
                            max = 1;
                        }
                        let span = self.y1 - self.y0;
                        let mut bar_height = ((span * span) as f32 / items.get_max_position(self) as f32) as i32;
                        bar_height = bar_height.max(32).min(span - 8);
                        self.scroll_per_drag_pixel /= (span - bar_height) as f32 / max as f32;
                    } else {
                        self.scroll_per_drag_pixel = 1.0;
                    }
                    self.y_drag = if drag { ym as f32 } else { -2.0 };
                } else {
                    self.y_drag = -2.0;
                }
            } else if self.y_drag >= 0.0 {
                self.yo -= (ym as f32 - self.y_drag) * self.scroll_per_drag_pixel;
                self.y_drag = ym as f32;
            }
        } else {
            self.y_drag = -1.0;
        }
        self.cap_y_position(items);
    }

    /// `render(xm, ym, a)`: the rows over the darkened background, the selected one framed, the screen's background
    /// over the space above and below, the shadows at the edges, and the bar.
    #[allow(clippy::too_many_arguments)]
    pub fn render(
        &mut self,
        items: &mut dyn ListItems,
        g: &mut GuiGraphics<'_>,
        mouse_down: bool,
        xm: i32,
        ym: i32,
        now_ms: i64,
    ) {
        items.render_background(g);
        let item_count = items.get_number_of_items();
        let x = self.width / 2 + 124;
        let x2 = x + 6;
        self.take_mouse(items, mouse_down, xm, ym, now_ms);
        let yo = self.yo as i32;
        let (x0, x1, y0, y1) = (self.x0 as f64, self.x1 as f64, self.y0 as f64, self.y1 as f64);
        g.textured_quad(
            "/gui/background.png",
            [x0, y0, x1, y1],
            0.0,
            [x0 / 32.0, (self.y0 + yo) as f64 / 32.0, x1 / 32.0, (self.y1 + yo) as f64 / 32.0],
            2105376,
            255,
        );
        let row_x = self.width / 2 - 92 - 16;
        let row_base_y = self.y0 + 4 - yo;
        if self.do_render_header {
            items.render_header(g, row_x, row_base_y);
        }
        for i in 0..item_count {
            let y = row_base_y + i * self.item_height + self.header_height;
            let h = self.item_height - 4;
            if y <= self.y1 && y + h >= self.y0 {
                if self.render_selection && items.is_selected_item(i) {
                    let x_item0 = (self.width / 2 - 110) as f64;
                    let x_item1 = (self.width / 2 + 110) as f64;
                    g.color(1.0, 1.0, 1.0, 1.0);
                    flat_quad(g, [x_item0, (y - 2) as f64, x_item1, (y + h + 2) as f64], [(8421504, 255); 2]);
                    flat_quad(g, [x_item0 + 1.0, (y - 1) as f64, x_item1 - 1.0, (y + h + 1) as f64], [(0, 255); 2]);
                }
                items.render_item(g, i, row_x, y, h);
            }
        }
        g.disable_depth_test();
        let d = 4.0;
        self.render_hole_background(g, 0, self.y0, 255, 255);
        self.render_hole_background(g, self.y1, self.height, 255, 255);
        g.enable_blend();
        g.blend_func(770, 771);
        g.disable_alpha_test();
        // The shadows: from black at the edge to clear 4 pixels in.
        flat_quad(g, [x0, y0, x1, y0 + d], [(0, 255), (0, 0)]);
        flat_quad(g, [x0, y1 - d, x1, y1], [(0, 0), (0, 255)]);
        let max = items.get_max_position(self) - (self.y1 - self.y0 - 4);
        if max > 0 {
            let span = self.y1 - self.y0;
            let mut bar_height = span * span / items.get_max_position(self);
            bar_height = bar_height.max(32).min(span - 8);
            let mut y = yo * (span - bar_height) / max + self.y0;
            if y < self.y0 {
                y = self.y0;
            }
            let (xb0, xb1) = (x as f64, x2 as f64);
            flat_quad(g, [xb0, y0, xb1, y1], [(0, 255); 2]);
            flat_quad(g, [xb0, y as f64, xb1, (y + bar_height) as f64], [(8421504, 255); 2]);
            flat_quad(g, [xb0, y as f64, xb1 - 1.0, (y + bar_height - 1) as f64], [(12632256, 255); 2]);
        }
        items.render_decorations(g, self, xm, ym);
        g.state(|rs| rs.enable_texture());
        g.enable_alpha_test();
        g.disable_blend();
    }

    /// `renderHoleBackground(y0, y1, a0, a1)`: the screen's background between two heights.
    fn render_hole_background(&self, g: &mut GuiGraphics<'_>, y0: i32, y1: i32, _a0: i32, a1: i32) {
        let (w, y0, y1) = (self.width as f64, y0 as f64, y1 as f64);
        g.textured_quad(
            "/gui/background.png",
            [0.0, y0, w, y1],
            0.0,
            [0.0, y0 / 32.0, w / 32.0, y1 / 32.0],
            4210752,
            a1,
        );
    }

    /// The list's width in GUI pixels.
    pub fn width(&self) -> i32 {
        self.width
    }

    /// Where the list is: `(x0, y0, x1, y1)`.
    pub fn bounds(&self) -> (i32, i32, i32, i32) {
        (self.x0, self.y0, self.x1, self.y1)
    }
}

/// An untextured quad over `[x0, y0, x1, y1]`, `(rgb, alpha)` at its top and at its bottom.
fn flat_quad(g: &mut GuiGraphics<'_>, rect: [f64; 4], colors: [(i32, i32); 2]) {
    let Some(gpu) = g.gpu() else { return };
    let (rs, t) = (&mut *gpu.rs, &mut *gpu.t);
    let [x0, y0, x1, y1] = rect;
    rs.disable_texture();
    t.begin();
    t.color_rgb_a(colors[1].0, colors[1].1);
    t.vertex_uv(x0, y1, 0.0, 0.0, 1.0);
    t.vertex_uv(x1, y1, 0.0, 1.0, 1.0);
    t.color_rgb_a(colors[0].0, colors[0].1);
    t.vertex_uv(x1, y0, 0.0, 1.0, 0.0);
    t.vertex_uv(x0, y0, 0.0, 0.0, 0.0);
    t.end(rs);
    rs.enable_texture();
}
