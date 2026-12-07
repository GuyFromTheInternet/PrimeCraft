import java.lang.reflect.Field;
import java.util.ArrayList;
import java.util.List;
import java.util.Random;
import java.util.TreeMap;
import com.mojang.nbt.CompoundTag;
import net.minecraft.world.CompoundContainer;
import net.minecraft.world.SimpleContainer;
import net.minecraft.world.entity.Entity;
import net.minecraft.world.entity.EntityIO;
import net.minecraft.world.entity.Mob;
import net.minecraft.world.entity.animal.Pig;
import net.minecraft.world.entity.animal.Sheep;
import net.minecraft.world.entity.item.ItemEntity;
import net.minecraft.world.entity.player.Player;
import net.minecraft.world.inventory.AbstractContainerMenu;
import net.minecraft.world.inventory.ContainerMenu;
import net.minecraft.world.inventory.CraftingContainer;
import net.minecraft.world.inventory.CraftingMenu;
import net.minecraft.world.inventory.FurnaceMenu;
import net.minecraft.world.inventory.TrapMenu;
import net.minecraft.world.item.Item;
import net.minecraft.world.item.ItemInstance;
import net.minecraft.world.item.MapItem;
import net.minecraft.world.item.crafting.FurnaceRecipes;
import net.minecraft.world.item.crafting.Recipes;
import net.minecraft.world.item.crafting.Recipy;
import net.minecraft.world.item.crafting.ShapedRecipy;
import net.minecraft.world.item.crafting.ShapelessRecipy;
import net.minecraft.world.level.Level;
import net.minecraft.world.level.chunk.ChunkSource;
import net.minecraft.world.level.chunk.LevelChunk;
import net.minecraft.world.level.dimension.Dimension;
import net.minecraft.world.level.storage.MapSavedData;
import net.minecraft.world.level.storage.MemoryLevelStorage;
import net.minecraft.world.level.tile.Tile;
import net.minecraft.world.level.tile.entity.DispenserTileEntity;
import net.minecraft.world.level.tile.entity.FurnaceTileEntity;

/**
 * Prints reference data for pc-world's item parity tests (crates/world/tests/item_parity.rs), from the Java game's
 * classes. It uses EntityRef.java's headless level, terrain and player (the launcher compiles that file too), and
 * draws randoms as an exact run does: the agent seeds the entity randoms and Math.random (build it as
 * agent/EntityRefAgent.java says), and Item.random is set here as util.Randoms.create(0x4954454D) seeds it.
 *
 *   JAVA="C:/Program Files/Java/jdk-25/bin/java.exe"
 *   CP="D:/Downoloads/MinecraftMod/minecraft/bin;target/entityref/agent.jar"
 *   RUN=("$JAVA" -javaagent:target/entityref/agent.jar -cp "$CP" tools/java-ref/ItemRef.java)
 *   "${RUN[@]}" recipes | gzip -9n > crates/world/tests/data/item_recipes.txt.gz
 *   "${RUN[@]}" clicks | gzip -9n > crates/world/tests/data/item_clicks.txt.gz
 *   "${RUN[@]}" uses | gzip -9n > crates/world/tests/data/item_uses.txt.gz
 *   "${RUN[@]}" maps | gzip -9n > crates/world/tests/data/item_maps.txt.gz
 *   "${RUN[@]}" bench
 *
 * Keep this file ASCII. A stack is `id:count:aux`, and `-` is none.
 *
 * recipes: every recipe in Recipes' order (`shaped w h items = result` or `shapeless items = result`), the furnace
 * recipes by input id, then sampled grids (`grid w h cells = index result`): each recipe laid out whole in 2 x 2 and
 * 3 x 3 grids at random places, mirrored or not, with random aux values where any will do; the same with one cell
 * taken away, added, changed or given another aux value; and random grids, of anything or of one recipe's
 * ingredients. The index is the first recipe that matches (-1 for none), and the result is getItemFor's.
 *
 * clicks: each menu (the player's inventory, the workbench, a chest, a double chest, a furnace and a dispenser) is
 * filled (`put` lines), clicked by a script and then at random (`click slot button shift = returned`), and closed
 * (`removed`). After each, `state` is the carried stack and every slot's, and `drop` each item entity added.
 *
 * uses: actions on EntityRef's test terrain by a player holding a stack in slot 0 (`give`, `at`, `set`, `useon`,
 * `use`, `mob`, `interact`, `hurt`); a word after an action's own only names it. After each, every block changed in the play area (`b`), each entity added (`e`),
 * the target mob's saved NBT (`nbt`), the player's health, fishing hook and inventory.
 *
 * maps: maps made by crafting and held by a walking player while two others carry copies, on a terrain of patches of
 * water, sand, grass, stone, snow, leaves, glass and lava, at scales 0 and 1, and in the Nether. The markers after
 * each player's map ticks (`t tick player ...`), then the colours, the viewers' dirty columns and the saved tag; then
 * tags of odd sizes loaded and saved again.
 *
 * bench: Recipes.getItemFor on a full 3 x 3 grid that matches nothing and on one that matches (nine diamonds).
 */
public class ItemRef {
    static final StringBuilder out = new StringBuilder();

    static String st(ItemInstance i) {
        return i == null ? "-" : i.id + ":" + i.count + ":" + i.getAuxValue();
    }

