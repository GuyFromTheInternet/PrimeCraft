import java.awt.image.BufferedImage;
import java.io.ByteArrayOutputStream;
import java.io.File;
import java.io.FileInputStream;
import java.io.FileOutputStream;
import java.io.IOException;
import java.io.InputStream;
import java.io.OutputStream;
import java.util.ArrayList;
import java.util.Collections;
import java.util.HashSet;
import java.util.LinkedHashMap;
import java.util.List;
import java.util.Map;
import java.util.Set;
import java.util.zip.ZipEntry;
import java.util.zip.ZipFile;
import java.util.zip.ZipOutputStream;
import javax.imageio.ImageIO;

/**
 * Cuts the old sprite sheets (terrain.png, gui/items.png, particles.png, gui/gui.png, gui/icons.png, art/kz.png and
 * the smaller ones) into the individual texture files the game now loads, one file per texture.
 *
 * <pre>
 * java TextureSplitter.java &lt;source&gt; &lt;output dir&gt;
 *     source is a directory, jar or zip laid out like the old game resources (for example minecraft.jar). Every
 *     sheet found in it is cut into &lt;output dir&gt;/textures/...
 *
 * java TextureSplitter.java --pack &lt;old pack.zip&gt; &lt;new pack.zip&gt;
 *     Converts a texture pack made for the old sheets: the new pack has everything the old one has, except that each
 *     sheet is replaced by the files cut from it. Files the old pack already has at a new path are kept as they are.
 * </pre>
 *
 * Works at any resolution: coordinates are scaled by how much wider a sheet is than the original.
 */
public final class TextureSplitter {
    private static final String BLOCKS = "textures/blocks/";
    private static final String ITEMS = "textures/items/";
    private static final String PARTICLES = "textures/particle/";
    private static final String SPRITES = "textures/gui/sprites/";
    private static final List<Sheet> SHEETS = new ArrayList<>();

