package net.minecraft.world.level;

public class GrassColor {
    private static int[] pixels = new int[65536];

    public static void init(int[] newPixels) {
        pixels = newPixels;
    }

    public static int get(double temperature, double downfall) {
        downfall *= temperature;
        int x = (int)((1.0 - temperature) * 255.0);
        int y = (int)((1.0 - downfall) * 255.0);
        return pixels[y << 8 | x];
    }
}