    static void itemRandom() throws Exception {
        Field f = Item.class.getDeclaredField("random");
        f.setAccessible(true);
        f.set(null, new Random(EntityRef.mix(0x4954454DL)));
    }

    static Object field(Object o, Class<?> c, String name) throws Exception {
        Field f = c.getDeclaredField(name);
        f.setAccessible(true);
        return f.get(o);
    }

    // ---- Recipes ---------------------------------------------------------------------------------------------------

    static class NoMenu extends AbstractContainerMenu {
        public boolean stillValid(Player player) {
            return true;
        }
    }

    static int matching(CraftingContainer grid) {
        List<Recipy> rs = Recipes.getInstance().getRecipes();
        for (int i = 0; i < rs.size(); i++) {
            if (rs.get(i).matches(grid)) {
                return i;
            }
        }
        return -1;
    }

    static ItemInstance concrete(ItemInstance src, Random r) {
        int aux = src.getAuxValue() == -1 ? r.nextInt(4) : src.getAuxValue();
        return new ItemInstance(src.id, 1 + r.nextInt(3), aux);
    }

    /** A recipe laid out whole in a w x h grid, or null if it does not fit. */
    static ItemInstance[] layout(Recipy recipe, int w, int h, Random r) throws Exception {
        ItemInstance[] grid = new ItemInstance[w * h];
        if (recipe instanceof ShapedRecipy s) {
            int rw = (Integer) field(s, ShapedRecipy.class, "width");
            int rh = (Integer) field(s, ShapedRecipy.class, "height");
            ItemInstance[] items = (ItemInstance[]) field(s, ShapedRecipy.class, "recipeItems");
            if (rw > w || rh > h) {
                return null;
            }
            int ox = r.nextInt(w - rw + 1);
            int oy = r.nextInt(h - rh + 1);
            boolean mirror = r.nextBoolean();
            for (int y = 0; y < rh; y++) {
                for (int x = 0; x < rw; x++) {
                    ItemInstance src = items[x + y * rw];
                    if (src != null) {
                        int dx = mirror ? rw - 1 - x : x;
                        grid[ox + dx + (oy + y) * w] = concrete(src, r);
                    }
                }
            }
        } else {
            @SuppressWarnings("unchecked")
            List<ItemInstance> ings = (List<ItemInstance>) field(recipe, ShapelessRecipy.class, "ingredients");
            if (ings.size() > w * h) {
                return null;
            }
            List<Integer> cells = new ArrayList<>();
            for (int i = 0; i < w * h; i++) {
                cells.add(i);
            }
            java.util.Collections.shuffle(cells, r);
            for (int i = 0; i < ings.size(); i++) {
                grid[cells.get(i)] = concrete(ings.get(i), r);
            }
        }
        return grid;
    }

    static List<ItemInstance> ingredients(Recipy recipe) throws Exception {
        List<ItemInstance> list = new ArrayList<>();
        if (recipe instanceof ShapedRecipy s) {
            for (ItemInstance i : (ItemInstance[]) field(s, ShapedRecipy.class, "recipeItems")) {
                if (i != null) {
                    list.add(i);
                }
            }
        } else {
            @SuppressWarnings("unchecked")
            List<ItemInstance> ings = (List<ItemInstance>) field(recipe, ShapelessRecipy.class, "ingredients");
            list.addAll(ings);
        }
        return list;
    }

    static void grid(int w, int h, ItemInstance[] cells) {
        CraftingContainer grid = new CraftingContainer(new NoMenu(), w, h);
        for (int i = 0; i < cells.length; i++) {
            grid.setItem(i, cells[i]);
        }
        out.append("grid ").append(w).append(' ').append(h);
        for (ItemInstance c : cells) {
            out.append(' ').append(st(c));
        }
        int index = matching(grid);
        out.append(" = ").append(index).append(' ').append(st(Recipes.getInstance().getItemFor(grid))).append('\n');
    }

    static int nonNull(ItemInstance[] cells, Random r, boolean wantNull) {
        List<Integer> found = new ArrayList<>();
        for (int i = 0; i < cells.length; i++) {
            if ((cells[i] == null) == wantNull) {
                found.add(i);
            }
        }
        return found.isEmpty() ? -1 : found.get(r.nextInt(found.size()));
    }