    static {
        Sheet terrain = sheet("terrain.png", 256);
        Object[][] blocks = {
            {"grass_top", 0}, {"stone", 1}, {"dirt", 2}, {"grass_side", 3}, {"planks_oak", 4},
            {"stone_slab_side", 5}, {"stone_slab_top", 6}, {"brick", 7}, {"tnt_side", 8}, {"tnt_top", 9},
            {"tnt_bottom", 10}, {"web", 11}, {"flower_rose", 12}, {"flower_dandelion", 13}, {"portal", 14},
            {"sapling_oak", 15},
            {"cobblestone", 16}, {"bedrock", 17}, {"sand", 18}, {"gravel", 19}, {"log_oak", 20},
            {"log_oak_top", 21}, {"log_spruce_top", 21}, {"log_birch_top", 21}, {"iron_block", 22}, {"gold_block", 23},
            {"diamond_block", 24}, {"chest_top", 25}, {"chest_side", 26}, {"chest_front", 27}, {"mushroom_red", 28},
            {"mushroom_brown", 29}, {"fire_layer_0", 31},
            {"gold_ore", 32}, {"iron_ore", 33}, {"coal_ore", 34}, {"bookshelf", 35}, {"cobblestone_mossy", 36},
            {"obsidian", 37}, {"grass_side_overlay", 38}, {"tallgrass", 39}, {"chest_double_front_left", 41},
            {"chest_double_front_right", 42}, {"crafting_table_top", 43}, {"furnace_front_off", 44},
            {"furnace_side", 45}, {"dispenser_front", 46}, {"fire_layer_1", 47},
            {"sponge", 48}, {"glass", 49}, {"diamond_ore", 50}, {"redstone_ore", 51}, {"leaves_oak", 52},
            {"leaves_birch", 52}, {"leaves_oak_opaque", 53}, {"leaves_birch_opaque", 53}, {"deadbush", 55}, {"fern", 56},
            {"chest_double_back_left", 57}, {"chest_double_back_right", 58}, {"crafting_table_side", 59},
            {"crafting_table_front", 60}, {"furnace_front_on", 61}, {"furnace_top", 62}, {"sapling_spruce", 63},
            {"wool_colored_white", 64}, {"mob_spawner", 65}, {"snow", 66}, {"ice", 67}, {"grass_side_snowed", 68},
            {"cactus_top", 69}, {"cactus_side", 70}, {"cactus_bottom", 71}, {"clay", 72}, {"reeds", 73},
            {"jukebox_side", 74}, {"noteblock", 74}, {"jukebox_top", 75}, {"sapling_birch", 79},
            {"torch_on", 80}, {"door_wood_upper", 81}, {"door_iron_upper", 82}, {"ladder", 83}, {"trapdoor", 84},
            {"farmland_wet", 86}, {"farmland_dry", 87}, {"wheat_stage_0", 88}, {"wheat_stage_1", 89},
            {"wheat_stage_2", 90}, {"wheat_stage_3", 91}, {"wheat_stage_4", 92}, {"wheat_stage_5", 93},
            {"wheat_stage_6", 94}, {"wheat_stage_7", 95},
            {"lever", 96}, {"door_wood_lower", 97}, {"door_iron_lower", 98}, {"redstone_torch_on", 99},
            {"pumpkin_top", 102}, {"netherrack", 103}, {"soul_sand", 104}, {"glowstone", 105},
            {"piston_top_sticky", 106}, {"piston_top_normal", 107}, {"piston_side", 108}, {"piston_bottom", 109},
            {"piston_inner", 110},
            {"rail_normal_turned", 112}, {"wool_colored_black", 113}, {"wool_colored_gray", 114},
            {"redstone_torch_off", 115}, {"log_spruce", 116}, {"log_birch", 117}, {"pumpkin_side", 118},
            {"pumpkin_face_off", 119}, {"pumpkin_face_on", 120}, {"cake_top", 121}, {"cake_side", 122},
            {"cake_inner", 123}, {"cake_bottom", 124},
            {"rail_normal", 128}, {"wool_colored_red", 129}, {"wool_colored_pink", 130}, {"repeater_off", 131},
            {"leaves_spruce", 132}, {"leaves_spruce_opaque", 133}, {"bed_feet_top", 134}, {"bed_head_top", 135},
            {"lapis_block", 144}, {"wool_colored_green", 145}, {"wool_colored_lime", 146}, {"repeater_on", 147},
            {"bed_feet_end", 149}, {"bed_feet_side", 150}, {"bed_head_side", 151}, {"bed_head_end", 152},
            {"lapis_ore", 160}, {"wool_colored_brown", 161}, {"wool_colored_yellow", 162}, {"rail_golden", 163},
            {"redstone_dust_cross", 164}, {"redstone_dust_line", 165},
            {"sandstone_top", 176}, {"wool_colored_blue", 177}, {"wool_colored_light_blue", 178},
            {"rail_golden_powered", 179}, {"redstone_dust_cross_overlay", 180}, {"redstone_dust_line_overlay", 181},
            {"sandstone_normal", 192}, {"wool_colored_purple", 193}, {"wool_colored_magenta", 194},
            {"rail_detector", 195}, {"water_still", 205}, {"sandstone_bottom", 208}, {"wool_colored_cyan", 209},
            {"wool_colored_orange", 210}, {"wool_colored_silver", 225}, {"lava_still", 237},
            {"destroy_stage_0", 240}, {"destroy_stage_1", 241}, {"destroy_stage_2", 242}, {"destroy_stage_3", 243},
            {"destroy_stage_4", 244}, {"destroy_stage_5", 245}, {"destroy_stage_6", 246}, {"destroy_stage_7", 247},
            {"destroy_stage_8", 248}, {"destroy_stage_9", 249},
        };
        for (Object[] block : blocks) {
            terrain.cell(BLOCKS + block[0], (Integer)block[1], 16);
        }

        // The flowing liquids span 2x2 cells.
        terrain.part(BLOCKS + "water_flow", 206 % 16 * 16, 206 / 16 * 16, 32, 32);
        terrain.part(BLOCKS + "lava_flow", 238 % 16 * 16, 238 / 16 * 16, 32, 32);

        Sheet items = sheet("gui/items.png", 256);
        Object[][] itemIcons = {
            {"leather_helmet", 0}, {"chainmail_helmet", 1}, {"iron_helmet", 2}, {"diamond_helmet", 3}, {"gold_helmet", 4},
            {"flint_and_steel", 5}, {"flint", 6}, {"coal", 7}, {"string", 8}, {"seeds_wheat", 9}, {"apple", 10},
            {"apple_golden", 11}, {"egg", 12}, {"sugar", 13}, {"snowball", 14},
            {"leather_chestplate", 16}, {"chainmail_chestplate", 17}, {"iron_chestplate", 18}, {"diamond_chestplate", 19},
            {"gold_chestplate", 20}, {"bow", 21}, {"brick", 22}, {"iron_ingot", 23}, {"feather", 24}, {"wheat", 25},
            {"painting", 26}, {"reeds", 27}, {"bone", 28}, {"cake", 29}, {"slimeball", 30},
            {"leather_leggings", 32}, {"chainmail_leggings", 33}, {"iron_leggings", 34}, {"diamond_leggings", 35},
            {"gold_leggings", 36}, {"arrow", 37}, {"gold_ingot", 39}, {"gunpowder", 40}, {"bread", 41}, {"sign", 42},
            {"door_wood", 43}, {"door_iron", 44}, {"bed", 45},
            {"leather_boots", 48}, {"chainmail_boots", 49}, {"iron_boots", 50}, {"diamond_boots", 51}, {"gold_boots", 52},
            {"stick", 53}, {"compass", 54}, {"diamond", 55}, {"redstone_dust", 56}, {"clay_ball", 57}, {"paper", 58},
            {"book_normal", 59}, {"map_filled", 60},
            {"wood_sword", 64}, {"stone_sword", 65}, {"iron_sword", 66}, {"diamond_sword", 67}, {"gold_sword", 68},
            {"fishing_rod_uncast", 69}, {"clock", 70}, {"bowl", 71}, {"mushroom_stew", 72}, {"glowstone_dust", 73},
            {"bucket_empty", 74}, {"bucket_water", 75}, {"bucket_lava", 76}, {"bucket_milk", 77},
            {"wood_shovel", 80}, {"stone_shovel", 81}, {"iron_shovel", 82}, {"diamond_shovel", 83}, {"gold_shovel", 84},
            {"fishing_rod_cast", 85}, {"repeater", 86}, {"porkchop_raw", 87}, {"porkchop_cooked", 88}, {"fish_raw", 89},
            {"fish_cooked", 90}, {"cookie", 92}, {"shears", 93},
            {"wood_pickaxe", 96}, {"stone_pickaxe", 97}, {"iron_pickaxe", 98}, {"diamond_pickaxe", 99},
            {"gold_pickaxe", 100}, {"leather", 103}, {"saddle", 104},
            {"wood_axe", 112}, {"stone_axe", 113}, {"iron_axe", 114}, {"diamond_axe", 115}, {"gold_axe", 116},
            {"wood_hoe", 128}, {"stone_hoe", 129}, {"iron_hoe", 130}, {"diamond_hoe", 131}, {"gold_hoe", 132},
            {"minecart_normal", 135}, {"boat", 136}, {"minecart_chest", 151}, {"minecart_furnace", 167},
            {"record_13", 240}, {"record_cat", 241},
        };
        for (Object[] item : itemIcons) {
            items.cell(ITEMS + item[0], (Integer)item[1], 16);
        }

        // Dyes: column 14 holds aux values 0-7, column 15 holds 8-15.
        String[] dyeColors = {
            "black", "red", "green", "brown", "blue", "purple", "cyan", "silver", "gray", "pink", "lime", "yellow", "light_blue", "magenta", "orange", "white"
        };
        for (int aux = 0; aux < 16; aux++) {
            items.cell(ITEMS + "dye_powder_" + dyeColors[aux], 78 + aux % 8 * 16 + aux / 8, 16);
        }

        Sheet particles = sheet("particles.png", 128);
        for (int i = 0; i < 8; i++) {
            particles.cell(PARTICLES + "generic_" + i, i, 8);
        }

        // splash_4 is blank in the original sheet; splash particles can still show it.
        for (int i = 0; i < 5; i++) {
            particles.cell(PARTICLES + "splash_" + i, 19 + i, 8);
        }

        particles.cell(PARTICLES + "bubble", 32, 8);
        particles.cell(PARTICLES + "fishing_hook", 33, 8);
        particles.cell(PARTICLES + "flame", 48, 8);
        particles.cell(PARTICLES + "lava", 49, 8);
        particles.cell(PARTICLES + "note", 64, 8);
        particles.cell(PARTICLES + "heart", 80, 8);

        Sheet gui = sheet("gui/gui.png", 256);
        gui.part(SPRITES + "hud/hotbar", 0, 0, 182, 22);
        gui.part(SPRITES + "hud/hotbar_selection", 0, 22, 24, 24);
        gui.part(SPRITES + "widget/button_disabled", 0, 46, 200, 20);
        gui.part(SPRITES + "widget/button", 0, 66, 200, 20);
        gui.part(SPRITES + "widget/button_highlighted", 0, 86, 200, 20);

        Sheet icons = sheet("gui/icons.png", 256);
        icons.part(SPRITES + "hud/crosshair", 0, 0, 16, 16);
        icons.part(SPRITES + "hud/heart/container", 16, 0, 9, 9);
        icons.part(SPRITES + "hud/heart/container_blinking", 25, 0, 9, 9);
        icons.part(SPRITES + "hud/heart/full", 52, 0, 9, 9);
        icons.part(SPRITES + "hud/heart/half", 61, 0, 9, 9);
        icons.part(SPRITES + "hud/heart/full_blinking", 70, 0, 9, 9);
        icons.part(SPRITES + "hud/heart/half_blinking", 79, 0, 9, 9);
        icons.part(SPRITES + "hud/armor_empty", 16, 9, 9, 9);
        icons.part(SPRITES + "hud/armor_half", 25, 9, 9, 9);
        icons.part(SPRITES + "hud/armor_full", 34, 9, 9, 9);
        icons.part(SPRITES + "hud/air", 16, 18, 9, 9);
        icons.part(SPRITES + "hud/air_bursting", 25, 18, 9, 9);

        Sheet paintings = sheet("art/kz.png", 256);
        Object[][] motives = {
            {"kebab", 0, 0, 16, 16}, {"aztec", 16, 0, 16, 16}, {"alban", 32, 0, 16, 16}, {"aztec2", 48, 0, 16, 16},
            {"bomb", 64, 0, 16, 16}, {"plant", 80, 0, 16, 16}, {"wasteland", 96, 0, 16, 16},
            {"pool", 0, 32, 32, 16}, {"courbet", 32, 32, 32, 16}, {"sea", 64, 32, 32, 16}, {"sunset", 96, 32, 32, 16},
            {"creebet", 128, 32, 32, 16}, {"wanderer", 0, 64, 16, 32}, {"graham", 16, 64, 16, 32},
            {"match", 0, 128, 32, 32}, {"bust", 32, 128, 32, 32}, {"stage", 64, 128, 32, 32}, {"void", 96, 128, 32, 32},
            {"skull_and_roses", 128, 128, 32, 32}, {"fighters", 0, 96, 64, 32}, {"pointer", 0, 192, 64, 64},
            {"pigscene", 64, 192, 64, 64}, {"burning_skull", 128, 192, 64, 64}, {"skeleton", 192, 64, 64, 48},
            {"donkey_kong", 192, 112, 64, 48}, {"back", 192, 0, 16, 16},
        };
        for (Object[] m : motives) {
            paintings.part("textures/painting/" + m[0], (Integer)m[1], (Integer)m[2], (Integer)m[3], (Integer)m[4]);
        }

        Sheet mapIcons = sheet("misc/mapicons.png", 32);
        String[] markers = {"player", "frame", "red_marker", "blue_marker", "target_x"};
        for (int i = 0; i < markers.length; i++) {
            mapIcons.cell("textures/map/decorations/" + markers[i], i, 8);
        }

        Sheet achievement = sheet("achievement/bg.png", 256);
        achievement.part("textures/gui/achievement/window", 0, 0, 256, 202);
        achievement.part(SPRITES + "achievement/frame", 0, 202, 26, 26);
        achievement.part(SPRITES + "achievement/frame_special", 26, 202, 26, 26);
        achievement.part(SPRITES + "achievement/toast", 96, 202, 160, 32);

        Sheet slot = sheet("gui/slot.png", 128);
        slot.part(SPRITES + "statistics/slot", 0, 0, 18, 18);
        slot.part(SPRITES + "statistics/header", 0, 18, 18, 18);
        slot.part(SPRITES + "statistics/sort_down", 18, 0, 18, 18);
        slot.part(SPRITES + "statistics/sort_up", 36, 0, 18, 18);
        slot.part(SPRITES + "statistics/item_crafted", 18, 18, 18, 18);
        slot.part(SPRITES + "statistics/item_used", 36, 18, 18, 18);
        slot.part(SPRITES + "statistics/block_mined", 54, 18, 18, 18);
        slot.part(SPRITES + "statistics/item_broken", 72, 18, 18, 18);

        Sheet furnace = sheet("gui/furnace.png", 256);
        furnace.part("textures/gui/container/furnace", 0, 0, 176, 166);
        furnace.part(SPRITES + "container/furnace/lit_progress", 176, 0, 14, 14);
        furnace.part(SPRITES + "container/furnace/burn_progress", 176, 14, 24, 16);

        sheet("gui/particles.png", 256).part(SPRITES + "screen_particle", 40, 0, 8, 8);

        // The logo was stored as its left and right halves one above the other.
        Sheet logo = sheet("title/mclogo.png", 256);
        logo.parts.add(new Part("textures/gui/title/minecraft", 310, 44, new int[]{0, 0, 155, 44, 0, 0, 0, 45, 155, 44, 155, 0}));

        Set<String> seen = new HashSet<>();
        for (Sheet sheet : SHEETS) {
            for (Part part : sheet.parts) {
                if (!seen.add(part.out)) {
                    throw new IllegalStateException("Two textures are written to " + part.out);
                }
            }
        }
    }

