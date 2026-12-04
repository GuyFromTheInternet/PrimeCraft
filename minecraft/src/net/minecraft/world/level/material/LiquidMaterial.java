package net.minecraft.world.level.material;

public class LiquidMaterial extends Material {
    public LiquidMaterial(MaterialTint tint) {
        super(tint);
        this.replaceable();
        this.setBrokenByPiston();
    }

    public boolean isLiquid() {
        return true;
    }

    public boolean blocksMotion() {
        return false;
    }

    public boolean isSolid() {
        return false;
    }
}
