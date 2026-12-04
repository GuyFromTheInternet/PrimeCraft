package net.minecraft.world.level.material;

public class GasMaterial extends Material {
    public GasMaterial(MaterialTint tint) {
        super(tint);
        this.replaceable();
    }

    public boolean isSolid() {
        return false;
    }

    public boolean blocksLight() {
        return false;
    }

    public boolean blocksMotion() {
        return false;
    }
}