    static void recipes() throws Exception {
        List<Recipy> rs = Recipes.getInstance().getRecipes();
        out.append("recipes ").append(rs.size()).append('\n');
        List<ItemInstance> pool = new ArrayList<>();
        for (Recipy recipe : rs) {
            if (recipe instanceof ShapedRecipy s) {
                int w = (Integer) field(s, ShapedRecipy.class, "width");
                int h = (Integer) field(s, ShapedRecipy.class, "height");
                out.append("shaped ").append(w).append(' ').append(h);
            } else {
                out.append("shapeless");
            }
            for (ItemInstance i : recipe instanceof ShapedRecipy s
                    ? (ItemInstance[]) field(s, ShapedRecipy.class, "recipeItems")
                    : ingredients(recipe).toArray(new ItemInstance[0])) {
                out.append(' ').append(st(i));
                if (i != null && pool.stream().noneMatch(p -> p.id == i.id && p.getAuxValue() == i.getAuxValue())) {
                    pool.add(i);
                }
            }
            out.append(" = ").append(st(recipe.getResult())).append(' ').append(recipe.size()).append('\n');
        }
        for (int extra : new int[]{2, 3, 7, 46, 81, 256, 276, 344, 358}) {
            pool.add(new ItemInstance(extra, 1, 0));
        }
        TreeMap<Integer, ItemInstance> furnace = new TreeMap<>(FurnaceRecipes.getInstance().getRecipes());
        for (var e : furnace.entrySet()) {
            out.append("furnace ").append(e.getKey()).append(' ').append(st(e.getValue())).append('\n');
        }

        Random r = new Random(606L);
        for (Recipy recipe : rs) {
            for (int size = 2; size <= 3; size++) {
                for (int k = 0; k < 3; k++) {
                    ItemInstance[] cells = layout(recipe, size, size, r);
                    if (cells != null) {
                        grid(size, size, cells);
                    }
                }
                for (int k = 0; k < 4; k++) {
                    ItemInstance[] cells = layout(recipe, size, size, r);
                    if (cells == null) {
                        continue;
                    }
                    int i;
                    switch (k) {
                        case 0 -> {
                            i = nonNull(cells, r, false);
                            if (i >= 0) {
                                cells[i] = null;
                            }
                        }
                        case 1 -> {
                            i = nonNull(cells, r, true);
                            if (i >= 0) {
                                cells[i] = concrete(pool.get(r.nextInt(pool.size())), r);
                            }
                        }
                        case 2 -> {
                            i = nonNull(cells, r, false);
                            if (i >= 0) {
                                cells[i] = concrete(pool.get(r.nextInt(pool.size())), r);
                            }
                        }
                        default -> {
                            i = nonNull(cells, r, false);
                            if (i >= 0) {
                                cells[i] = new ItemInstance(cells[i].id, cells[i].count, cells[i].getAuxValue() + 1);
                            }
                        }
                    }
                    grid(size, size, cells);
                }
            }
        }
        for (int k = 0; k < 2000; k++) {
            int size = k % 4 == 0 ? 2 : 3;
            ItemInstance[] cells = new ItemInstance[size * size];
            List<ItemInstance> from = k % 2 == 0 ? pool : ingredients(rs.get(r.nextInt(rs.size())));
            for (int i = 0; i < cells.length; i++) {
                if (r.nextInt(10) < 6) {
                    cells[i] = concrete(from.get(r.nextInt(from.size())), r);
                }
            }
            grid(size, size, cells);
        }
        grid(3, 3, new ItemInstance[9]);
        grid(2, 2, new ItemInstance[4]);
    }

    static void bench() {
        ItemInstance[] none = new ItemInstance[9];
        ItemInstance[] diamonds = new ItemInstance[9];
        for (int i = 0; i < 9; i++) {
            none[i] = new ItemInstance(4, 1, 0);
            diamonds[i] = new ItemInstance(264, 1, 0);
        }
        for (ItemInstance[] cells : new ItemInstance[][]{none, diamonds}) {
            CraftingContainer grid = new CraftingContainer(new NoMenu(), 3, 3);
            for (int i = 0; i < 9; i++) {
                grid.setItem(i, cells[i]);
            }
            Recipes recipes = Recipes.getInstance();
            long sink = 0;
            double best = Double.MAX_VALUE;
            int n = 200_000;
            for (int round = 0; round < 25; round++) {
                long t0 = System.nanoTime();
                for (int i = 0; i < n; i++) {
                    ItemInstance r = recipes.getItemFor(grid);
                    sink += r == null ? 1 : r.id;
                }
                long t1 = System.nanoTime();
                if (round >= 5) {
                    best = Math.min(best, (double) (t1 - t0) / n);
                }
            }
            out.append(cells == none ? "no match" : "nine diamonds").append(": ").append(String.format("%.1f", best))
                .append(" ns per lookup (best of 20 rounds of ").append(n).append(", sink ").append(sink).append(")\n");
        }
    }

    // ---- Clicks ------------------------------------------------------------------------------------------------------

    static final int[][] POOL = {
        {5, 0}, {17, 0}, {17, 2}, {4, 0}, {280, 0}, {263, 0}, {263, 1}, {265, 0}, {264, 0}, {287, 0}, {35, 0},
        {35, 14}, {351, 4}, {351, 15}, {15, 0}, {12, 0}, {20, 0}, {306, 0}, {307, 0}, {301, 0}, {278, 0}, {268, 0},
        {332, 0}, {344, 0}, {323, 0}, {325, 0}, {326, 0}, {288, 0}, {318, 0}, {339, 0}, {345, 0}, {296, 0},
        {353, 0}, {297, 0}, {319, 0}, {14, 0}, {81, 0}, {331, 0}, {50, 0}, {54, 0}, {58, 0}, {2256, 0},
    };

    static ItemInstance poolStack(Random r) {
        int[] p = POOL[r.nextInt(POOL.length)];
        ItemInstance i = new ItemInstance(p[0], 1, p[1]);
        i.count = 1 + r.nextInt(i.getMaxStackSize());
        if (i.isDamageableItem()) {
            i.setAuxValue(r.nextInt(i.getMaxDamage() / 2 + 1));
        }
        return i;
    }

    static void clearInventory(Player p) {
        for (int i = 0; i < p.inventory.items.length; i++) {
            p.inventory.items[i] = null;
        }
        for (int i = 0; i < p.inventory.armor.length; i++) {
            p.inventory.armor[i] = null;
        }
        p.inventory.setCarried(null);
    }