    public static void main(String[] args) throws IOException {
        if (args.length == 2 && !args[0].startsWith("--")) {
            split(new File(args[0]), new File(args[1]));
        } else if (args.length == 3 && args[0].equals("--pack")) {
            convertPack(new File(args[1]), new File(args[2]));
        } else {
            System.err.println("Usage: java TextureSplitter.java <source dir, jar or zip> <output dir>");
            System.err.println("       java TextureSplitter.java --pack <old pack.zip> <new pack.zip>");
            System.exit(1);
        }
    }

    private static void split(File source, File outDir) throws IOException {
        int written = 0;
        try (Source in = Source.open(source)) {
            for (Sheet sheet : SHEETS) {
                BufferedImage image = in.read(sheet.path);
                if (image == null) {
                    System.out.println("No " + sheet.path + " in " + source + ", skipped");
                    continue;
                }

                for (Part part : sheet.parts) {
                    File file = new File(outDir, part.out + ".png");
                    File dir = file.getParentFile();
                    if (!dir.isDirectory() && !dir.mkdirs()) {
                        throw new IOException("Cannot create " + dir);
                    }

                    ImageIO.write(part.cut(image, sheet.width), "png", file);
                    written++;
                }
            }
        }

        System.out.println("Wrote " + written + " textures under " + outDir);
    }

