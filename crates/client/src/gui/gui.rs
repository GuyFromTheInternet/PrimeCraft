//! `Gui`: the HUD drawn over the level: the vignette, the pumpkin and portal overlays, the hotbar, the crosshair, the
//! hearts, the armour and the air, the sleep fade, the debug screen, the record playing, and the chat (Java:
//! `net.minecraft.client.gui.Gui`).
//!
//! What it reads of the renderer (the debug screen's lines, the light round the player for the vignette, whether the
//! graphics are fancy) comes in a [`HudFrame`] from the client's frame.

use super::gui_component::GuiComponent;
use super::gui_graphics::GuiGraphics;
use super::gui_message::GuiMessage;
use super::screen_size_calculator::ScreenSizeCalculator;
use crate::game::play::{self, Play};
use pc_core::{JavaRandom, mth};
use pc_render::font::Font;
use pc_world::entity::entity::entity_is_under_liquid;
use pc_world::ids::block as tile;
use pc_world::locale::I18n;

/// What the HUD reads of the frame's side.
#[derive(Clone, Debug, Default)]
pub struct HudFrame {
    /// `Minecraft.isFancyGraphics()`: the vignette is drawn.
    pub fancy_graphics: bool,
    /// `WorldLight.luminance(player.getLightColor(a))`: how bright the light round the player looks, 0 to 1.
    pub luminance: f32,
    /// The debug screen's lines from the renderer, while it shows: `gatherStats1` to `gatherStats4` and the light
    /// volume's and the sun shadow's.
    pub debug: Option<DebugLines>,
}

/// The debug screen's lines that come from the renderer and the level.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct DebugLines {
    /// `fpsString`: frames in the last second and the chunk updates.
    pub fps: String,
    pub stats1: String,
    pub stats2: String,
    pub stats3: String,
    pub stats4: String,
    pub light_volume: String,
    pub sun_shadow: String,
    /// The memory lines, right-aligned: used and allocated.
    pub memory: [String; 2],
}

/// See the module docs.
#[derive(Debug)]
pub struct Gui {
    pub gc: GuiComponent,
    gui_messages: Vec<GuiMessage>,
    random: JavaRandom,
    /// `selectedName`: never set in b1.7.3; the chat screen adds it to the message when it is.
    pub selected_name: Option<String>,
    tick_count: i32,
    now_playing_string: String,
    now_playing_time: i32,
    animate_overlay_message_color: bool,
    pub progress: f32,
    /// `tbr`: how dark the vignette is now; it eases towards the light round the player.
    tbr: f32,
}

impl Default for Gui {
    fn default() -> Self {
        Gui {
            gc: GuiComponent::default(),
            gui_messages: Vec::new(),
            random: JavaRandom::new(0),
            selected_name: None,
            tick_count: 0,
            now_playing_string: String::new(),
            now_playing_time: 0,
            animate_overlay_message_color: false,
            progress: 0.0,
            tbr: 1.0,
        }
    }
}

