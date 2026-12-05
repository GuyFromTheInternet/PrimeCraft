package net.minecraft.locale;

import java.util.HashMap;
import java.util.Map;
import net.minecraft.client.locale.Language;

public class I18n {
    private static Language language = Language.getInstance();
    /**
     * Containers name themselves in English, and multiplayer servers send those same names, so the names the game
     * knows are shown through these keys.
     */
    private static final Map<String, String> CONTAINER_KEYS = new HashMap<>();

    public static String get(String id) {
        return language.getElement(id);
    }

    public static String get(String id, Object... objects) {
        return language.getElement(id, objects);
    }

    /** A container's title in the current language: one of the game's own names translated, any other as it is. */
    public static String containerName(String name) {
        String key = CONTAINER_KEYS.get(name);
        return key != null ? get(key) : name;
    }

    static {
        CONTAINER_KEYS.put("Inventory", "container.inventory");
        CONTAINER_KEYS.put("Crafting", "container.crafting");
        CONTAINER_KEYS.put("Chest", "container.chest");
        CONTAINER_KEYS.put("Large chest", "container.chestDouble");
        CONTAINER_KEYS.put("Furnace", "container.furnace");
        CONTAINER_KEYS.put("Trap", "container.dispenser");
        CONTAINER_KEYS.put("Minecart", "container.minecart");
    }
}
