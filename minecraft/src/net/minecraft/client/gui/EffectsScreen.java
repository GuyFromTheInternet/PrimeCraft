package net.minecraft.client.gui;

import java.util.ArrayList;
import java.util.List;
import java.util.Random;
import net.minecraft.client.Lighting;
import net.minecraft.client.locale.Language;
import net.minecraft.client.player.LocalPlayer;
import net.minecraft.client.renderer.Atmosphere;
import net.minecraft.client.renderer.entity.ItemRenderer;
import net.minecraft.client.renderer.gpu.RenderSystem;
import net.minecraft.locale.I18n;
import net.minecraft.world.entity.Lightning;
import net.minecraft.world.entity.item.ItemEntity;
import net.minecraft.world.entity.item.Minecart;
import net.minecraft.world.entity.item.PrimedTnt;
import net.minecraft.world.entity.monster.Creeper;
import net.minecraft.world.entity.monster.Zombie;
import net.minecraft.world.entity.projectile.Fireball;
import net.minecraft.world.item.Item;
import net.minecraft.world.item.ItemInstance;
import net.minecraft.world.level.Level;
import net.minecraft.world.level.storage.LevelData;
import net.minecraft.world.level.tile.Tile;
import net.minecraft.world.phys.Vec3;
import org.lwjgl.glfw.GLFW;
import util.Mth;

/**
 * The effects screen (P by default), for trying out the weather and the light without waiting for them, and for taking
 * any block or item. One page sets the time of day, runs the clock twenty times as fast or holds it, brings rain, a
 * thunderstorm or a stroke of lightning, the morning mist, the aurora, a rainbow or a shooting star, and puts down
 * what lights the world as it moves: lit TNT, a fireball, a burning zombie, a creeper, a lit minecart, a dropped torch,
 * a spray of particles. The other holds every block and item, a stack for a click and one for a right click.
 *
 * <p>The world goes on behind it. Only in a world of one's own: a server keeps its own time, weather and inventories.
 */
public class EffectsScreen extends Screen {
    private static final int TAB_EFFECTS = 0;
    private static final int TAB_ITEMS = 1;
    private static final int PREVIOUS = 2;
    private static final int NEXT = 3;
    /** The first button id of the effects, one each in their order. */
    private static final int FIRST_EFFECT = 100;
    /** How much faster the clock runs with fast time on. */
    private static final int FAST = 20;
    private static final int SLOT = 18;
    /** Where the effects' buttons start, and the items, under the line of help over them. */
    private static final int TOP = 46;
    private static final int ITEMS_TOP = 58;
    private static final ItemRenderer itemRenderer = new ItemRenderer();
    /**
     * Blocks that are not had as items of their own (water and lava, beds, doors, signs, crops, cake and the like stand
     * in the world only, and their items are something else), and are left out of the items.
     */
    private static final int[] PLACED_ONLY = {8, 9, 10, 11, 26, 34, 36, 51, 55, 59, 62, 63, 64, 68, 71, 74, 75, 83, 90, 92, 93, 94};
    /** Every block and item, each kind of each once; made when first wanted. */
    private static List<ItemInstance> catalogue;
    // Which page is shown, and which page of the items: kept from one opening to the next.
    private static int tab = TAB_EFFECTS;
    private static int itemPage;
    private final Random random = new Random();

    private enum Effect {
        SUNRISE("effects.sunrise"),
        NOON("effects.noon"),
        SUNSET("effects.sunset"),
        MIDNIGHT("effects.midnight"),
        MOON("effects.moon"),
        FAST_TIME("effects.fastTime"),
        HOLD_TIME("effects.holdTime"),
        CLEAR("effects.clear"),
        RAIN("effects.rain"),
        THUNDER("effects.thunder"),
        LIGHTNING("effects.lightning"),
        MIST("effects.mist"),
        AURORA("effects.aurora"),
        RAINBOW("effects.rainbow"),
        SHOOTING_STAR("effects.shootingStar"),
        TNT("effects.tnt"),
        FIREBALL("effects.fireball"),
        BURNING_ZOMBIE("effects.burningZombie"),
        CREEPER("effects.creeper"),
        MINECART("effects.minecart"),
        TORCH("effects.torch"),
        PARTICLES("effects.particles"),
        CLEAR_INVENTORY("effects.clearInventory");

        final String key;

        Effect(String key) {
            this.key = key;
        }
    }

