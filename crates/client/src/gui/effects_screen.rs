//! `EffectsScreen`: PrimeCraft's screen for trying out the weather and the light without waiting for them, and for
//! taking any block or item (Java: `net.minecraft.client.gui.EffectsScreen`, P by default).
//!
//! One page sets the time of day, runs the clock fast or holds it, brings rain, a storm or lightning, the morning
//! mist, the aurora, a rainbow or a shooting star, and puts down what lights the world as it moves. The other holds
//! every block and item, a stack for a click and one for a right click.
//!
//! Java's singleplayer changed its own level. Here the level is the integrated server's: what changes the world goes
//! to it as an `Effect` packet (the time, the weather, lightning, the things put down, the inventory cleared), and the
//! items as `GiveItem`; what only the sky shows (the mist, the aurora, the rainbow's wetness, a shooting star) is the
//! client's atmosphere's ([`Play::sky_effects`]); the particles are the client's own. It works only in a world of
//! one's own, as Java's did.

use super::button::Button;
use super::screen::{self, Screen, ScreenBase};
use super::{GuiGraphics, chat_screen};
use crate::game::play::{self, Play, SoundCall};
use pc_core::{JavaRandom, randoms};
use pc_platform::keys;
use pc_protocol::ServerboundPacket;
use pc_protocol::packet::{Effect as WorldEffect, NetItem};
use pc_world::block::blocks;
use pc_world::item::ItemStack;
use pc_world::item::registry::items;
use std::sync::LazyLock;

const TAB_EFFECTS: i32 = 0;
const TAB_ITEMS: i32 = 1;
const PREVIOUS: i32 = 2;
const NEXT: i32 = 3;
/// The first button id of the effects, one each in their order.
const FIRST_EFFECT: i32 = 100;
const SLOT: i32 = 18;
/// Where the effects' buttons start, and the items, under the line of help over them.
const TOP: i32 = 46;
const ITEMS_TOP: i32 = 58;
/// Blocks that are not had as items of their own (water and lava, beds, doors, signs, crops, cake and the like stand
/// in the world only, and their items are something else), and are left out of the items.
const PLACED_ONLY: [i32; 22] = [8, 9, 10, 11, 26, 34, 36, 51, 55, 59, 62, 63, 64, 68, 71, 74, 75, 83, 90, 92, 93, 94];

/// The effects, in their order on the page, with their language keys.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Effect {
    Sunrise,
    Noon,
    Sunset,
    Midnight,
    Moon,
    FastTime,
    HoldTime,
    Clear,
    Rain,
    Thunder,
    Lightning,
    Mist,
    Aurora,
    Rainbow,
    ShootingStar,
    Tnt,
    Fireball,
    BurningZombie,
    Creeper,
    Minecart,
    Torch,
    Particles,
    ClearInventory,
}

impl Effect {
    pub const ALL: [Effect; 23] = [
        Effect::Sunrise,
        Effect::Noon,
        Effect::Sunset,
        Effect::Midnight,
        Effect::Moon,
        Effect::FastTime,
        Effect::HoldTime,
        Effect::Clear,
        Effect::Rain,
        Effect::Thunder,
        Effect::Lightning,
        Effect::Mist,
        Effect::Aurora,
        Effect::Rainbow,
        Effect::ShootingStar,
        Effect::Tnt,
        Effect::Fireball,
        Effect::BurningZombie,
        Effect::Creeper,
        Effect::Minecart,
        Effect::Torch,
        Effect::Particles,
        Effect::ClearInventory,
    ];