    static void state(AbstractContainerMenu m, Player p) {
        out.append("state ").append(st(p.inventory.getCarried()));
        for (int i = 0; i < m.slots.size(); i++) {
            out.append(' ').append(st(m.getSlot(i).getItem()));
        }
        out.append('\n');
    }

    static void drops(Level level, int before) {
        for (int i = before; i < level.entities.size(); i++) {
            Entity e = level.entities.get(i);
            if (e instanceof ItemEntity ie) {
                out.append("drop ").append(e.entityId).append(' ').append(EntityRef.d(e.x)).append(' ')
                    .append(EntityRef.d(e.y)).append(' ').append(EntityRef.d(e.z)).append(' ').append(EntityRef.d(e.xd))
                    .append(' ').append(EntityRef.d(e.yd)).append(' ').append(EntityRef.d(e.zd)).append(' ')
                    .append(st(ie.item)).append('\n');
            }
        }
    }

    static void put(AbstractContainerMenu m, Player p, int slot, ItemInstance item) {
        out.append("put ").append(slot).append(' ').append(st(item)).append('\n');
        m.getSlot(slot).set(item);
    }

    static void click(AbstractContainerMenu m, Player p, Level level, int slot, int button, boolean shift) {
        int before = level.entities.size();
        out.append("click ").append(slot).append(' ').append(button).append(' ').append(shift ? 1 : 0).append(" = ");
        try {
            out.append(st(m.clicked(slot, button, shift, p)));
        } catch (Throwable t) {
            out.append("ERR:").append(t.getClass().getSimpleName());
        }
        out.append('\n');
        state(m, p);
        drops(level, before);
    }

    /** Clicks that craft: `{slot, button, shift}` each. */
    static final int[][] INVENTORY_SCRIPT = {
        {9, 0, 0}, {1, 1, 0}, {9, 0, 0}, {0, 0, 0}, {0, 0, 0}, {44, 0, 0},
        {10, 0, 0}, {1, 1, 0}, {2, 1, 0}, {3, 1, 0}, {4, 1, 0}, {1, 1, 0}, {2, 1, 0}, {3, 1, 0}, {4, 1, 0}, {10, 0, 0},
        {0, 0, 1}, {0, 0, 0},
        {12, 0, 0}, {6, 0, 0}, {5, 0, 0}, {5, 0, 0}, {13, 0, 0}, {5, 0, 1},
        {9, 0, 0}, {2, 0, 0}, {0, 0, 1}, {0, 1, 0}, {11, 0, 0},
        {10, 1, 0}, {11, 1, 0}, {11, 1, 0}, {1, 0, 0}, {-999, 1, 0}, {-999, 0, 0},
    };

    static final int[][] CRAFTING_SCRIPT = {
        // A stone pickaxe, taken by clicking.
        {10, 0, 0}, {1, 1, 0}, {2, 1, 0}, {3, 1, 0}, {10, 0, 0}, {11, 0, 0}, {5, 1, 0}, {8, 1, 0}, {11, 0, 0},
        {0, 0, 0}, {15, 0, 0},
        // A stone hoe, mirrored, taken with the right button.
        {10, 0, 0}, {2, 1, 0}, {3, 1, 0}, {10, 0, 0}, {11, 0, 0}, {5, 1, 0}, {8, 1, 0}, {11, 0, 0}, {0, 1, 0},
        {16, 0, 0},
        // A map, shift-clicked out, then another taken by clicking.
        {13, 0, 0}, {5, 1, 0}, {13, 0, 0}, {12, 0, 0}, {1, 1, 0}, {2, 1, 0}, {3, 1, 0}, {4, 1, 0}, {6, 1, 0},
        {7, 1, 0}, {8, 1, 0}, {9, 1, 0}, {12, 0, 0}, {0, 0, 1},
        {13, 0, 0}, {5, 1, 0}, {13, 0, 0}, {12, 0, 0}, {1, 1, 0}, {2, 1, 0}, {3, 1, 0}, {4, 1, 0}, {6, 1, 0},
        {7, 1, 0}, {8, 1, 0}, {9, 1, 0}, {12, 0, 0}, {0, 0, 0}, {17, 0, 0},
        // Diamonds piled into one cell and the pile split; nothing to take.
        {14, 0, 0}, {1, 0, 0}, {0, 0, 0}, {1, 1, 0}, {2, 0, 0}, {0, 0, 1}, {-999, 0, 0},
    };

