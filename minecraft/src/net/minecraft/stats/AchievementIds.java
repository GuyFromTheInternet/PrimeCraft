package net.minecraft.stats;

import java.io.BufferedReader;
import java.io.InputStreamReader;
import java.util.HashMap;
import java.util.Map;

public class AchievementIds {
    public static AchievementIds instance = new AchievementIds();
    private Map<Integer, String> ids = new HashMap<>();

    private AchievementIds() {
        try {
            BufferedReader br = new BufferedReader(new InputStreamReader(AchievementIds.class.getResourceAsStream("/achievement/map.txt")));

            String s;
            while ((s = br.readLine()) != null) {
                String[] parts = s.split(",");
                int id = Integer.parseInt(parts[0]);
                this.ids.put(id, parts[1]);
            }

            br.close();
        } catch (Exception e) {
            e.printStackTrace();
        }
    }

    public static String get(int id) {
        return instance.ids.get(id);
    }
}
