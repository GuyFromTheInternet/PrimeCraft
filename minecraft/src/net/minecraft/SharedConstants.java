package net.minecraft;

import java.io.BufferedReader;
import java.io.InputStreamReader;

public class SharedConstants {
    /** The characters of /font.txt, which the font's main sheet draws from its 33rd glyph on. */
    public static final String fontLetters = readChars("/font.txt");
    /** The characters drawn by the font's extra page (net.minecraft.client.gui.Font#EXTRA_PAGE), in its order. */
    public static final String extraLetters = readChars("/font/cyrillic.txt");
    /** Every character the font can draw, and so every character a player may type. */
    public static final String acceptableLetters = fontLetters + extraLetters;
    public static final char[] ILLEGAL_FILE_CHARACTERS = new char[]{'/', '\n', '\r', '\t', '\u0000', '\f', '`', '?', '*', '\\', '<', '>', '|', '"', ':'};

    private static String readChars(String path) {
        String chars = "";

        try {
            BufferedReader br = new BufferedReader(new InputStreamReader(SharedConstants.class.getResourceAsStream(path), "UTF-8"));
            String s = "";

            while ((s = br.readLine()) != null) {
                if (!s.startsWith("#")) {
                    chars = chars + s;
                }
            }

            br.close();
        } catch (Exception e) {
        }

        return chars;
    }
}