    static void clicks() throws Exception {
        EntityRef.RefLevel level = EntityRef.newLevel(42L);
        // An empty chunk under the player: a level takes no item entity where it has no chunk.
        level.put(new LevelChunk(level, new byte[32768], 0, 0));
        EntityRef.resetRandoms();
        itemRandom();
        EntityRef.RefPlayer p = new EntityRef.RefPlayer(level);
        p.moveTo(0.5, 64.0, 0.5, 0.0F, 0.0F);
        Random r = new Random(4006L);
        for (String name : new String[]{"inventory", "crafting", "chest", "large", "furnace", "trap"}) {
            clearInventory(p);
            AbstractContainerMenu m = switch (name) {
                case "inventory" -> p.inventoryMenu;
                case "crafting" -> new CraftingMenu(p.inventory, level, 0, 64, 0);
                case "chest" -> new ContainerMenu(p.inventory, new SimpleContainer("Chest", 27));
                case "large" -> new ContainerMenu(p.inventory, new CompoundContainer("Large chest",
                    new SimpleContainer("Chest", 27), new SimpleContainer("Chest", 27)));
                case "furnace" -> new FurnaceMenu(p.inventory, new FurnaceTileEntity());
                default -> new TrapMenu(p.inventory, new DispenserTileEntity());
            };
            out.append("menu ").append(name).append(' ').append(m.slots.size()).append('\n');
            int[][] script = new int[0][];
            int[] reserved = new int[0];
            if (name.equals("inventory")) {
                put(m, p, 9, new ItemInstance(17, 10, 0));
                put(m, p, 10, new ItemInstance(5, 20, 0));
                put(m, p, 12, new ItemInstance(306, 1, 0));
                put(m, p, 13, new ItemInstance(314, 1, 7));
                script = INVENTORY_SCRIPT;
                reserved = new int[]{0, 1, 2, 3, 4, 5, 6, 7, 8, 9, 10, 11, 12, 13, 44};
            } else if (name.equals("crafting")) {
                put(m, p, 10, new ItemInstance(4, 20, 0));
                put(m, p, 11, new ItemInstance(280, 10, 0));
                put(m, p, 12, new ItemInstance(339, 20, 0));
                put(m, p, 13, new ItemInstance(345, 2, 0));
                put(m, p, 14, new ItemInstance(264, 5, 0));
                script = CRAFTING_SCRIPT;
                reserved = new int[]{0, 1, 2, 3, 4, 5, 6, 7, 8, 9, 10, 11, 12, 13, 14, 15, 16, 17};
            }
            for (int i = 0; i < m.slots.size(); i++) {
                final int slot = i;
                if (java.util.Arrays.stream(reserved).anyMatch(x -> x == slot) || r.nextInt(10) >= 4) {
                    continue;
                }
                put(m, p, i, poolStack(r));
            }
            state(m, p);
            for (int[] c : script) {
                click(m, p, level, c[0], c[1], c[2] != 0);
            }
            for (int k = 0; k < 250; k++) {
                int slot = r.nextInt(25) == 0 ? -999 : r.nextInt(m.slots.size());
                int button = r.nextInt(10) < 7 ? 0 : 1;
                boolean shift = r.nextInt(7) == 0;
                click(m, p, level, slot, button, shift);
            }
            int before = level.entities.size();
            m.removed(p);
            out.append("removed\n");
            state(m, p);
            drops(level, before);
        }
        out.append("saveddata map ").append(level.getNextSavedDataId("map")).append('\n');
    }

    // ---- Uses --------------------------------------------------------------------------------------------------------

    static final String[] USES = {
        // Hoes and seeds: grass, dirt from below, grass under a block.
        "give 0 290 1 0", "at 0.5 64.0 2.5 180.0 60.0",
        "useon 0 63 0 1", "useon 0 63 1 0",
        "set 1 63 0 3 0", "useon 1 63 0 0",
        "set 2 64 1 1 0", "useon 2 63 1 1",
        "give 0 295 5 0", "useon 0 63 0 1", "useon 1 63 0 1", "useon 0 64 0 1", "useon 2 63 0 1",
        // Doors: wood facing south, iron beside it, wood facing west.
        "give 0 324 2 0", "at -1.5 64.0 -0.5 0.0 0.0", "useon -2 63 -2 1",
        "give 0 330 1 0", "useon -1 63 -2 1",
        "give 0 324 1 0", "at 1.5 64.0 -1.5 90.0 0.0", "useon 2 63 -2 1",
        // A bed.
        "give 0 355 1 0", "at -0.5 64.0 1.5 270.0 0.0", "useon -1 63 1 1",
        // Signs: on the wall, standing, under a block.
        "give 0 323 3 0", "at 3.5 64.0 0.5 90.0 0.0", "set 3 64 0 0 0", "useon 4 64 0 4",
        "at 1.5 64.0 2.5 200.0 0.0", "useon 1 63 1 1", "useon 1 63 1 0",
        // Paintings: on the wall, on the floor.
        "give 0 321 2 0", "set 3 64 -4 0 0", "set 3 65 -4 0 0", "set 3 64 -3 0 0", "set 3 65 -3 0 0",
        "set 3 64 -5 0 0", "set 3 65 -5 0 0", "useon 4 64 -4 4", "useon 0 63 -1 1",
        // Redstone: on grass, on top of the wall.
        "give 0 331 4 0", "useon 2 63 2 1", "useon 4 65 4 1",
        // Flint and steel: on grass, beside the wall, on air.
        "give 0 259 1 0", "useon 1 63 2 1", "set 3 64 -6 0 0", "useon 4 64 -6 4", "useon 0 70 0 1 air",
        // Reeds by water and away from it; a cake.
        "give 0 338 3 0", "set -3 63 -5 2 0", "set -3 64 -5 0 0", "useon -3 63 -5 1", "useon 2 63 -1 1",
        "give 0 354 1 0", "useon -2 63 2 1",
        // Blocks: stone on the floor and on its side, wool, a sapling, leaves, a torch on the wall, slabs, a
        // pumpkin, chests, a piston, a block into a full stack's place.
        "give 0 1 10 0", "useon 0 63 -2 1", "set 0 64 -3 0 0", "useon 0 64 -2 2",
        "give 0 35 5 14", "useon -2 63 0 1",
        "give 0 6 2 2", "useon -2 63 1 1",
        "give 0 18 1 1", "useon 1 63 -1 1",
        "give 0 50 4 0", "set 3 65 -2 0 0", "useon 4 65 -2 4",
        "give 0 44 2 0", "useon 6 64 -8 1", "give 0 44 2 3", "useon 8 64 -8 1",
        "give 0 86 1 0", "at 0.5 64.0 0.5 45.0 0.0", "useon 2 63 0 1",
        "give 0 54 2 0", "useon -1 63 -1 1", "useon -1 63 0 1",
        "give 0 33 1 0", "at 0.5 64.0 -0.5 10.0 70.0", "useon 0 63 2 1",
        // Minecarts: on the rail, beside it.
        "give 0 328 1 0", "useon 10 64 0 1", "give 0 342 1 0", "useon 10 64 3 1", "give 0 328 1 0",
        "useon 9 63 0 1",
        // A boat and buckets at the pond, water on the floor, a bucket at the sky.
        "at -3.5 64.0 -8.5 90.0 40.0", "give 0 333 1 0", "use",
        "give 0 325 1 0", "use pond", "at -3.5 64.0 -10.5 80.0 50.0", "use",
        "give 0 326 1 0", "at 1.5 64.0 4.5 180.0 50.0", "use", "give 0 326 1 0", "at 1.5 64.0 4.5 180.0 -90.0",
        "use",
        "give 0 325 1 0", "use",
        // Food.
        "health 10", "give 0 260 1 0", "use", "give 0 282 1 0", "use", "give 0 357 4 0", "use", "use",
        // The bow with and without arrows; snowballs and eggs.
        "at 0.5 64.0 0.5 30.0 -10.0", "give 0 261 1 0", "give 5 262 3 0", "use", "use", "give 5 0 0 0", "use",
        "give 0 332 4 0", "use", "use", "give 0 344 4 0", "use",
        // A fishing rod cast and reeled in.
        "give 0 346 1 0", "use", "use",
        // A saddle on a pig, dye on a sheep.
        "mob Pig 3.5 64.0 3.5", "give 0 329 1 0", "hurt", "give 0 329 1 0", "interact",
        "mob Sheep -2.5 64.0 -0.5", "give 0 351 2 1", "interact", "give 0 351 2 1", "interact",
        // A record on a jukebox; bone meal on grass, crops and a sapling.
        "set -2 64 -1 84 0", "give 0 2256 1 0", "useon -2 64 -1 1 record",
        "give 0 351 4 15", "useon -1 63 2 1", "useon 0 64 0 1 crops", "useon -2 64 1 1 sapling",
    };

