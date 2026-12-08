//! `TexturePackSelectScreen`: the texture packs in the game folder's `texturepacks/`, each with its icon and its two
//! lines, the selected one framed (Java: `net.minecraft.client.skins.TexturePackSelectScreen`).
//!
//! A click selects a pack: the options save its name and the textures are read again, from it first
//! ([`crate::options::Options::request_texture_reload`]). The folder is listed again every second, so that a zip
//! dropped in shows up. "Open texture pack folder" opens it in the system's file manager.
//!
//! The game's own look shows the language's name and description for it, as PrimeCraft's Java did.

use super::screen::{self, Screen, ScreenBase};
use super::scrolled_selection_list::{ListItems, ScrolledSelectionList};
use super::select_world_screen::render_list_background;
use super::small_button::small_button;
use super::{GuiGraphics, tr};
use crate::game::play::Play;
use pc_assets::texture_pack::TexturePackRepository;
use pc_render::textures::TextureId;
use pc_world::locale::I18n;
use std::collections::HashMap;
use std::path::PathBuf;

/// See the module docs.
#[derive(Debug)]
pub struct TexturePackSelectScreen {
    base: ScreenBase,
    last_screen: Option<Box<dyn Screen>>,
    /// `updateIn`: ticks until the folder is listed again.
    update_in: i32,
    /// `instructions`: the folder, which "Open texture pack folder" opens.
    instructions: Option<PathBuf>,
    pack_list: ScrolledSelectionList,
}

impl TexturePackSelectScreen {
    /// `new TexturePackSelectScreen(lastScreen)`.
    pub fn new(last_screen: Option<Box<dyn Screen>>) -> Self {
        TexturePackSelectScreen {
            base: ScreenBase::default(),
            last_screen,
            update_in: -1,
            instructions: None,
            pack_list: ScrolledSelectionList::new(0, 0, 32, 0, 36),
        }
    }

    /// The list of packs, as init made it.
    pub fn list(&self) -> &ScrolledSelectionList {
        &self.pack_list
    }
}

/// The list's rows: the game's texture packs (`TexturePackSelectionList`).
struct PackItems<'a> {
    skins: &'a mut TexturePackRepository,
    icons: &'a mut HashMap<String, TextureId>,
    i18n: &'a I18n,
    width: i32,
    height: i32,
    has_level: bool,
    /// A row was clicked: the textures are read again.
    selected: bool,
}

/// The key a pack's icon is kept under: its id, or the game's own look's.
fn icon_key(pack: &pc_assets::texture_pack::TexturePack) -> String {
    pack.id().map_or_else(|| "default".to_string(), str::to_string)
}

impl ListItems for PackItems<'_> {
    fn get_number_of_items(&self) -> i32 {
        self.skins.len() as i32
    }

    fn select_item(&mut self, item: i32, _double_click: bool) {
        self.skins.select_skin(item as usize);
        self.selected = true;
    }

    fn is_selected_item(&self, item: i32) -> bool {
        self.skins.is_selected(item as usize)
    }

    fn get_max_position(&self, _list: &ScrolledSelectionList) -> i32 {
        self.get_number_of_items() * 36
    }

    fn render_background(&mut self, g: &mut GuiGraphics<'_>) {
        render_list_background(g, self.width, self.height, self.has_level);
    }

    fn render_item(&mut self, g: &mut GuiGraphics<'_>, i: i32, x: i32, y: i32, h: i32) {
        let all = self.skins.get_all();
        let Some(skin) = all.get(i as usize) else { return };
        // `skin.bindTexture(minecraft)`: its icon, uploaded once, or the unknown pack's picture.
        match skin.icon() {
            Some(icon) => {
                if let Some(gpu) = g.gpu() {
                    let key = icon_key(skin);
                    let id = *self.icons.entry(key).or_insert_with(|| gpu.textures.get_texture(icon.clone()));
                    gpu.textures.bind(gpu.rs, id);
                }
            }
            None => g.bind_texture("/gui/unknown_pack.png"),
        }
        if let Some(gpu) = g.gpu() {
            let (rs, t) = (&mut *gpu.rs, &mut *gpu.t);
            rs.color(1.0, 1.0, 1.0, 1.0);
            let (x, y, h) = (x as f64, y as f64, h as f64);
            t.begin();
            t.color_rgb(16777215);
            t.vertex_uv(x, y + h, 0.0, 0.0, 1.0);
            t.vertex_uv(x + 32.0, y + h, 0.0, 1.0, 1.0);
            t.vertex_uv(x + 32.0, y, 0.0, 1.0, 0.0);
            t.vertex_uv(x, y, 0.0, 0.0, 0.0);
            t.end(rs);
        }
        // The built-in pack's name and description are the game's own text, so they follow the language.
        let built_in = skin.is_default();
        let name = if built_in { self.i18n.get("texturePack.default.name") } else { skin.name() };
        let desc1 = if built_in { Some(self.i18n.get("texturePack.default.desc")) } else { skin.desc1() };
        let gc = super::gui_component::GuiComponent::default();
        gc.draw_string(g, name, x + 32 + 2, y + 1, 16777215);
        // Java's font drew nothing for a missing line.
        if let Some(desc1) = desc1 {
            gc.draw_string(g, desc1, x + 32 + 2, y + 12, 8421504);
        }
        if let Some(desc2) = skin.desc2() {
            gc.draw_string(g, desc2, x + 32 + 2, y + 12 + 10, 8421504);
        }
    }
}

