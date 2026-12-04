package net.minecraft.world.level.storage;

public class LevelSummary implements Comparable<LevelSummary> {
    private final String id;
    private final String name;
    private final long lastPlayed;
    private final long sizeOnDisk;
    private final boolean requiresConversion;

    public LevelSummary(String id, String name, long lastPlayed, long sizeOnDisk, boolean requiresConversion) {
        this.id = id;
        this.name = name;
        this.lastPlayed = lastPlayed;
        this.sizeOnDisk = sizeOnDisk;
        this.requiresConversion = requiresConversion;
    }

    public String getId() {
        return this.id;
    }

    public String getName() {
        return this.name;
    }

    public long getSizeOnDisk() {
        return this.sizeOnDisk;
    }

    public boolean requiresConversion() {
        return this.requiresConversion;
    }

    public long getLastPlayed() {
        return this.lastPlayed;
    }

    public int compareTo(LevelSummary that) {
        if (this.lastPlayed < that.lastPlayed) {
            return 1;
        } else {
            return this.lastPlayed > that.lastPlayed ? -1 : this.id.compareTo(that.id);
        }
    }
}
