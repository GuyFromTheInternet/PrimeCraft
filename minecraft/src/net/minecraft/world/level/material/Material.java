package net.minecraft.world.level.material;

public class Material {
    public static final Material air = new GasMaterial(MaterialTint.air);
    public static final Material grass = new Material(MaterialTint.grass);
    public static final Material dirt = new Material(MaterialTint.dirt);
    public static final Material wood = new Material(MaterialTint.wood).flammable();
    public static final Material stone = new Material(MaterialTint.stone).notAlwaysDestroyable();
    public static final Material metal = new Material(MaterialTint.metal).notAlwaysDestroyable();
    public static final Material water = new LiquidMaterial(MaterialTint.water).setBrokenByPiston();
    public static final Material lava = new LiquidMaterial(MaterialTint.lava).setBrokenByPiston();
    public static final Material leaves = new Material(MaterialTint.plant).flammable().neverBuildable().setBrokenByPiston();
    public static final Material plant = new DecorationMaterial(MaterialTint.plant).setBrokenByPiston();
    public static final Material sponge = new Material(MaterialTint.cloth);
    public static final Material cloth = new Material(MaterialTint.cloth).flammable();
    public static final Material fire = new GasMaterial(MaterialTint.air).setBrokenByPiston();
    public static final Material sand = new Material(MaterialTint.sand);
    public static final Material decoration = new DecorationMaterial(MaterialTint.air).setBrokenByPiston();
    public static final Material glass = new Material(MaterialTint.air).neverBuildable();
    public static final Material explosive = new Material(MaterialTint.lava).flammable().neverBuildable();
    public static final Material coral = new Material(MaterialTint.plant).setBrokenByPiston();
    public static final Material ice = new Material(MaterialTint.ice).neverBuildable();
    public static final Material topSnow = new DecorationMaterial(MaterialTint.snow).replaceable().neverBuildable().notAlwaysDestroyable().setBrokenByPiston();
    public static final Material snow = new Material(MaterialTint.snow).notAlwaysDestroyable();
    public static final Material cactus = new Material(MaterialTint.plant).neverBuildable().setBrokenByPiston();
    public static final Material clay = new Material(MaterialTint.clay);
    public static final Material vegetable = new Material(MaterialTint.plant).setBrokenByPiston();
    public static final Material portal = new PortalMaterial(MaterialTint.air).setBlocksPiston();
    public static final Material cake = new Material(MaterialTint.air).setBrokenByPiston();
    public static final Material web = new Material(MaterialTint.cloth).notAlwaysDestroyable().setBrokenByPiston();
    public static final Material piston = new Material(MaterialTint.stone).setBlocksPiston();
    private boolean flammable;
    private boolean replaceable;
    private boolean neverBuildable;
    public final MaterialTint tint;
    private boolean isAlwaysDestroyable = true;
    private int pistonReaction;

    public Material(MaterialTint tint) {
        this.tint = tint;
    }

    public boolean isLiquid() {
        return false;
    }

    public boolean isSolid() {
        return true;
    }

    public boolean blocksLight() {
        return true;
    }

    public boolean blocksMotion() {
        return true;
    }

    private Material neverBuildable() {
        this.neverBuildable = true;
        return this;
    }

    private Material notAlwaysDestroyable() {
        this.isAlwaysDestroyable = false;
        return this;
    }

    private Material flammable() {
        this.flammable = true;
        return this;
    }

    public boolean isFlammable() {
        return this.flammable;
    }

    public Material replaceable() {
        this.replaceable = true;
        return this;
    }

    public boolean isReplaceable() {
        return this.replaceable;
    }

    public boolean isSolidBlocking() {
        return this.neverBuildable ? false : this.blocksMotion();
    }

    public boolean isAlwaysDestroyable() {
        return this.isAlwaysDestroyable;
    }

    public int getPistonReaction() {
        return this.pistonReaction;
    }

    protected Material setBrokenByPiston() {
        this.pistonReaction = 1;
        return this;
    }

    protected Material setBlocksPiston() {
        this.pistonReaction = 2;
        return this;
    }
}