    static int[][][] snapshot(Level level) {
        int[][][] s = new int[33 * 33][15][];
        for (int x = -16; x <= 16; x++) {
            for (int z = -16; z <= 16; z++) {
                for (int y = 58; y < 73; y++) {
                    s[(x + 16) * 33 + z + 16][y - 58] = new int[]{level.getTile(x, y, z), level.getData(x, y, z)};
                }
            }
        }
        return s;
    }

    static void uses() throws Exception {
        EntityRef.RefLevel level = EntityRef.buildLevel();
        EntityRef.resetRandoms();
        itemRandom();
        EntityRef.RefPlayer p = new EntityRef.RefPlayer(level);
        p.moveTo(0.5, 64.0, 0.5, 0.0F, 0.0F);
        Mob target = null;
        for (String line : USES) {
            String[] w = line.split(" ");
            int[][][] before = snapshot(level);
            int entities = level.entities.size();
            out.append(line);
            ItemInstance held = p.inventory.items[0];
            try {
                switch (w[0]) {
                    case "give" -> {
                        int id = Integer.parseInt(w[2]);
                        p.inventory.items[Integer.parseInt(w[1])] =
                            id == 0 ? null : new ItemInstance(id, Integer.parseInt(w[3]), Integer.parseInt(w[4]));
                    }
                    case "at" -> p.moveTo(Double.parseDouble(w[1]), Double.parseDouble(w[2]), Double.parseDouble(w[3]),
                        Float.parseFloat(w[4]), Float.parseFloat(w[5]));
                    case "set" -> level.setTileAndDataNoUpdate(Integer.parseInt(w[1]), Integer.parseInt(w[2]),
                        Integer.parseInt(w[3]), Integer.parseInt(w[4]), Integer.parseInt(w[5]));
                    case "health" -> p.health = Integer.parseInt(w[1]);
                    case "useon" -> {
                        boolean used = held.useOn(p, level, Integer.parseInt(w[1]), Integer.parseInt(w[2]),
                            Integer.parseInt(w[3]), Integer.parseInt(w[4]));
                        out.append(" = ").append(used ? 1 : 0);
                        if (held.count == 0) {
                            p.inventory.items[0] = null;
                        }
                    }
                    case "use" -> {
                        ItemInstance r = held.use(level, p);
                        out.append(" = ").append(st(r));
                        p.inventory.items[0] = r.count == 0 ? null : r;
                    }
                    case "mob" -> {
                        target = w[1].equals("Pig") ? new Pig(level) : new Sheep(level);
                        target.moveTo(Double.parseDouble(w[2]), Double.parseDouble(w[3]), Double.parseDouble(w[4]),
                            0.0F, 0.0F);
                        level.addEntity(target);
                    }
                    case "interact" -> {
                        held.interactEnemy(target);
                        if (held.count <= 0) {
                            p.inventory.items[0] = null;
                        }
                    }
                    case "hurt" -> {
                        held.hurtEnemy(target, p);
                        if (held.count <= 0) {
                            p.inventory.items[0] = null;
                        }
                    }
                    default -> throw new IllegalArgumentException(line);
                }
            } catch (Throwable t) {
                out.append(" ERR:").append(t.getClass().getSimpleName());
            }
            out.append('\n');
            int[][][] after = snapshot(level);
            for (int x = -16; x <= 16; x++) {
                for (int z = -16; z <= 16; z++) {
                    for (int y = 58; y < 73; y++) {
                        int[] a = before[(x + 16) * 33 + z + 16][y - 58];
                        int[] b = after[(x + 16) * 33 + z + 16][y - 58];
                        if (a[0] != b[0] || a[1] != b[1]) {
                            out.append("b ").append(x).append(' ').append(y).append(' ').append(z).append(' ')
                                .append(b[0]).append(' ').append(b[1]).append('\n');
                        }
                    }
                }
            }
            for (int i = entities; i < level.entities.size(); i++) {
                Entity e = level.entities.get(i);
                out.append("e ").append(e.entityId).append(' ').append(e.getClass().getSimpleName()).append(' ')
                    .append(EntityRef.d(e.x)).append(' ').append(EntityRef.d(e.y)).append(' ').append(EntityRef.d(e.z))
                    .append(' ').append(EntityRef.d(e.xd)).append(' ').append(EntityRef.d(e.yd)).append(' ')
                    .append(EntityRef.d(e.zd)).append(' ').append(EntityRef.f(e.yRot)).append(' ')
                    .append(EntityRef.f(e.xRot)).append(' ').append(e instanceof ItemEntity ie ? st(ie.item) : "-")
                    .append('\n');
            }
            if (target != null && (w[0].equals("interact") || w[0].equals("hurt"))) {
                CompoundTag tag = new CompoundTag();
                target.save(tag);
                out.append("nbt ").append(EntityRef.nbt(tag)).append('\n');
            }
            out.append("player ").append(p.health).append(' ')
                .append(p.fishing == null ? "-" : Integer.toString(p.fishing.entityId));
            for (int i = 0; i < p.inventory.items.length; i++) {
                if (p.inventory.items[i] != null) {
                    out.append(' ').append(i).append('=').append(st(p.inventory.items[i]));
                }
            }
            out.append('\n');
        }
    }

