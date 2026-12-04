package net.minecraft.world.level;

public class WaterColor {
    private static int[] pixels = new int[65536];

    public static void init(int[] newPixels) {
        pixels = newPixels;
    }
}