    private static void convertPack(File in, File out) throws IOException {
        if (in.getCanonicalFile().equals(out.getCanonicalFile())) {
            throw new IOException("The converted pack must be written to a different file");
        }

        try (ZipFile pack = new ZipFile(in); ZipOutputStream zip = new ZipOutputStream(new FileOutputStream(out))) {
            Map<String, Sheet> sheets = new LinkedHashMap<>();
            for (Sheet sheet : SHEETS) {
                if (pack.getEntry(sheet.path) != null) {
                    sheets.put(sheet.path, sheet);
                }
            }

            for (ZipEntry entry : Collections.list(pack.entries())) {
                if (sheets.containsKey(entry.getName())) {
                    continue;
                }

                zip.putNextEntry(new ZipEntry(entry.getName()));
                try (InputStream data = pack.getInputStream(entry)) {
                    copy(data, zip);
                }

                zip.closeEntry();
            }

            int cut = 0;
            int kept = 0;
            for (Sheet sheet : sheets.values()) {
                BufferedImage image = read(pack.getInputStream(pack.getEntry(sheet.path)), in + "!/" + sheet.path);
                for (Part part : sheet.parts) {
                    String name = part.out + ".png";
                    if (pack.getEntry(name) != null) {
                        kept++;
                        continue;
                    }

                    ByteArrayOutputStream png = new ByteArrayOutputStream();
                    ImageIO.write(part.cut(image, sheet.width), "png", png);
                    zip.putNextEntry(new ZipEntry(name));
                    png.writeTo(zip);
                    zip.closeEntry();
                    cut++;
                }
            }

            System.out.println(
                "Converted " + in + " to " + out + ": " + sheets.size() + " sheets " + sheets.keySet() + " cut into " + cut + " textures"
                    + (kept > 0 ? ", " + kept + " textures already in the pack kept as they were" : "")
            );
        }
    }