    // ---- Maps --------------------------------------------------------------------------------------------------------

    static int mapHash(int x, int z) {
        int h = x * 73428767 ^ z * 912931;
        h = h * h * 31 + h * 7;
        return h >>> 8;
    }

    /** The map terrain's block; item_parity.rs's `map_block` is the same. */
    static int mapBlock(int x, int y, int z) {
        if (y == 0) {
            return 7;
        }
        if (x == 20 && z == 20) {
            return 1;
        }
        int h = mapHash(x >> 2, z >> 2);
        int ground = 56 + (h & 15);
        switch (h >> 4 & 7) {
            case 0: {
                int floor = 61 - (h >> 7 & 7);
                if (y <= floor) {
                    return 12;
                }
                if (y == 62 && (h >> 11 & 1) == 1) {
                    return 79;
                }
                return y <= 62 ? 9 : 0;
            }
            case 1:
                return y < ground ? 24 : y == ground ? 12 : 0;
            case 2:
                return y < ground ? 3 : y == ground ? 2 : 0;
            case 3:
                return y <= ground ? 1 : 0;
            case 4:
                return y < ground ? 3 : y == ground ? 2 : y == ground + 1 ? 78 : 0;
            case 5:
                return y < ground ? 3 : y == ground ? 2 : y == ground + 3 || y == ground + 4 ? 18 : 0;
            case 6:
                return y < ground ? 3 : y == ground ? 2 : y == ground + 1 ? 20 : y == ground + 2 ? 50 : 0;
            default:
                return y < ground - 1 ? 1 : y <= ground ? 11 : 0;
        }
    }

    static byte[] mapTerrain(int cx, int cz) {
        byte[] blocks = new byte[32768];
        for (int x = 0; x < 16; x++) {
            for (int z = 0; z < 16; z++) {
                for (int y = 0; y < 128; y++) {
                    blocks[x << 11 | z << 7 | y] = (byte) mapBlock(cx * 16 + x, y, cz * 16 + z);
                }
            }
        }
        return blocks;
    }

    static class NetherLevel extends Level {
        NetherLevel(long seed) {
            super(new MemoryLevelStorage(), "ref", Dimension.getNew(-1), seed);
        }

        protected ChunkSource createChunkSource() {
            EntityRef.MapSource source = new EntityRef.MapSource();
            source.level = this;
            return source;
        }
    }

    static void markers(MapSavedData data, int t, Player who) {
        out.append("t ").append(t).append(' ').append(who.entityId).append(' ').append(data.tickCount).append(' ')
            .append(data.viewers.size());
        for (MapSavedData.MapMarker m : data.markers) {
            out.append(' ').append(m.type).append(',').append(m.x).append(',').append(m.z).append(',')
                .append(m.rotation);
        }
        out.append('\n');
    }