    public boolean isPauseScreen() {
        return false;
    }

    private boolean available() {
        return !this.minecraft.isOnline() && this.minecraft.level != null && this.minecraft.player != null;
    }

    public void init() {
        this.buttons.clear();
        itemPage = Math.max(0, Math.min(itemPage, this.itemPages() - 1));
        String itemsLabel = I18n.get("effects.tab.items");
        if (tab == TAB_ITEMS) {
            itemsLabel = itemsLabel + " " + (itemPage + 1) + "/" + this.itemPages();
        }

        Button effects = new Button(TAB_EFFECTS, this.width / 2 - 100, 20, 98, 20, I18n.get("effects.tab.effects"));
        Button items = new Button(TAB_ITEMS, this.width / 2 + 2, 20, 98, 20, itemsLabel);
        effects.active = tab != TAB_EFFECTS;
        items.active = tab != TAB_ITEMS;
        this.buttons.add(effects);
        this.buttons.add(items);
        if (tab == TAB_EFFECTS) {
            Effect[] all = Effect.values();
            int w = this.effectWidth();
            int left = this.width / 2 - (3 * w + 8) / 2;
            for (int i = 0; i < all.length; i++) {
                Button button = new Button(FIRST_EFFECT + i, left + i % 3 * (w + 4), TOP + i / 3 * 22, w, 20, this.label(all[i]));
                button.active = this.available();
                this.buttons.add(button);
            }
        } else {
            // The pages are turned beside the tabs, at the ends of the grid, all clear of the hotbar below.
            int pages = this.itemPages();
            int left = this.gridLeft();
            int right = left + this.columns() * SLOT;
            Button previous = new Button(PREVIOUS, left, 20, 20, 20, "<");
            Button next = new Button(NEXT, right - 20, 20, 20, 20, ">");
            previous.active = itemPage > 0;
            next.active = itemPage < pages - 1;
            this.buttons.add(previous);
            this.buttons.add(next);
        }
    }

    /** An effect's button text: for those that stay on, whether they are, or as much as fits. */
    private String label(Effect effect) {
        String name = I18n.get(effect.key);
        if (!this.available()) {
            return name;
        }

        Boolean on = this.isOn(effect);
        if (on == null) {
            return name;
        }

        String full = name + ": " + I18n.get(on ? "options.on" : "options.off");
        if (this.font.width(full) <= this.effectWidth() - 8) {
            return full;
        }

        // Too long with its state: green while on.
        return on ? "\u00a7a" + name : name;
    }

    /** How wide the effects' buttons are: as wide as three of them side by side leave room for, up to 120. */
    private int effectWidth() {
        return Math.max(80, Math.min(120, (this.width - 16) / 3 - 4));
    }

    /** Whether an effect that stays on is on; null for one that happens once. */
    private Boolean isOn(Effect effect) {
        Level level = this.minecraft.level;
        Atmosphere atmosphere = this.minecraft.gameRenderer.atmosphere;
        switch (effect) {
            case FAST_TIME:
                return level.dayTimeSpeed > 1;
            case HOLD_TIME:
                return level.fixedDayTime >= 0L;
            case MIST:
                return atmosphere.forcedMist >= 0.0F;
            case AURORA:
                return atmosphere.forcedAurora >= 0.0F;
            case RAINBOW:
                return atmosphere.forcedWetness >= 0.0F;
            default:
                return null;
        }
    }

    protected void buttonClicked(Button button) {
        if (button.id == TAB_EFFECTS || button.id == TAB_ITEMS) {
            tab = button.id;
            this.init();
        } else if (button.id == PREVIOUS || button.id == NEXT) {
            itemPage += button.id == NEXT ? 1 : -1;
            this.init();
        } else if (button.id >= FIRST_EFFECT && this.available()) {
            this.apply(Effect.values()[button.id - FIRST_EFFECT]);
            this.init();
        }
    }

    protected void keyPressed(char eventCharacter, int eventKey) {
        if (eventKey == GLFW.GLFW_KEY_ESCAPE || eventKey == this.minecraft.options.keyEffects.key) {
            this.minecraft.setScreen(null);
            this.minecraft.grabMouse();
        }
    }

