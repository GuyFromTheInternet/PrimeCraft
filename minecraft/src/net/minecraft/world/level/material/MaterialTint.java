package net.minecraft.world.level.material;

public class MaterialTint {
    public static final MaterialTint[] tints = new MaterialTint[16];
    public static final MaterialTint air = new MaterialTint(0, 0);
    public static final MaterialTint grass = new MaterialTint(1, 8368696);
    public static final MaterialTint sand = new MaterialTint(2, 16247203);
    public static final MaterialTint cloth = new MaterialTint(3, 10987431);
    public static final MaterialTint lava = new MaterialTint(4, 16711680);
    public static final MaterialTint ice = new MaterialTint(5, 10526975);
    public static final MaterialTint metal = new MaterialTint(6, 10987431);
    public static final MaterialTint plant = new MaterialTint(7, 31744);
    public static final MaterialTint snow = new MaterialTint(8, 16777215);
    public static final MaterialTint clay = new MaterialTint(9, 10791096);
    public static final MaterialTint dirt = new MaterialTint(10, 12020271);
    public static final MaterialTint stone = new MaterialTint(11, 7368816);
    public static final MaterialTint water = new MaterialTint(12, 4210943);
    public static final MaterialTint wood = new MaterialTint(13, 6837042);
    public final int rgb;
    public final int id;

    private MaterialTint(int id, int rgb) {
        this.id = id;
        this.rgb = rgb;
        tints[id] = this;
    }
}