impl Gui {
    /// `render(a, mouseFree, xMouse, yMouse)`: the HUD for the local player.
    #[allow(clippy::too_many_arguments)]
    pub fn render(&mut self, mc: &Play, g: &mut GuiGraphics<'_>, hud: &HudFrame, a: f32, _mouse_free: bool) {
        let Some(player) = mc.player_ref() else { return };
        let Some(cl) = &mc.level else { return };
        let ssc = ScreenSizeCalculator::new(mc.gui_scale(), mc.width, mc.height);
        let w = ssc.get_width();
        let screen_height = ssc.get_height();
        g.enable_blend();
        if hud.fancy_graphics {
            self.render_vignette(g, hud.luminance, w, screen_height);
        }
        // The pumpkin and portal overlays are what the player's own eyes see.
        let pumpkin = player.inventory.get_armor(3).is_some_and(|item| item.id == tile::PUMPKIN);
        if !mc.options.third_person_view && pumpkin {
            self.render_pumpkin(g, w, screen_height);
        }
        let br = player.o_portal_time + (player.portal_time - player.o_portal_time) * a;
        if br > 0.0 {
            self.render_tp(g, br, w, screen_height);
        }

        g.color(1.0, 1.0, 1.0, 1.0);
        let inventory = &player.inventory;
        self.gc.blit_offset = -90.0;
        self.gc.blit_sprite(g, "hud/hotbar", w / 2 - 91, screen_height - 22, 182, 22);
        // The selection frame is 24x24 but only its top 22 rows are drawn.
        let selected = inventory.selected;
        let sel_x = w / 2 - 91 - 1 + selected * 20;
        self.gc.blit_sprite_part(g, "hud/hotbar_selection", 24, 24, 0, 0, sel_x, screen_height - 22 - 1, 24, 22);
        g.enable_blend();
        g.blend_func(775, 769);
        self.gc.blit_sprite(g, "hud/crosshair", w / 2 - 7, screen_height / 2 - 7, 16, 16);
        g.disable_blend();
        let blink = player.invulnerable_time / 3 % 2 == 1 && player.invulnerable_time >= 10;
        let health = player.health;
        let last_health = player.last_health;
        self.random.set_seed(self.tick_count.wrapping_mul(312871) as i64);
        if mc.game_mode.as_ref().is_some_and(|gm| gm.can_hurt_player()) {
            let armor = inventory.get_armor_value();
            for i in 0..10 {
                let mut y = screen_height - 32;
                if armor > 0 {
                    let x = w / 2 + 91 - i * 8 - 9;
                    if i * 2 + 1 < armor {
                        self.gc.blit_sprite(g, "hud/armor_full", x, y, 9, 9);
                    }
                    if i * 2 + 1 == armor {
                        self.gc.blit_sprite(g, "hud/armor_half", x, y, 9, 9);
                    }
                    if i * 2 + 1 > armor {
                        self.gc.blit_sprite(g, "hud/armor_empty", x, y, 9, 9);
                    }
                }
                let x = w / 2 - 91 + i * 8;
                if health <= 4 {
                    y += self.random.next_int_bounded(2);
                }
                let container = if blink { "hud/heart/container_blinking" } else { "hud/heart/container" };
                self.gc.blit_sprite(g, container, x, y, 9, 9);
                if blink {
                    if i * 2 + 1 < last_health {
                        self.gc.blit_sprite(g, "hud/heart/full_blinking", x, y, 9, 9);
                    }
                    if i * 2 + 1 == last_health {
                        self.gc.blit_sprite(g, "hud/heart/half_blinking", x, y, 9, 9);
                    }
                }
                if i * 2 + 1 < health {
                    self.gc.blit_sprite(g, "hud/heart/full", x, y, 9, 9);
                }
                if i * 2 + 1 == health {
                    self.gc.blit_sprite(g, "hud/heart/half", x, y, 9, 9);
                }
            }
            if entity_is_under_liquid(player, &cl.level, &pc_world::material::WATER) {
                let count = ((player.air_supply - 2) as f64 * 10.0 / 300.0).ceil() as i32;
                let extra = (player.air_supply as f64 * 10.0 / 300.0).ceil() as i32 - count;
                for i in 0..count + extra {
                    let sprite = if i < count { "hud/air" } else { "hud/air_bursting" };
                    self.gc.blit_sprite(g, sprite, w / 2 - 91 + i * 8, screen_height - 32 - 9, 9, 9);
                }
            }
        }

        g.disable_blend();
        g.push_matrix();
        g.rotate(120.0, 1.0, 0.0, 0.0);
        g.lighting_on();
        g.pop_matrix();
        for slot in 0..9 {
            let x = w / 2 - 90 + slot * 20 + 2;
            let y = screen_height - 16 - 3;
            render_slot(g, inventory.items[slot as usize].as_ref(), x, y, a);
        }
        g.lighting_off();

        let sleep_timer = player.get_sleep_timer();
        if sleep_timer > 0 {
            g.disable_depth_test();
            g.disable_alpha_test();
            let mut amount = sleep_timer as f32 / 100.0;
            if amount > 1.0 {
                amount = 1.0 - (sleep_timer - 100) as f32 / 10.0;
            }
            let col = ((220.0 * amount) as i32) << 24 | 1052704;
            self.gc.fill(g, 0, 0, w, screen_height, col);
            g.enable_alpha_test();
            g.enable_depth_test();
        }

        if mc.options.render_debug
            && let Some(debug) = &hud.debug
        {
            g.push_matrix();
            g.draw_shadow(&format!("Minecraft Beta 1.7.3 ({})", debug.fps), 2, 2, 16777215);
            g.draw_shadow(&debug.stats1, 2, 12, 16777215);
            g.draw_shadow(&debug.stats2, 2, 22, 16777215);
            g.draw_shadow(&debug.stats3, 2, 32, 16777215);
            g.draw_shadow(&debug.stats4, 2, 42, 16777215);
            g.draw_shadow(&debug.light_volume, 2, 52, 16777215);
            g.draw_shadow(&debug.sun_shadow, 2, 62, 16777215);
            for (i, line) in debug.memory.iter().enumerate() {
                let x = w - g.font.width(line) - 2;
                self.gc.draw_string(g, line, x, 2 + i as i32 * 10, 14737632);
            }
            self.gc.draw_string(g, &format!("x: {}", java_double(player.x)), 2, 72, 14737632);
            self.gc.draw_string(g, &format!("y: {}", java_double(player.y)), 2, 80, 14737632);
            self.gc.draw_string(g, &format!("z: {}", java_double(player.z)), 2, 88, 14737632);
            let f = mth::floor_f64((player.y_rot * 4.0 / 360.0) as f64 + 0.5) & 3;
            self.gc.draw_string(g, &format!("f: {f}"), 2, 96, 14737632);
            g.pop_matrix();
        }

        if self.now_playing_time > 0 {
            let time = self.now_playing_time as f32 - a;
            let alpha = ((time * 256.0 / 20.0) as i32).min(255);
            if alpha > 0 {
                g.push_matrix();
                g.translate((w / 2) as f32, (screen_height - 48) as f32, 0.0);
                g.enable_blend();
                g.blend_func(770, 771);
                let mut col = 16777215;
                if self.animate_overlay_message_color {
                    col = hsb_to_rgb(time / 50.0, 0.7, 0.6) & 16777215;
                }
                let text = &self.now_playing_string;
                g.draw(text, -g.font.width(text) / 2, -4, col.wrapping_add(alpha << 24));
                g.disable_blend();
                g.pop_matrix();
            }
        }

        let is_chatting = matches!(mc.screen_kind(), Some(play::Screen::Chat));
        let max = if is_chatting { 20 } else { 10 };
        g.enable_blend();
        g.blend_func(770, 771);
        g.disable_alpha_test();
        g.push_matrix();
        g.translate(0.0, (screen_height - 48) as f32, 0.0);
        for (i, message) in self.gui_messages.iter().enumerate().take(max) {
            if message.ticks < 200 || is_chatting {
                let alpha = if is_chatting { 255 } else { chat_alpha(message.ticks) };
                if alpha > 0 {
                    let xx = 2;
                    let y = -(i as i32) * 9;
                    self.gc.fill(g, xx, y - 1, xx + 320, y + 8, (alpha / 2) << 24);
                    g.enable_blend();
                    g.draw_shadow(&message.string, xx, y, 16777215 + (alpha << 24));
                }
            }
        }
        g.pop_matrix();
        g.enable_alpha_test();
        g.disable_blend();
    }