    private void apply(Effect effect) {
        Level level = this.minecraft.level;
        LocalPlayer player = this.minecraft.player;
        Atmosphere atmosphere = this.minecraft.gameRenderer.atmosphere;
        // Where things are put down: ahead of the player, along the ground.
        float yaw = player.yRot * (float) Math.PI / 180.0F;
        double ax = -Mth.sin(yaw);
        double az = Mth.cos(yaw);
        switch (effect) {
            case SUNRISE:
                this.setDayTime(level, 23000L);
                break;
            case NOON:
                this.setDayTime(level, 6000L);
                break;
            case SUNSET:
                this.setDayTime(level, 12000L);
                break;
            case MIDNIGHT:
                this.setDayTime(level, 18000L);
                break;
            case MOON:
                // The same time of day a day on, with the moon a phase on.
                level.setTime(level.getTime() + 24000L);
                break;
            case FAST_TIME:
                level.dayTimeSpeed = level.dayTimeSpeed > 1 ? 1 : FAST;
                break;
            case HOLD_TIME:
                if (level.fixedDayTime >= 0L) {
                    // Let go, the clock goes on from the time shown.
                    long now = level.getTime();
                    long time = now - now % 24000L + level.fixedDayTime;
                    level.setTime(time < now ? time + 24000L : time);
                    level.fixedDayTime = -1L;
                } else {
                    level.fixedDayTime = level.getTime() % 24000L;
                }

                level.updateSkyDarken();
                break;
            case CLEAR:
                this.setWeather(level, false, false);
                break;
            case RAIN:
                this.setWeather(level, true, false);
                break;
            case THUNDER:
                this.setWeather(level, true, true);
                break;
            case LIGHTNING: {
                int x = Mth.floor(player.x + ax * 12.0);
                int z = Mth.floor(player.z + az * 12.0);
                level.addLevelEntity(new Lightning(level, x + 0.5, level.getTopSolidBlock(x, z), z + 0.5));
                break;
            }
            case MIST:
                atmosphere.forcedMist = atmosphere.forcedMist >= 0.0F ? -1.0F : 1.0F;
                atmosphere.applyForced();
                break;
            case AURORA:
                atmosphere.forcedAurora = atmosphere.forcedAurora >= 0.0F ? -1.0F : 1.0F;
                atmosphere.applyForced();
                break;
            case RAINBOW:
                // Wet, as after rain; the rainbow comes out where the sun is up and no rain falls.
                atmosphere.forcedWetness = atmosphere.forcedWetness >= 0.0F ? -1.0F : 0.6F;
                atmosphere.applyForced();
                break;
            case SHOOTING_STAR:
                atmosphere.addShootingStar(this.random.nextLong(), 0.0F);
                break;
            case TNT: {
                double x = player.x + ax * 5.0;
                double z = player.z + az * 5.0;
                level.addEntity(new PrimedTnt(level, x, this.ground(level, x, z), z));
                break;
            }
            case FIREBALL: {
                Vec3 look = player.getViewVector(1.0F);
                level.addEntity(new Fireball(level, player.x + look.x * 2.0, player.y + look.y * 2.0, player.z + look.z * 2.0, look.x, look.y, look.z));
                break;
            }
            case BURNING_ZOMBIE: {
                double x = player.x + ax * 5.0;
                double z = player.z + az * 5.0;
                Zombie zombie = new Zombie(level);
                zombie.moveTo(x, this.ground(level, x, z), z, player.yRot + 180.0F, 0.0F);
                zombie.onFire = 600;
                level.addEntity(zombie);
                break;
            }
            case CREEPER: {
                double x = player.x + ax * 7.0;
                double z = player.z + az * 7.0;
                Creeper creeper = new Creeper(level);
                creeper.moveTo(x, this.ground(level, x, z), z, player.yRot + 180.0F, 0.0F);
                level.addEntity(creeper);
                break;
            }
            case MINECART: {
                double x = player.x + ax * 4.0;
                double z = player.z + az * 4.0;
                Minecart cart = new Minecart(level, x, this.ground(level, x, z), z, 2);
                cart.fuel = 3600;
                level.addEntity(cart);
                break;
            }
            case TORCH: {
                double x = player.x + ax * 3.0;
                double z = player.z + az * 3.0;
                ItemEntity torch = new ItemEntity(level, x, this.ground(level, x, z) + 0.5, z, new ItemInstance(Tile.torch));
                torch.throwTime = 40;
                level.addEntity(torch);
                break;
            }
            case PARTICLES:
                this.spray(level, player.x + ax * 4.0, player.y, player.z + az * 4.0);
                break;
            case CLEAR_INVENTORY:
                for (int i = 0; i < player.inventory.items.length; i++) {
                    player.inventory.items[i] = null;
                }

                for (int i = 0; i < player.inventory.armor.length; i++) {
                    player.inventory.armor[i] = null;
                }

                break;
        }
    }