    pub fn key(self) -> &'static str {
        match self {
            Effect::Sunrise => "effects.sunrise",
            Effect::Noon => "effects.noon",
            Effect::Sunset => "effects.sunset",
            Effect::Midnight => "effects.midnight",
            Effect::Moon => "effects.moon",
            Effect::FastTime => "effects.fastTime",
            Effect::HoldTime => "effects.holdTime",
            Effect::Clear => "effects.clear",
            Effect::Rain => "effects.rain",
            Effect::Thunder => "effects.thunder",
            Effect::Lightning => "effects.lightning",
            Effect::Mist => "effects.mist",
            Effect::Aurora => "effects.aurora",
            Effect::Rainbow => "effects.rainbow",
            Effect::ShootingStar => "effects.shootingStar",
            Effect::Tnt => "effects.tnt",
            Effect::Fireball => "effects.fireball",
            Effect::BurningZombie => "effects.burningZombie",
            Effect::Creeper => "effects.creeper",
            Effect::Minecart => "effects.minecart",
            Effect::Torch => "effects.torch",
            Effect::Particles => "effects.particles",
            Effect::ClearInventory => "effects.clearInventory",
        }
    }

    /// The server's effect, for those that change the world.
    fn world_effect(self) -> Option<WorldEffect> {
        Some(match self {
            Effect::Sunrise => WorldEffect::Sunrise,
            Effect::Noon => WorldEffect::Noon,
            Effect::Sunset => WorldEffect::Sunset,
            Effect::Midnight => WorldEffect::Midnight,
            Effect::Moon => WorldEffect::Moon,
            Effect::FastTime => WorldEffect::FastTime,
            Effect::HoldTime => WorldEffect::HoldTime,
            Effect::Clear => WorldEffect::Clear,
            Effect::Rain => WorldEffect::Rain,
            Effect::Thunder => WorldEffect::Thunder,
            Effect::Lightning => WorldEffect::Lightning,
            Effect::Tnt => WorldEffect::Tnt,
            Effect::Fireball => WorldEffect::Fireball,
            Effect::BurningZombie => WorldEffect::BurningZombie,
            Effect::Creeper => WorldEffect::Creeper,
            Effect::Minecart => WorldEffect::Minecart,
            Effect::Torch => WorldEffect::Torch,
            Effect::ClearInventory => WorldEffect::ClearInventory,
            Effect::Mist | Effect::Aurora | Effect::Rainbow | Effect::ShootingStar | Effect::Particles => return None,
        })
    }
}

/// The sky's forced values the effects screen sets and the shooting stars it sends, for the client's atmosphere
/// (`atmosphere.forcedMist` and the rest; -1 is not forced).
#[derive(Clone, Debug, PartialEq)]
pub struct SkyEffects {
    pub forced_mist: f32,
    pub forced_aurora: f32,
    pub forced_wetness: f32,
    /// The forced values changed: the atmosphere takes them (`applyForced`).
    pub changed: bool,
    /// Shooting stars to add, by seed (`addShootingStar(seed, 0)`).
    pub shooting_stars: Vec<i64>,
}

impl Default for SkyEffects {
    fn default() -> Self {
        SkyEffects {
            forced_mist: -1.0,
            forced_aurora: -1.0,
            forced_wetness: -1.0,
            changed: false,
            shooting_stars: Vec::new(),
        }
    }
}

/// Every block and item, each kind of each once (`catalogue()`).
pub static CATALOGUE: LazyLock<Vec<ItemStack>> = LazyLock::new(|| {
    let mut all = Vec::new();
    for id in 1..pc_world::item::registry::ItemRegistry::SIZE as i32 {
        if items().get(id).is_none() || id < 256 && (blocks().get(id).is_none() || PLACED_ONLY.contains(&id)) {
            continue;
        }
        for data in 0..kinds(id) {
            all.push(ItemStack::new(id, 1, data));
        }
    }
    all
});

/// How many kinds of a block or item there are, told apart by their data.
fn kinds(id: i32) -> i32 {
    match id {
        // Saplings, logs, leaves, and the dead shrub, tall grass and fern.
        6 | 17 | 18 | 31 => 3,
        // Double and single slabs: stone, sandstone, wooden, cobblestone.
        43 | 44 => 4,
        // Wool and dyes.
        35 | 351 => 16,
        // Coal and charcoal.
        263 => 2,
        _ => 1,
    }
}

/// Which page is shown, and which page of the items: kept from one opening to the next (Java's statics).
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct EffectsTabs {
    pub tab: i32,
    pub item_page: i32,
}

/// See the module docs.
#[derive(Debug)]
pub struct EffectsScreen {
    base: ScreenBase,
    random: JavaRandom,
}

impl Default for EffectsScreen {
    fn default() -> Self {
        EffectsScreen { base: ScreenBase::default(), random: randoms::create(0x4546_4653) }
    }
}

impl EffectsScreen {
    /// `available()`: a level of one's own with its player.
    fn available(mc: &Play) -> bool {
        mc.singleplayer && mc.level.is_some() && mc.player.is_some()
    }

