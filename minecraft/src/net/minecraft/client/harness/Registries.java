package net.minecraft.client.harness;

import java.util.ArrayList;
import java.util.Collections;
import java.util.LinkedHashMap;
import java.util.List;
import java.util.Locale;
import java.util.Map;
import net.minecraft.client.player.RemotePlayer;
import net.minecraft.world.entity.Entity;
import net.minecraft.world.entity.EntityIO;
import net.minecraft.world.entity.Lightning;
import net.minecraft.world.entity.Mob;
import net.minecraft.world.entity.Painting;
import net.minecraft.world.entity.item.FallingTile;
import net.minecraft.world.entity.item.ItemEntity;
import net.minecraft.world.entity.item.Minecart;
import net.minecraft.world.entity.projectile.Fireball;
import net.minecraft.world.entity.projectile.FishingHook;
import net.minecraft.world.entity.projectile.ThrownEgg;
import net.minecraft.world.item.Item;
import net.minecraft.world.item.ItemInstance;
import net.minecraft.world.level.Level;
import net.minecraft.world.level.tile.Tile;

/**
 * Looks blocks, items and entity types up by name. Names ignore case, spaces and underscores, and may be the
 * translation key ("oreGold"), the English name ("Gold Ore") or the texture name ("gold_ore"); numeric ids work too.
 */
public final class Registries {
    private static Map<String, Integer> blockNames;
    private static Map<String, Integer> itemNames;
    private static final Map<String, String> ENTITY_ALIASES = new LinkedHashMap<>();

    static {
        alias("tnt", "PrimedTnt");
        alias("fallingblock", "FallingSand");
        alias("zombiepigman", "PigZombie");
        alias("itementity", "Item");
        alias("droppeditem", "Item");
        alias("lightningbolt", "Lightning");
        alias("thrownegg", "Egg");
        alias("human", "Player");
        alias("npc", "Player");
    }

    private Registries() {
    }

    private static void alias(String alias, String type) {
        ENTITY_ALIASES.put(alias, type);
    }

    static String key(String name) {
        StringBuilder sb = new StringBuilder();
        for (char c : name.toLowerCase(Locale.ROOT).toCharArray()) {
            if (Character.isLetterOrDigit(c)) {
                sb.append(c);
            }
        }

        return sb.toString();
    }

    private static void put(Map<String, Integer> map, String name, int id) {
        if (name != null) {
            String k = key(name);
            if (!k.isEmpty() && !map.containsKey(k)) {
                map.put(k, id);
            }
        }
    }

    private static String strip(String descriptionId) {
        if (descriptionId == null) {
            return null;
        }

        int dot = descriptionId.indexOf('.');
        return dot >= 0 ? descriptionId.substring(dot + 1) : descriptionId;
    }

    private static synchronized Map<String, Integer> blockNames() {
        if (blockNames == null) {
            blockNames = new LinkedHashMap<>();
            put(blockNames, "air", 0);
            for (Tile tile : Tile.tiles) {
                if (tile != null) {
                    put(blockNames, strip(tile.getDescriptionId()), tile.id);
                }
            }

            for (Tile tile : Tile.tiles) {
                if (tile != null) {
                    put(blockNames, tile.getName(), tile.id);
                    put(blockNames, tile.getTextureName(), tile.id);
                }
            }
        }

        return blockNames;
    }

    private static synchronized Map<String, Integer> itemNames() {
        if (itemNames == null) {
            itemNames = new LinkedHashMap<>();
            for (int pass = 0; pass < 2; pass++) {
                for (int id = 256; id < Item.items.length; id++) {
                    Item item = Item.items[id];
                    if (item != null) {
                        if (pass == 0) {
                            put(itemNames, strip(item.getDescriptionId()), id);
                        } else {
                            put(itemNames, item.getName(), id);
                            put(itemNames, item.getTextureName(), id);
                        }
                    }
                }
            }
        }

        return itemNames;
    }

    /** Parses "name", "id", "name:data" or "id:data" into {id, data}. */
    public static int[] parseBlock(String spec) {
        String name = spec;
        int data = 0;
        int colon = spec.lastIndexOf(':');
        if (colon > 0) {
            name = spec.substring(0, colon);
            data = parseData(spec.substring(colon + 1), spec);
        }

        return new int[]{blockId(name), data};
    }

    public static int blockId(String name) {
        Integer id = null;
        try {
            id = Integer.parseInt(name);
        } catch (NumberFormatException e) {
            id = blockNames().get(key(name));
        }

        if (id == null || id < 0 || id > 255 || id != 0 && Tile.tiles[id] == null) {
            throw new HarnessException("Unknown block '" + name + "'; 'list blocks' shows them");
        }

        return id;
    }

    private static int parseData(String s, String spec) {
        try {
            return Integer.parseInt(s);
        } catch (NumberFormatException e) {
            throw new HarnessException("Bad data value in '" + spec + "'");
        }
    }

    /** An item stack from "name[:data]" or "id[:data]"; item names are tried before block names. */
    public static ItemInstance parseItem(String spec, int count) {
        String name = spec;
        int data = 0;
        int colon = spec.lastIndexOf(':');
        if (colon > 0) {
            name = spec.substring(0, colon);
            data = parseData(spec.substring(colon + 1), spec);
        }

        int id;
        try {
            id = Integer.parseInt(name);
        } catch (NumberFormatException e) {
            Integer itemId = itemNames().get(key(name));
            if (itemId == null) {
                itemId = blockNames().get(key(name));
            }

            if (itemId == null) {
                throw new HarnessException("Unknown item '" + name + "'; 'list items' shows them");
            }

            id = itemId;
        }

        if (id <= 0 || id >= Item.items.length || Item.items[id] == null) {
            throw new HarnessException("No item with id " + id);
        }

        return new ItemInstance(id, count, data);
    }