    private static BufferedImage read(InputStream in, String what) throws IOException {
        try (InputStream stream = in) {
            BufferedImage image = ImageIO.read(stream);
            if (image == null) {
                throw new IOException(what + " is not an image");
            }

            return image;
        }
    }

    private static void copy(InputStream in, OutputStream out) throws IOException {
        byte[] buffer = new byte[8192];
        for (int n; (n = in.read(buffer)) > 0; ) {
            out.write(buffer, 0, n);
        }
    }

    private static Sheet sheet(String path, int width) {
        Sheet sheet = new Sheet(path, width);
        SHEETS.add(sheet);
        return sheet;
    }

    /** An old sheet: its path, how wide the original is, and what is cut out of it. */
    private static final class Sheet {
        final String path;
        final int width;
        final List<Part> parts = new ArrayList<>();

        Sheet(String path, int width) {
            this.path = path;
            this.width = width;
        }

        /** The {@code index}th {@code size}x{@code size} cell, counting left to right, then top to bottom. */
        void cell(String out, int index, int size) {
            int perRow = this.width / size;
            this.part(out, index % perRow * size, index / perRow * size, size, size);
        }

        void part(String out, int x, int y, int w, int h) {
            this.parts.add(new Part(out, w, h, new int[]{x, y, w, h, 0, 0}));
        }
    }