    /// `renderPumpkin(w, h)`: the inside of the pumpkin over the view.
    fn render_pumpkin(&self, g: &mut GuiGraphics<'_>, w: i32, h: i32) {
        g.disable_depth_test();
        g.depth_mask(false);
        g.blend_func(770, 771);
        g.color(1.0, 1.0, 1.0, 1.0);
        g.disable_alpha_test();
        g.textured_quad(
            "%blur%/misc/pumpkinblur.png",
            [0.0, 0.0, w as f64, h as f64],
            -90.0,
            [0.0, 0.0, 1.0, 1.0],
            0xFFFFFF,
            255,
        );
        g.depth_mask(true);
        g.enable_depth_test();
        g.enable_alpha_test();
        g.color(1.0, 1.0, 1.0, 1.0);
    }

    /// `settleVignette()`: the vignette straight at the darkness it eases towards.
    pub fn settle_vignette(&mut self, luminance: f32) {
        let br = 1.0 - luminance;
        self.tbr = br.clamp(0.0, 1.0);
    }

    /// `renderVignette(br, w, h)`: the edges of the view darkened, more in the dark, easing a hundredth of the way
    /// each frame.
    fn render_vignette(&mut self, g: &mut GuiGraphics<'_>, br: f32, w: i32, h: i32) {
        let br = (1.0 - br).clamp(0.0, 1.0);
        self.tbr = (self.tbr as f64 + (br - self.tbr) as f64 * 0.01) as f32;
        g.disable_depth_test();
        g.depth_mask(false);
        g.blend_func(0, 769);
        g.color(self.tbr, self.tbr, self.tbr, 1.0);
        let rect = [0.0, 0.0, w as f64, h as f64];
        if let Some(gpu) = g.gpu() {
            let id = gpu.textures.load_texture("%blur%/misc/vignette.png");
            gpu.textures.bind(gpu.rs, id);
            uv_quad(gpu, rect, -90.0, [0.0, 0.0, 1.0, 1.0]);
        }
        g.depth_mask(true);
        g.enable_depth_test();
        g.color(1.0, 1.0, 1.0, 1.0);
        g.blend_func(770, 771);
    }