    public static String blockName(int id) {
        if (id == 0) {
            return "air";
        }

        Tile tile = id > 0 && id < 256 ? Tile.tiles[id] : null;
        return tile == null ? "unknown#" + id : strip(tile.getDescriptionId());
    }

    /** A stack's item name with its data value, as 'give' and 'hold' accept it. */
    public static String itemTypeName(ItemInstance item) {
        Item it = item.id > 0 && item.id < Item.items.length ? Item.items[item.id] : null;
        String name = it == null ? "unknown#" + item.id : strip(item.getDescriptionId());
        return name + (item.getAuxValue() != 0 ? ":" + item.getAuxValue() : "");
    }

    /** A stack described in full: name, data, count and id; "empty" for no stack. */
    public static String itemName(ItemInstance item) {
        if (item == null) {
            return "empty";
        }

        return itemTypeName(item) + " x" + item.count + " (id " + item.id + ")";
    }

    /** Every entity type the harness can spawn, sorted. */
    public static List<String> entityTypes() {
        List<String> types = new ArrayList<>();
        for (String id : EntityIO.getIds()) {
            Class<? extends Entity> type = EntityIO.getClassById(id);
            if (!java.lang.reflect.Modifier.isAbstract(type.getModifiers())) {
                types.add(id);
            }
        }

        types.add("Player");
        types.add("Lightning");
        types.add("Fireball");
        types.add("Egg");
        types.add("FishingHook");
        Collections.sort(types, String.CASE_INSENSITIVE_ORDER);
        return types;
    }

    /** The living mob types, for galleries. */
    public static List<String> mobTypes() {
        List<String> mobs = new ArrayList<>();
        for (String id : EntityIO.getIds()) {
            Class<? extends Entity> type = EntityIO.getClassById(id);
            if (Mob.class.isAssignableFrom(type) && !java.lang.reflect.Modifier.isAbstract(type.getModifiers())) {
                mobs.add(id);
            }
        }

        Collections.sort(mobs, String.CASE_INSENSITIVE_ORDER);
        mobs.add("Player");
        return mobs;
    }

    public static String resolveEntityType(String name) {
        String k = key(name);
        String alias = ENTITY_ALIASES.get(k);
        if (alias != null) {
            return alias;
        }

        for (String type : entityTypes()) {
            if (key(type).equals(k)) {
                return type;
            }
        }

        throw new HarnessException("Unknown entity type '" + name + "'; 'list entities' shows them");
    }

    /**
     * Creates an entity of a type, positioned with its feet at (x, y, z), but does not add it to the level.
     * Options (removed from args when used): name= for Player, motive= and dir= for Painting, block= for FallingSand,
     * item= and count= for Item, type= for Minecart.
     */
    public static Entity create(String typeName, Level level, double x, double y, double z, float yaw, float pitch, Args args) {
        String type = resolveEntityType(typeName);
        Entity entity;
        switch (type) {
            case "Player": {
                String name = args.option("name");
                RemotePlayer player = new RemotePlayer(level, name == null ? "Steve" : name);
                // No skin download: the default skin keeps screenshots reproducible and the harness offline.
                player.customTextureUrl = null;
                entity = player;
                break;
            }
            case "Painting": {
                String motive = args.option("motive");
                int dir = args.optionInt("dir", 0);
                int bx = (int)Math.floor(x);
                int by = (int)Math.floor(y);
                int bz = (int)Math.floor(z);
                if (motive == null) {
                    entity = new Painting(level, bx, by, bz, dir);
                } else {
                    String found = null;
                    for (Painting.Motive m : Painting.Motive.values()) {
                        if (m.name.equalsIgnoreCase(motive)) {
                            found = m.name;
                        }
                    }

                    if (found == null) {
                        throw new HarnessException("Unknown painting motive '" + motive + "'");
                    }

                    entity = new Painting(level, bx, by, bz, dir, found);
                }

                // A painting places itself from its tile position and direction.
                return entity;
            }
            case "Lightning":
                entity = new Lightning(level, x, y, z);
                break;
            case "Fireball":
                entity = new Fireball(level);
                break;
            case "Egg":
                entity = new ThrownEgg(level);
                break;
            case "FishingHook":
                entity = new FishingHook(level);
                break;
            case "FallingSand": {
                String block = args.option("block");
                entity = new FallingTile(level, x, y, z, block == null ? Tile.sand.id : parseBlock(block)[0]);
                break;
            }
            case "Item": {
                String item = args.option("item");
                int count = args.optionInt("count", 1);
                entity = new ItemEntity(level, x, y, z, parseItem(item == null ? "stone" : item, count));
                entity.xd = entity.yd = entity.zd = 0.0;
                break;
            }
            case "Minecart":
                entity = new Minecart(level, x, y, z, args.optionInt("type", 0));
                break;
            default:
                entity = EntityIO.newEntity(type, level);
                if (entity == null) {
                    throw new HarnessException("Could not create a " + type);
                }
        }

        entity.moveTo(x, y, z, yaw, pitch);
        entity.yRotO = yaw;
        entity.xRotO = pitch;
        if (entity instanceof Mob) {
            Mob mob = (Mob)entity;
            mob.yBodyRot = mob.yBodyRotO = yaw;
        }

        return entity;
    }
}