    /// An effect's button text: for those that stay on, whether they are, or as much as fits.
    fn label(&self, mc: &Play, effect: Effect) -> String {
        let name = mc.i18n.get(effect.key()).to_string();
        if !Self::available(mc) {
            return name;
        }
        let Some(on) = Self::is_on(mc, effect) else { return name };
        let full = format!("{name}: {}", mc.i18n.get(if on { "options.on" } else { "options.off" }));
        if mc.font.width(&full) <= self.effect_width() - 8 {
            return full;
        }
        // Too long with its state: green while on.
        if on { format!("\u{a7}a{name}") } else { name }
    }

    /// How wide the effects' buttons are: as wide as three of them side by side leave room for, up to 120.
    fn effect_width(&self) -> i32 {
        ((self.base.width - 16) / 3 - 4).clamp(80, 120)
    }

    /// Whether an effect that stays on is on; `None` for one that happens once.
    fn is_on(mc: &Play, effect: Effect) -> Option<bool> {
        let level = &mc.level.as_ref()?.level;
        let sky = &mc.sky_effects;
        match effect {
            Effect::FastTime => Some(level.day_time_speed > 1),
            Effect::HoldTime => Some(level.fixed_day_time >= 0),
            Effect::Mist => Some(sky.forced_mist >= 0.0),
            Effect::Aurora => Some(sky.forced_aurora >= 0.0),
            Effect::Rainbow => Some(sky.forced_wetness >= 0.0),
            _ => None,
        }
    }

    fn apply(&mut self, mc: &mut Play, effect: Effect) {
        if let Some(world) = effect.world_effect() {
            if let Some(c) = &mc.connection {
                c.send(ServerboundPacket::Effect { effect: world });
            }
            return;
        }
        let sky = &mut mc.sky_effects;
        match effect {
            Effect::Mist => {
                sky.forced_mist = if sky.forced_mist >= 0.0 { -1.0 } else { 1.0 };
                sky.changed = true;
            }
            Effect::Aurora => {
                sky.forced_aurora = if sky.forced_aurora >= 0.0 { -1.0 } else { 1.0 };
                sky.changed = true;
            }
            Effect::Rainbow => {
                // Wet, as after rain; the rainbow comes out where the sun is up and no rain falls.
                sky.forced_wetness = if sky.forced_wetness >= 0.0 { -1.0 } else { 0.6 };
                sky.changed = true;
            }
            Effect::ShootingStar => sky.shooting_stars.push(self.random.next_long()),
            Effect::Particles => {
                let Some((x, y, z, yaw)) = mc.player_ref().map(|p| (p.x, p.y, p.z, p.y_rot)) else { return };
                // Where things are put down: ahead of the player, along the ground.
                let yaw = yaw * std::f32::consts::PI / 180.0;
                let (ax, az) = (-pc_core::mth::sin(yaw) as f64, pc_core::mth::cos(yaw) as f64);
                self.spray(mc, x + ax * 4.0, y, z + az * 4.0);
            }
            _ => {}
        }
    }

    /// A ring of every kind of particle that hangs in the air, at eye height.
    fn spray(&mut self, mc: &mut Play, x: f64, y: f64, z: f64) {
        let kinds = [
            "flame",
            "smoke",
            "largesmoke",
            "portal",
            "reddust",
            "explode",
            "note",
            "heart",
            "snowballpoof",
            "lava",
            "splash",
            "slime",
        ];
        let Some(cl) = &mut mc.level else { return };
        let r = &mut self.random;
        for (k, kind) in kinds.iter().enumerate() {
            let angle = k as f64 * std::f64::consts::PI * 2.0 / kinds.len() as f64;
            let px = x + angle.cos() * 1.5;
            let pz = z + angle.sin() * 1.5;
            for _ in 0..8 {
                let (gx, gy, gz) = (r.next_gaussian(), r.next_gaussian(), r.next_gaussian());
                let (xa, ya, za) =
                    (r.next_gaussian() * 0.02, 0.05 + r.next_float() as f64 * 0.05, r.next_gaussian() * 0.02);
                cl.level.add_particle(kind, px + gx * 0.15, y + gy * 0.15, pz + gz * 0.15, xa, ya, za);
            }
        }
    }

    fn columns(&self) -> i32 {
        ((self.base.width - 16) / SLOT).clamp(1, 16)
    }

    /// Clear of the hotbar, the hearts and the armour over it at the bottom of the screen.
    fn rows(&self) -> i32 {
        ((self.base.height - 44 - ITEMS_TOP) / SLOT).max(1)
    }