    /// `renderTp(br, w, h)`: the portal's swirl over the view, fading in as the player stands in it.
    fn render_tp(&self, g: &mut GuiGraphics<'_>, br: f32, w: i32, h: i32) {
        let mut br = br;
        if br < 1.0 {
            br *= br;
            br *= br;
            br = br * 0.8 + 0.2;
        }
        g.disable_alpha_test();
        g.disable_depth_test();
        g.depth_mask(false);
        g.blend_func(770, 771);
        g.color(1.0, 1.0, 1.0, br);
        if let Some(gpu) = g.gpu() {
            if let Err(e) = gpu.textures.bind_block_atlas(gpu.rs) {
                tracing::warn!("cannot bind the block atlas: {e}");
            }
            let portal = pc_world::block::blocks().get(tile::PORTAL_TILE).map(|b| b.get_texture(1));
            if let Some(icon) = portal {
                let r = pc_render::entity::item_icon_rect(gpu.textures, icon, true);
                uv_quad(gpu, [0.0, 0.0, w as f64, h as f64], -90.0, [r.u0, r.v0, r.u1, r.v1].map(f64::from));
            }
        }
        g.depth_mask(true);
        g.enable_depth_test();
        g.enable_alpha_test();
        g.color(1.0, 1.0, 1.0, 1.0);
    }

    /// `tick()`: the record's name fades, and the chat's lines age.
    pub fn tick(&mut self) {
        if self.now_playing_time > 0 {
            self.now_playing_time -= 1;
        }
        self.tick_count += 1;
        for message in &mut self.gui_messages {
            message.ticks += 1;
        }
    }

    /// `clearMessages()`.
    pub fn clear_messages(&mut self) {
        self.gui_messages.clear();
    }

    /// `addMessage(string)`: a line of chat at the bottom, cut into lines 320 pixels wide; at most 50 are kept.
    pub fn add_message(&mut self, font: &Font, string: &str) {
        let mut units: Vec<u16> = string.encode_utf16().collect();
        while font.width(&String::from_utf16_lossy(&units)) > 320 {
            let mut i = 1;
            while i < units.len() && font.width(&String::from_utf16_lossy(&units[..i + 1])) <= 320 {
                i += 1;
            }
            self.add_message(font, &String::from_utf16_lossy(&units[..i]));
            units.drain(..i);
        }
        self.gui_messages.insert(0, GuiMessage::new(String::from_utf16_lossy(&units)));
        self.gui_messages.truncate(50);
    }

    /// `setNowPlaying(string)`: "Now playing: ..." over the hotbar for three seconds, in shifting colours, in the
    /// game's language.
    pub fn set_now_playing(&mut self, i18n: &I18n, string: &str) {
        self.now_playing_string = i18n.get_with("record.nowPlaying", &[string]);
        self.now_playing_time = 60;
        self.animate_overlay_message_color = true;
    }