    /**
     * One output texture, {@code w} by {@code h} in original pixels, assembled from pieces of a sheet: each piece is
     * (source x, source y, width, height, target x, target y), also in original pixels.
     */
    private static final class Part {
        final String out;
        final int w;
        final int h;
        final int[] pieces;

        Part(String out, int w, int h, int[] pieces) {
            this.out = out;
            this.w = w;
            this.h = h;
            this.pieces = pieces;
        }

        BufferedImage cut(BufferedImage sheet, int originalWidth) {
            int scaleNum = sheet.getWidth();
            BufferedImage result = new BufferedImage(this.w * scaleNum / originalWidth, this.h * scaleNum / originalWidth, BufferedImage.TYPE_INT_ARGB);
            for (int i = 0; i < this.pieces.length; i += 6) {
                int sx = this.pieces[i] * scaleNum / originalWidth;
                int sy = this.pieces[i + 1] * scaleNum / originalWidth;
                int pw = this.pieces[i + 2] * scaleNum / originalWidth;
                int ph = this.pieces[i + 3] * scaleNum / originalWidth;
                int tx = this.pieces[i + 4] * scaleNum / originalWidth;
                int ty = this.pieces[i + 5] * scaleNum / originalWidth;
                int[] argb = sheet.getRGB(sx, sy, pw, ph, null, 0, pw);
                result.setRGB(tx, ty, pw, ph, argb, 0, pw);
            }

            return result;
        }
    }

    /** Old resources to read sheets from: a directory, or a zip or jar file. */
    private abstract static class Source implements AutoCloseable {
        abstract BufferedImage read(String path) throws IOException;

        @Override
        public void close() throws IOException {
        }

        static Source open(File file) throws IOException {
            if (file.isDirectory()) {
                return new Source() {
                    BufferedImage read(String path) throws IOException {
                        File f = new File(file, path);
                        return f.isFile() ? TextureSplitter.read(new FileInputStream(f), f.toString()) : null;
                    }
                };
            }

            ZipFile zip = new ZipFile(file);
            return new Source() {
                BufferedImage read(String path) throws IOException {
                    ZipEntry entry = zip.getEntry(path);
                    return entry == null ? null : TextureSplitter.read(zip.getInputStream(entry), file + "!/" + path);
                }

                @Override
                public void close() throws IOException {
                    zip.close();
                }
            };
        }
    }
}