    /** Moves the clock on to the next time it is this time of day, or holds the time there if it is held. */
    private void setDayTime(Level level, long timeOfDay) {
        if (level.fixedDayTime >= 0L) {
            level.fixedDayTime = timeOfDay;
        } else {
            long now = level.getTime();
            long time = now - now % 24000L + timeOfDay;
            level.setTime(time < now ? time + 24000L : time);
        }

        level.updateSkyDarken();
    }

    /** Sets the weather in, for some ten to twenty minutes; it comes in and goes out as it does by itself. */
    private void setWeather(Level level, boolean rain, boolean thunder) {
        LevelData data = level.getLevelData();
        data.setRaining(rain);
        data.setThundering(thunder);
        data.setRainTime(12000 + this.random.nextInt(12000));
        data.setThunderTime(12000 + this.random.nextInt(12000));
    }

    /** The height of the ground at a place near the player: the first block down from a little over their feet. */
    private double ground(Level level, double x, double z) {
        int bx = Mth.floor(x);
        int bz = Mth.floor(z);
        int y = Mth.floor(this.minecraft.player.bb.y0) + 3;
        for (int i = 0; i < 16 && y > 1 && !level.isSolidTile(bx, y - 1, bz); i++) {
            y--;
        }

        return y;
    }

    /** A ring of every kind of particle that hangs in the air, at eye height. */
    private void spray(Level level, double x, double y, double z) {
        String[] kinds = {"flame", "smoke", "largesmoke", "portal", "reddust", "explode", "note", "heart", "snowballpoof", "lava", "splash", "slime"};
        for (int k = 0; k < kinds.length; k++) {
            double angle = k * Math.PI * 2.0 / kinds.length;
            double px = x + Math.cos(angle) * 1.5;
            double pz = z + Math.sin(angle) * 1.5;
            for (int i = 0; i < 8; i++) {
                level.addParticle(
                    kinds[k],
                    px + this.random.nextGaussian() * 0.15,
                    y + this.random.nextGaussian() * 0.15,
                    pz + this.random.nextGaussian() * 0.15,
                    this.random.nextGaussian() * 0.02,
                    0.05 + this.random.nextFloat() * 0.05,
                    this.random.nextGaussian() * 0.02
                );
            }
        }
    }

    private static List<ItemInstance> catalogue() {
        if (catalogue == null) {
            catalogue = new ArrayList<>();
            for (int id = 1; id < Item.items.length; id++) {
                if (Item.items[id] == null || id < 256 && (Tile.tiles[id] == null || isPlacedOnly(id))) {
                    continue;
                }

                int kinds = kinds(id);
                for (int data = 0; data < kinds; data++) {
                    catalogue.add(new ItemInstance(id, 1, data));
                }
            }
        }

        return catalogue;
    }

    private static boolean isPlacedOnly(int id) {
        for (int placed : PLACED_ONLY) {
            if (placed == id) {
                return true;
            }
        }

        return false;
    }

    /** How many kinds of a block or item there are, told apart by their data. */
    private static int kinds(int id) {
        switch (id) {
            case 6: // saplings: oak, spruce, birch
            case 17: // logs
            case 18: // leaves
            case 31: // dead shrub, tall grass, fern
                return 3;
            case 43: // double and single slabs: stone, sandstone, wooden, cobblestone
            case 44:
                return 4;
            case 35: // wool
            case 351: // dyes
                return 16;
            case 263: // coal, charcoal
                return 2;
            default:
                return 1;
        }
    }

    private int columns() {
        return Math.max(1, Math.min(16, (this.width - 16) / SLOT));
    }

    private int rows() {
        // Clear of the hotbar, the hearts and the armour over it at the bottom of the screen.
        return Math.max(1, (this.height - 44 - ITEMS_TOP) / SLOT);
    }

    private int gridLeft() {
        return (this.width - this.columns() * SLOT) / 2;
    }

    private int itemPages() {
        int perPage = this.columns() * this.rows();
        return Math.max(1, (catalogue().size() + perPage - 1) / perPage);
    }

