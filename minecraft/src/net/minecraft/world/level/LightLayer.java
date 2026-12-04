package net.minecraft.world.level;

public enum LightLayer {
    Sky(15),
    Block(0);

    public final int surrounding;

    LightLayer(int surrounding) {
        this.surrounding = surrounding;
    }
}