    fn grid_left(&self) -> i32 {
        (self.base.width - self.columns() * SLOT) / 2
    }

    fn item_pages(&self) -> i32 {
        let per_page = self.columns() * self.rows();
        ((CATALOGUE.len() as i32 + per_page - 1) / per_page).max(1)
    }

    /// The item under a point of the screen on the items page, as an index into the catalogue; -1 for none.
    fn item_at(&self, page: i32, x: i32, y: i32) -> i32 {
        let column = (x - self.grid_left()).div_euclid(SLOT);
        let row = (y - ITEMS_TOP).div_euclid(SLOT);
        if column < 0 || column >= self.columns() || row < 0 || row >= self.rows() {
            return -1;
        }
        let index = (page * self.rows() + row) * self.columns() + column;
        if index < CATALOGUE.len() as i32 { index } else { -1 }
    }

    /// `give(kind, one)`: a full stack of a block or item, or just one, for the inventory (the server drops what does
    /// not fit).
    fn give(mc: &mut Play, kind: &ItemStack, one: bool) {
        let count = if one { 1 } else { items().get(kind.id).map_or(64, |i| i.get_max_stack_size()) };
        if let Some(c) = &mc.connection {
            c.send(ServerboundPacket::GiveItem { item: NetItem::new(kind.id, count, kind.get_aux_value()) });
        }
        mc.sounds.push(SoundCall::Ui { name: "random.pop".into(), volume: 0.2, pitch: 1.0 });
    }

    fn render_items(&self, mc: &Play, g: &mut GuiGraphics<'_>, xm: i32, ym: i32) {
        let page = mc.effects_tabs.item_page;
        let (left, columns, rows) = (self.grid_left(), self.columns(), self.rows());
        let first = page * columns * rows;
        let count = (CATALOGUE.len() as i32 - first).clamp(0, columns * rows);
        for i in 0..count {
            let (x, y) = (left + i % columns * SLOT, ITEMS_TOP + i / columns * SLOT);
            self.base.gc.fill(g, x, y, x + 16, y + 16, 0x60000000);
        }
        let hovered = self.item_at(page, xm, ym);
        if hovered >= 0 {
            let i = hovered - first;
            let (x, y) = (left + i % columns * SLOT, ITEMS_TOP + i / columns * SLOT);
            self.base.gc.fill(g, x, y, x + 16, y + 16, 0x80FFFFFFu32 as i32);
        }
        g.push_matrix();
        g.rotate(120.0, 1.0, 0.0, 0.0);
        g.lighting_on();
        g.pop_matrix();
        g.enable_depth_test();
        for i in 0..count {
            let item = &CATALOGUE[(first + i) as usize];
            g.render_gui_item(Some(item), left + i % columns * SLOT, ITEMS_TOP + i / columns * SLOT);
        }
        g.lighting_off();
        g.disable_lighting();
        g.disable_depth_test();
        if Self::available(mc) {
            let hint = mc.i18n.get("effects.giveHint");
            self.base.gc.draw_centered_string(g, hint, self.base.width / 2, 46, 0xA0A0A0);
        }
    }

    /// The name of the block or item under the mouse, beside it.
    fn render_item_name(&self, mc: &Play, g: &mut GuiGraphics<'_>, xm: i32, ym: i32) {
        let index = self.item_at(mc.effects_tabs.item_page, xm, ym);
        if index < 0 {
            return;
        }
        let id = CATALOGUE[index as usize].get_description_id().unwrap_or_default();
        let name = chat_screen::java_trim(mc.i18n.get_element_name(&id));
        if name.is_empty() {
            return;
        }
        let mut x = xm + 12;
        let y = ym - 12;
        let w = g.font.width(&name);
        if x + w + 3 > self.base.width {
            x = self.base.width - w - 3;
        }
        self.base.gc.fill_gradient(g, x - 3, y - 3, x + w + 3, y + 8 + 3, -1073741824, -1073741824);
        g.draw_shadow(&name, x, y, -1);
    }
}

impl Screen for EffectsScreen {
    crate::screen_base!();

    fn kind(&self) -> Option<play::Screen> {
        Some(play::Screen::Effects)
    }

    fn is_pause_screen(&self) -> bool {
        false
    }