    /** The item under a point of the screen on the items page, as an index into the catalogue; -1 for none. */
    private int itemAt(int x, int y) {
        int column = Math.floorDiv(x - this.gridLeft(), SLOT);
        int row = Math.floorDiv(y - ITEMS_TOP, SLOT);
        if (column < 0 || column >= this.columns() || row < 0 || row >= this.rows()) {
            return -1;
        }

        int index = (itemPage * this.rows() + row) * this.columns() + column;
        return index < catalogue().size() ? index : -1;
    }

    protected void mouseClicked(int x, int y, int buttonNum) {
        super.mouseClicked(x, y, buttonNum);
        if (tab == TAB_ITEMS && this.available() && (buttonNum == 0 || buttonNum == 1)) {
            int index = this.itemAt(x, y);
            if (index >= 0) {
                this.give(catalogue().get(index), buttonNum == 1);
            }
        }
    }

    /** Puts a full stack of a block or item, or just one, into the inventory, and drops what does not fit. */
    private void give(ItemInstance kind, boolean one) {
        LocalPlayer player = this.minecraft.player;
        ItemInstance stack = new ItemInstance(kind.id, one ? 1 : Item.items[kind.id].getMaxStackSize(), kind.getAuxValue());
        player.inventory.add(stack);
        if (stack.count > 0) {
            player.drop(stack);
        }

        this.minecraft.soundEngine.playUI("random.pop", 0.2F, 1.0F);
    }

    public void render(int xm, int ym, float a) {
        // Light enough to see the world through, so that what is tried out shows.
        this.fillGradient(0, 0, this.width, this.height, 0x50101010, 0x80101010);
        this.drawCenteredString(this.font, I18n.get("effects.title"), this.width / 2, 8, 0xFFFFFF);
        if (!this.available()) {
            this.drawCenteredString(this.font, I18n.get("effects.unavailable"), this.width / 2, this.height - 14, 0xFF8080);
        }

        if (tab == TAB_ITEMS) {
            this.renderItems(xm, ym);
        }

        super.render(xm, ym, a);
        if (tab == TAB_ITEMS) {
            this.renderItemName(xm, ym);
        }
    }

    private void renderItems(int xm, int ym) {
        List<ItemInstance> all = catalogue();
        int left = this.gridLeft();
        int columns = this.columns();
        int rows = this.rows();
        int first = itemPage * columns * rows;
        for (int i = 0; i < columns * rows && first + i < all.size(); i++) {
            int x = left + i % columns * SLOT;
            int y = ITEMS_TOP + i / columns * SLOT;
            this.fill(x, y, x + 16, y + 16, 0x60000000);
        }

        int hovered = this.itemAt(xm, ym);
        if (hovered >= 0) {
            int i = hovered - first;
            int x = left + i % columns * SLOT;
            int y = ITEMS_TOP + i / columns * SLOT;
            this.fill(x, y, x + 16, y + 16, 0x80FFFFFF);
        }

        RenderSystem.pushMatrix();
        RenderSystem.rotate(120.0F, 1.0F, 0.0F, 0.0F);
        Lighting.turnOn();
        RenderSystem.popMatrix();
        RenderSystem.enableDepthTest();
        for (int i = 0; i < columns * rows && first + i < all.size(); i++) {
            itemRenderer.renderGuiItem(this.font, this.minecraft.textures, all.get(first + i), left + i % columns * SLOT, ITEMS_TOP + i / columns * SLOT);
        }

        Lighting.turnOff();
        RenderSystem.disableLighting();
        RenderSystem.disableDepthTest();
        if (this.available()) {
            this.drawCenteredString(this.font, I18n.get("effects.giveHint"), this.width / 2, 46, 0xA0A0A0);
        }
    }

    /** The name of the block or item under the mouse, beside it. */
    private void renderItemName(int xm, int ym) {
        int index = this.itemAt(xm, ym);
        if (index < 0) {
            return;
        }

        String name = ("" + Language.getInstance().getElementName(catalogue().get(index).getDescriptionId())).trim();
        if (name.length() > 0) {
            int x = xm + 12;
            int y = ym - 12;
            int w = this.font.width(name);
            if (x + w + 3 > this.width) {
                x = this.width - w - 3;
            }

            this.fillGradient(x - 3, y - 3, x + w + 3, y + 8 + 3, -1073741824, -1073741824);
            this.font.drawShadow(name, x, y, -1);
        }
    }
}
