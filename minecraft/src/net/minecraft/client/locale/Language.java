package net.minecraft.client.locale;

import java.io.IOException;
import java.io.InputStream;
import java.io.InputStreamReader;
import java.io.Reader;
import java.util.LinkedHashMap;
import java.util.Map;
import java.util.Properties;

/**
 * The game's text, in the chosen language.
 *
 * <p>English ({@code /lang/en_US.lang} and {@code /lang/stats_US.lang}) is always loaded first, so a key another
 * language leaves out still reads in English. {@code /lang/languages.txt} lists the languages a player can choose,
 * as {@code code=Name}; each one's text is in {@code /lang/<code>.lang}. Every file is read as UTF-8.
 */
public class Language {
    public static final String DEFAULT = "en_US";
    private static Language singleton = new Language();
    private Properties languageRepository = new Properties();
    private final Map<String, String> languages = new LinkedHashMap<>();
    private String current = DEFAULT;

    private Language() {
        Properties list = new Properties();
        load(list, "/lang/languages.txt");
        this.languages.put(DEFAULT, list.getProperty(DEFAULT, "English (US)"));
        for (String code : list.stringPropertyNames().stream().sorted().toArray(String[]::new)) {
            this.languages.put(code, list.getProperty(code));
        }

        this.setLanguage(DEFAULT);
    }

    public static Language getInstance() {
        return singleton;
    }

    /** The languages a player can choose: code to the language's own name, English first. */
    public Map<String, String> getLanguages() {
        return this.languages;
    }

    public String getLanguage() {
        return this.current;
    }

    /** Switches to a language from {@link #getLanguages()}; an unknown code falls back to English. */
    public void setLanguage(String code) {
        if (!this.languages.containsKey(code)) {
            code = DEFAULT;
        }

        Properties text = new Properties();
        load(text, "/lang/en_US.lang");
        load(text, "/lang/stats_US.lang");
        if (!code.equals(DEFAULT)) {
            load(text, "/lang/" + code + ".lang");
        }

        this.languageRepository = text;
        this.current = code;
    }

    private static void load(Properties into, String path) {
        InputStream in = Language.class.getResourceAsStream(path);
        if (in == null) {
            System.out.println("Missing language file " + path);
            return;
        }

        try (Reader reader = new InputStreamReader(in, "UTF-8")) {
            into.load(reader);
        } catch (IOException e) {
            e.printStackTrace();
        }
    }

    public String getElement(String elementId) {
        return this.languageRepository.getProperty(elementId, elementId);
    }

    public String getElement(String elementId, Object... objects) {
        String element = this.languageRepository.getProperty(elementId, elementId);
        return String.format(element, objects);
    }

    /** Whether the current language, or English under it, has text for this key. */
    public boolean has(String elementId) {
        return this.languageRepository.containsKey(elementId);
    }

    public String getElementName(String elementId) {
        return this.languageRepository.getProperty(elementId + ".name", "");
    }
}
