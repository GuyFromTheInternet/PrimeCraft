package net.minecraft.locale;

import net.minecraft.client.locale.Language;

public class I18n {
    private static Language language = Language.getInstance();

    public static String get(String id) {
        return language.getElement(id);
    }

    public static String get(String id, Object... objects) {
        return language.getElement(id, objects);
    }
}