/// Opens `folder` in the system's file manager (`Desktop.getDesktop().open(folder)`), making it first.
fn open_folder(folder: &std::path::Path) -> std::io::Result<()> {
    std::fs::create_dir_all(folder)?;
    let program = if cfg!(windows) {
        "explorer"
    } else if cfg!(target_os = "macos") {
        "open"
    } else {
        "xdg-open"
    };
    std::process::Command::new(program).arg(folder).spawn().map(|_| ())
}

impl Screen for TexturePackSelectScreen {
    crate::screen_base!();

    fn init(&mut self, mc: &mut Play) {
        let (w, h) = (self.base.width, self.base.height);
        self.base.buttons.push(small_button(5, w / 2 - 154, h - 48, tr(mc, "texturePack.openFolder")));
        self.base.buttons.push(small_button(6, w / 2 + 4, h - 48, tr(mc, "gui.done")));
        if let Some(skins) = &mut mc.skins {
            skins.update_list();
        }
        self.instructions = mc.skins.as_ref().and_then(|s| s.folder()).map(|f| f.to_path_buf());
        self.pack_list = ScrolledSelectionList::new(w, h, 32, h - 55 + 4, 36);
        self.pack_list.init(&self.base.buttons, 7, 8);
    }

    fn button_clicked(&mut self, mc: &mut Play, button: usize) {
        let button = &self.base.buttons[button];
        if !button.active {
            return;
        }
        match button.id {
            5 => {
                // Without a game folder there is no folder to open.
                if let Some(folder) = &self.instructions
                    && let Err(e) = open_folder(folder)
                {
                    tracing::warn!("Cannot open {}: {e}", folder.display());
                }
            }
            6 => {
                mc.options.request_texture_reload();
                mc.open_screen(self.last_screen.take());
            }
            _ => {
                let has_level = mc.level.is_some();
                let (Some(skins), i18n) = (&mut mc.skins, &mc.i18n) else { return };
                let items = PackItems {
                    skins,
                    icons: &mut mc.texture_pack_icons,
                    i18n,
                    width: self.base.width,
                    height: self.base.height,
                    has_level,
                    selected: false,
                };
                self.pack_list.button_clicked(&items, button);
            }
        }
    }

    fn render(&mut self, mc: &mut Play, g: &mut GuiGraphics<'_>, xm: i32, ym: i32, _a: f32) {
        let has_level = mc.level.is_some();
        let now_ms = std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).map_or(0, |d| d.as_millis());
        let mouse_down = mc.mouse_down[0];
        let mut selected = false;
        if let Some(skins) = &mut mc.skins {
            let mut items = PackItems {
                skins,
                icons: &mut mc.texture_pack_icons,
                i18n: &mc.i18n,
                width: self.base.width,
                height: self.base.height,
                has_level,
                selected: false,
            };
            self.pack_list.render(&mut items, g, mouse_down, xm, ym, now_ms as i64);
            selected = items.selected;
            if self.update_in <= 0 {
                items.skins.update_list();
                self.update_in += 20;
            }
        }
        if selected {
            // `selectSkin` saved the chosen pack's name; `textures.reloadAll()`.
            if let Some(skins) = &mc.skins {
                mc.options.skin = skins.chosen_skin_name().to_string();
            }
            mc.options.save();
            mc.options.request_texture_reload();
        }
        let (w, h) = (self.base.width, self.base.height);
        self.base.gc.draw_centered_string(g, &tr(mc, "texturePack.title"), w / 2, 16, 16777215);
        self.base.gc.draw_centered_string(g, &tr(mc, "texturePack.folderInfo"), w / 2 - 77, h - 26, 8421504);
        screen::screen_render(&mut self.base, mc, g, xm, ym);
    }

    fn tick(&mut self, _mc: &mut Play) {
        self.update_in -= 1;
    }
}