    /// `displayClientMessage(messageId)`: a line of chat in the language.
    pub fn display_client_message(&mut self, font: &Font, i18n: &I18n, message_id: &str) {
        self.add_message(font, i18n.get(message_id));
    }

    /// The chat's lines, newest first.
    pub fn messages(&self) -> &[GuiMessage] {
        &self.gui_messages
    }

    /// The record's name and how many ticks it has left.
    pub fn now_playing(&self) -> (&str, i32) {
        (&self.now_playing_string, self.now_playing_time)
    }
}

/// `renderSlot(slot, x, y, a)`: a hotbar slot's item, squashed and stretched for a moment as it is picked up.
fn render_slot(g: &mut GuiGraphics<'_>, item: Option<&pc_world::item::ItemStack>, x: i32, y: i32, a: f32) {
    let Some(item) = item else { return };
    let time = item.pop_time as f32 - a;
    if time > 0.0 {
        g.push_matrix();
        let ss = 1.0 + time / 5.0;
        g.translate((x + 8) as f32, (y + 12) as f32, 0.0);
        g.scale(1.0 / ss, (ss + 1.0) / 2.0, 1.0);
        g.translate(-(x + 8) as f32, -(y + 12) as f32, 0.0);
    }
    g.render_gui_item(Some(item), x, y);
    if time > 0.0 {
        g.pop_matrix();
    }
    g.render_gui_item_decorations(Some(item), x, y);
}

/// How opaque a chat line `ticks` old is, 0 to 255: full for nine seconds, then fading over the tenth.
pub fn chat_alpha(ticks: i32) -> i32 {
    let mut time = ticks as f64 / 200.0;
    time = 1.0 - time;
    time *= 10.0;
    time = time.clamp(0.0, 1.0);
    time *= time;
    (255.0 * time) as i32
}

/// `"" + d`: a double as Java prints it.
fn java_double(d: f64) -> String {
    pc_nbt::snbt::double_to_string(d)
}

/// `java.awt.Color.HSBtoRGB(hue, saturation, brightness)`.
pub fn hsb_to_rgb(hue: f32, saturation: f32, brightness: f32) -> i32 {
    let (mut r, mut g, mut b) = (0, 0, 0);
    if saturation == 0.0 {
        let v = (brightness * 255.0 + 0.5) as i32;
        (r, g, b) = (v, v, v);
    } else {
        let h = (hue - hue.floor()) * 6.0;
        let f = h - h.floor();
        let p = brightness * (1.0 - saturation);
        let q = brightness * (1.0 - saturation * f);
        let t = brightness * (1.0 - saturation * (1.0 - f));
        let c = |v: f32| (v * 255.0 + 0.5) as i32;
        match h as i32 {
            0 => (r, g, b) = (c(brightness), c(t), c(p)),
            1 => (r, g, b) = (c(q), c(brightness), c(p)),
            2 => (r, g, b) = (c(p), c(brightness), c(t)),
            3 => (r, g, b) = (c(p), c(q), c(brightness)),
            4 => (r, g, b) = (c(t), c(p), c(brightness)),
            5 => (r, g, b) = (c(brightness), c(p), c(q)),
            _ => {}
        }
    }
    (0xFF000000u32 as i32) | (r << 16) | (g << 8) | b
}

/// A quad over the whole of `rect` at depth `z`, from `[u0, v0, u1, v1]`, in the bound texture.
fn uv_quad(gpu: &mut super::GuiGpu<'_>, rect: [f64; 4], z: f64, uv: [f64; 4]) {
    let [x0, y0, x1, y1] = rect;
    let [u0, v0, u1, v1] = uv;
    let t = &mut *gpu.t;
    t.begin();
    t.vertex_uv(x0, y1, z, u0, v1);
    t.vertex_uv(x1, y1, z, u1, v1);
    t.vertex_uv(x1, y0, z, u1, v0);
    t.vertex_uv(x0, y0, z, u0, v0);
    t.end(gpu.rs);
}