    static void mapEnd(MapSavedData data) throws Exception {
        out.append("colors ").append(EntityRef.hex(data.colors)).append('\n');
        for (MapSavedData.MapViewer v : data.viewers) {
            out.append("viewer ").append(v.player.entityId);
            for (int i = 0; i < 128; i++) {
                out.append(' ').append(v.yMin[i]).append(',').append(v.yMax[i]);
            }
            out.append('\n');
        }
        CompoundTag tag = new CompoundTag();
        data.save(tag);
        out.append("save ").append(EntityRef.nbt(tag)).append('\n');
    }

    /**
     * One map made by p1 and ticked in its hand for `ticks` ticks as it walks. p2 and p3 carry copies, which tick too
     * (not in hand): halfway p2 drops its copy, and at three quarters p3 goes far off the map.
     */
    static void walk(Level level, Player p1, Player p2, Player p3, int scale, int ticks) throws Exception {
        ItemInstance map = new ItemInstance(Item.map, 1, 0);
        map.crafted(level, p1);
        MapSavedData data = ((MapItem) Item.map).getSavedData(map, level);
        data.scale = (byte) scale;
        out.append("map ").append(st(map)).append(' ').append(data.xCenter).append(' ').append(data.zCenter)
            .append(' ').append(data.dimension).append(' ').append(data.scale).append('\n');
        p1.inventory.items[0] = map;
        if (p2 != null) {
            p2.inventory.items[3] = map.copy();
            p3.inventory.items[8] = map.copy();
        }
        for (int t = 0; t < ticks; t++) {
            p1.moveTo(p1.x + 0.7, 64.0, p1.z - 0.3, p1.yRot + 13.0F, 0.0F);
            if (p2 != null && t == ticks / 2) {
                p2.inventory.items[3] = null;
            }
            if (p3 != null && t == ticks * 3 / 4) {
                p3.moveTo(p3.x + 2000.0, 64.0, p3.z, 0.0F, 0.0F);
            }
            p1.inventory.items[0].tickInInventory(level, p1, 0, true);
            markers(data, t, p1);
            if (p2 != null) {
                if (p2.inventory.items[3] != null) {
                    p2.inventory.items[3].tickInInventory(level, p2, 3, false);
                    markers(data, t, p2);
                }
                p3.inventory.items[8].tickInInventory(level, p3, 8, false);
                markers(data, t, p3);
            }
        }
        mapEnd(data);
    }

    static void maps() throws Exception {
        EntityRef.RefLevel level = EntityRef.newLevel(42L);
        for (int cx = -5; cx <= 4; cx++) {
            for (int cz = -5; cz <= 4; cz++) {
                LevelChunk c = new LevelChunk(level, mapTerrain(cx, cz), cx, cz);
                level.put(c);
                c.recalcHeightmap();
            }
        }
        EntityRef.resetRandoms();
        itemRandom();
        EntityRef.RefPlayer p1 = new EntityRef.RefPlayer(level);
        EntityRef.RefPlayer p2 = new EntityRef.RefPlayer(level);
        EntityRef.RefPlayer p3 = new EntityRef.RefPlayer(level);
        p1.moveTo(0.5, 64.0, 0.5, 30.0F, 0.0F);
        p2.moveTo(20.5, 70.0, -10.5, 100.0F, 0.0F);
        p3.moveTo(-30.5, 64.0, 40.5, 200.0F, 0.0F);
        level.addEntity(p1);
        level.addEntity(p2);
        level.addEntity(p3);
        walk(level, p1, p2, p3, 0, 80);
        p1.moveTo(-20.5, 64.0, 10.5, 300.0F, 0.0F);
        walk(level, p1, null, null, 1, 40);

        EntityRef.resetRandoms();
        Level nether = new NetherLevel(42L);
        EntityRef.RefPlayer np = new EntityRef.RefPlayer(nether);
        np.moveTo(5.5, 64.0, -7.5, 0.0F, 0.0F);
        nether.addEntity(np);
        walk(nether, np, null, null, 0, 40);

        Random r = new Random(55L);
        for (int[] size : new int[][]{{100, 100}, {128, 64}, {128, 128}}) {
            CompoundTag tag = new CompoundTag();
            tag.putByte("dimension", (byte) -1);
            tag.putInt("xCenter", 77);
            tag.putInt("zCenter", -12);
            tag.putByte("scale", (byte) (size[0] == 100 ? 9 : -3));
            tag.putShort("width", (short) size[0]);
            tag.putShort("height", (short) size[1]);
            byte[] colors = new byte[size[0] * size[1]];
            r.nextBytes(colors);
            tag.putByteArray("colors", colors);
            MapSavedData data = new MapSavedData("map_9");
            data.load(tag);
            CompoundTag saved = new CompoundTag();
            data.save(saved);
            out.append("load ").append(EntityRef.nbt(tag)).append(' ').append(EntityRef.nbt(saved)).append('\n');
        }
    }

    public static void main(String[] args) throws Exception {
        java.io.PrintStream stdout = System.out;
        System.setOut(new java.io.PrintStream(java.io.OutputStream.nullOutputStream()));
        Tile.tiles[1].getClass();
        Item.items[256].getClass();
        Recipes.getInstance();
        System.setOut(stdout);
        String mode = args.length > 0 ? args[0] : "recipes";
        switch (mode) {
            case "recipes" -> recipes();
            case "clicks" -> clicks();
            case "uses" -> uses();
            case "maps" -> maps();
            case "bench" -> bench();
            default -> throw new IllegalArgumentException("mode: recipes, clicks, uses, maps or bench");
        }
        System.out.print(out);
    }
}
