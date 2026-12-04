package net.minecraft.stats;

import argo.jdom.JdomParser;
import argo.jdom.JsonNode;
import argo.jdom.JsonRootNode;
import argo.jdom.JsonStringNode;
import argo.saj.InvalidSyntaxException;
import java.io.File;
import java.util.HashMap;
import java.util.Map;
import java.util.Map.Entry;
import net.minecraft.client.User;

public class PlayerStats {
    private Map<Stat, Integer> totals = new HashMap<>();
    private Map<Stat, Integer> unsent = new HashMap<>();
    private boolean changed = false;
    private StatsSyncher syncher;

    public PlayerStats(User user, File workDir) {
        File dir = new File(workDir, "stats");
        if (!dir.exists()) {
            dir.mkdir();
        }

        for (File listFile : workDir.listFiles()) {
            if (listFile.getName().startsWith("stats_") && listFile.getName().endsWith(".dat")) {
                File file = new File(dir, listFile.getName());
                if (!file.exists()) {
                    System.out.println("Relocating " + listFile.getName());
                    listFile.renameTo(file);
                }
            }
        }

        this.syncher = new StatsSyncher(user, this, dir);
    }

    public void award(Stat stat, int count) {
        this.add(this.unsent, stat, count);
        this.add(this.totals, stat, count);
        this.changed = true;
    }

    private void add(Map<Stat, Integer> map, Stat stat, int count) {
        Integer value = map.get(stat);
        int old = value == null ? 0 : value;
        map.put(stat, old + count);
    }

    public Map<Stat, Integer> getUnsent() {
        return new HashMap<>(this.unsent);
    }

    public void addAll(Map<Stat, Integer> map) {
        if (map != null) {
            this.changed = true;

            for (Stat stat : map.keySet()) {
                this.add(this.unsent, stat, map.get(stat));
                this.add(this.totals, stat, map.get(stat));
            }
        }
    }

    public void mergeTotals(Map<Stat, Integer> map) {
        if (map != null) {
            for (Stat stat : map.keySet()) {
                Integer value = this.unsent.get(stat);
                int old = value == null ? 0 : value;
                this.totals.put(stat, map.get(stat) + old);
            }
        }
    }

    public void addUnsent(Map<Stat, Integer> map) {
        if (map != null) {
            this.changed = true;

            for (Stat stat : map.keySet()) {
                this.add(this.unsent, stat, map.get(stat));
            }
        }
    }

    public static Map<Stat, Integer> parse(String json) {
        HashMap map = new HashMap();

        try {
            String salt = "local";
            StringBuilder sb = new StringBuilder();
            JsonRootNode jsonRootNode = new JdomParser().parse(json);

            for (JsonNode jsonNode : jsonRootNode.getArrayNode("stats-change")) {
                Map fields = jsonNode.getFields();
                Entry entry = (Entry)fields.entrySet().iterator().next();
                int id = Integer.parseInt(((JsonStringNode)entry.getKey()).getText());
                int value = Integer.parseInt(((JsonNode)entry.getValue()).getText());
                Stat stat = Stats.getStat(id);
                if (stat == null) {
                    System.out.println(id + " is not a valid stat");
                } else {
                    sb.append(Stats.getStat(id).mapId).append(",");
                    sb.append(value).append(",");
                    map.put(stat, value);
                }
            }

            SaltedMD5 saltedMD5 = new SaltedMD5(salt);
            String hash = saltedMD5.hash(sb.toString());
            if (!hash.equals(jsonRootNode.getStringValue("checksum"))) {
                System.out.println("CHECKSUM MISMATCH");
                return null;
            }
        } catch (InvalidSyntaxException e) {
            e.printStackTrace();
        }

        return map;
    }

    public static String toJson(String name, String sessionId, Map<Stat, Integer> map) {
        StringBuilder sb = new StringBuilder();
        StringBuilder data = new StringBuilder();
        boolean first = true;
        sb.append("{\r\n");
        if (name != null && sessionId != null) {
            sb.append("  \"user\":{\r\n");
            sb.append("    \"name\":\"").append(name).append("\",\r\n");
            sb.append("    \"sessionid\":\"").append(sessionId).append("\"\r\n");
            sb.append("  },\r\n");
        }

        sb.append("  \"stats-change\":[");

        for (Stat stat : map.keySet()) {
            if (!first) {
                sb.append("},");
            } else {
                first = false;
            }

            sb.append("\r\n    {\"").append(stat.id).append("\":").append(map.get(stat));
            data.append(stat.mapId).append(",");
            data.append(map.get(stat)).append(",");
        }

        if (!first) {
            sb.append("}");
        }

        SaltedMD5 saltedMD5 = new SaltedMD5(sessionId);
        sb.append("\r\n  ],\r\n");
        sb.append("  \"checksum\":\"").append(saltedMD5.hash(data.toString())).append("\"\r\n");
        sb.append("}");
        return sb.toString();
    }

    public boolean hasAchievement(Achievement achievement) {
        return this.totals.containsKey(achievement);
    }

    public boolean hasParent(Achievement achievement) {
        return achievement.parent == null || this.hasAchievement(achievement.parent);
    }

    public int getValue(Stat stat) {
        Integer chunk = this.totals.get(stat);
        return chunk == null ? 0 : chunk;
    }

    public void beforeSave() {
    }

    public void saveNow() {
        this.syncher.saveNow(this.getUnsent());
    }

    public void tick() {
        if (this.changed && this.syncher.canSave()) {
            this.syncher.saveStats(this.getUnsent());
        }

        this.syncher.tick();
    }
}
