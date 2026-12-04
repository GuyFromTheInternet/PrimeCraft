package net.minecraft.world.level.material;

public class PortalMaterial extends Material {
    public PortalMaterial(MaterialTint tint) {
        super(tint);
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
