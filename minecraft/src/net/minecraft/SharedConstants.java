package net.minecraft;

import java.io.BufferedReader;
import java.io.InputStreamReader;

public class SharedConstants {
    public static final String acceptableLetters = readAcceptableChars();
    public static final char[] ILLEGAL_FILE_CHARACTERS = new char[]{'/', '\n', '\r', '\t', '\u0000', '\f', '`', '?', '*', '\\', '<', '>', '|', '"', ':'};

    private static String readAcceptableChars() {
        String chars = "";

        try {
            BufferedReader br = new BufferedReader(new InputStreamReader(SharedConstants.class.getResourceAsStream("/font.txt"), "UTF-8"));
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