    fn init(&mut self, mc: &mut Play) {
        self.base.buttons.clear();
        let pages = self.item_pages();
        let tabs = &mut mc.effects_tabs;
        tabs.item_page = tabs.item_page.min(pages - 1).max(0);
        let (tab, item_page) = (tabs.tab, tabs.item_page);
        let mut items_label = mc.i18n.get("effects.tab.items").to_string();
        if tab == TAB_ITEMS {
            items_label = format!("{items_label} {}/{pages}", item_page + 1);
        }
        let w = self.base.width;
        let mut effects = Button::sized(TAB_EFFECTS, w / 2 - 100, 20, 98, 20, mc.i18n.get("effects.tab.effects"));
        let mut items = Button::sized(TAB_ITEMS, w / 2 + 2, 20, 98, 20, items_label);
        effects.active = tab != TAB_EFFECTS;
        items.active = tab != TAB_ITEMS;
        self.base.buttons.push(effects);
        self.base.buttons.push(items);
        if tab == TAB_EFFECTS {
            let bw = self.effect_width();
            let left = w / 2 - (3 * bw + 8) / 2;
            for (i, &effect) in Effect::ALL.iter().enumerate() {
                let i = i as i32;
                let label = self.label(mc, effect);
                let mut button =
                    Button::sized(FIRST_EFFECT + i, left + i % 3 * (bw + 4), TOP + i / 3 * 22, bw, 20, label);
                button.active = Self::available(mc);
                self.base.buttons.push(button);
            }
        } else {
            // The pages are turned beside the tabs, at the ends of the grid, all clear of the hotbar below.
            let left = self.grid_left();
            let right = left + self.columns() * SLOT;
            let mut previous = Button::sized(PREVIOUS, left, 20, 20, 20, "<");
            let mut next = Button::sized(NEXT, right - 20, 20, 20, 20, ">");
            previous.active = item_page > 0;
            next.active = item_page < pages - 1;
            self.base.buttons.push(previous);
            self.base.buttons.push(next);
        }
    }

    fn button_clicked(&mut self, mc: &mut Play, button: usize) {
        let id = self.base.buttons[button].id;
        if id == TAB_EFFECTS || id == TAB_ITEMS {
            mc.effects_tabs.tab = id;
            self.init(mc);
        } else if id == PREVIOUS || id == NEXT {
            mc.effects_tabs.item_page += if id == NEXT { 1 } else { -1 };
            self.init(mc);
        } else if id >= FIRST_EFFECT && Self::available(mc) {
            if let Some(&effect) = Effect::ALL.get((id - FIRST_EFFECT) as usize) {
                self.apply(mc, effect);
            }
            self.init(mc);
        }
    }

    fn key_pressed(&mut self, mc: &mut Play, _ch: char, key: i32) {
        if key == keys::KEY_ESCAPE || key == mc.options.key(crate::options::Options::KEY_EFFECTS) {
            mc.open_screen(None);
            mc.grab_mouse();
        }
    }

    fn mouse_clicked(&mut self, mc: &mut Play, x: i32, y: i32, button_num: i32) {
        for i in screen::screen_mouse_clicked(&mut self.base, mc, x, y, button_num) {
            self.button_clicked(mc, i);
        }
        if mc.effects_tabs.tab == TAB_ITEMS && Self::available(mc) && (button_num == 0 || button_num == 1) {
            let index = self.item_at(mc.effects_tabs.item_page, x, y);
            if index >= 0 {
                Self::give(mc, &CATALOGUE[index as usize], button_num == 1);
            }
        }
    }

    fn render(&mut self, mc: &mut Play, g: &mut GuiGraphics<'_>, xm: i32, ym: i32, _a: f32) {
        // Light enough to see the world through, so that what is tried out shows.
        let (w, h) = (self.base.width, self.base.height);
        self.base.gc.fill_gradient(g, 0, 0, w, h, 0x50101010, 0x80101010u32 as i32);
        self.base.gc.draw_centered_string(g, mc.i18n.get("effects.title"), w / 2, 8, 0xFFFFFF);
        if !Self::available(mc) {
            self.base.gc.draw_centered_string(g, mc.i18n.get("effects.unavailable"), w / 2, h - 14, 0xFF8080);
        }
        let items = mc.effects_tabs.tab == TAB_ITEMS;
        if items {
            self.render_items(mc, g, xm, ym);
        }
        screen::screen_render(&mut self.base, mc, g, xm, ym);
        if items {
            self.render_item_name(mc, g, xm, ym);
        }
    }
}
