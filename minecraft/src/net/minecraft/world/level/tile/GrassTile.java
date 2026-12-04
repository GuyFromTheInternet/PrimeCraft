package net.minecraft.world.level.tile;

import net.minecraft.client.renderer.texture.IconRegister;
import net.minecraft.client.renderer.texture.Icon;
import java.util.Random;
import net.minecraft.world.level.GrassColor;
import net.minecraft.world.level.Level;
import net.minecraft.world.level.LevelSource;
import net.minecraft.world.level.material.Material;

public class GrassTile extends Tile {
    private Icon iconTop;
    private Icon iconSideSnowed;
    private Icon iconSideOverlay;

    protected GrassTile(int id) {
        super(id, Material.grass);
        this.setTicking(true);
    }

    public void registerIcons(IconRegister register) {
        this.icon = register.registerIcon(this.getTextureName() + "_side");
        this.iconTop = register.registerIcon(this.getTextureName() + "_top");
        this.iconSideSnowed = register.registerIcon(this.getTextureName() + "_side_snowed");
        this.iconSideOverlay = register.registerIcon(this.getTextureName() + "_side_overlay");
    }

    public Icon getTexture(LevelSource level, int x, int y, int z, int face) {
        if (face == 1) {
            return this.iconTop;
        }

        if (face == 0) {
            return Tile.dirt.getTexture(face);
        }

        Material above = level.getMaterial(x, y + 1, z);
        return above != Material.topSnow && above != Material.snow ? this.icon : this.iconSideSnowed;
    }

    /** The plain (not snowed) side texture; only faces drawn with it get the biome-coloured overlay. */
    public Icon getSideIcon() {
        return this.icon;
    }

    /** The biome-coloured grass fringe drawn over the side texture. */
    public Icon getSideOverlayIcon() {
        return this.iconSideOverlay;
    }

    public int getColor(LevelSource level, int x, int y, int z) {
        level.getBiomeSource().getBiomeBlock(x, z, 1, 1);
        double temperature = level.getBiomeSource().temperatures[0];
        double downfall = level.getBiomeSource().downfalls[0];
        return GrassColor.get(temperature, downfall);
    }

    public void tick(Level level, int x, int y, int z, Random random) {
        if (!level.isOnline) {
            if (level.getRawBrightness(x, y + 1, z) < 4 && Tile.lightBlock[level.getTile(x, y + 1, z)] > 2) {
                if (random.nextInt(4) != 0) {
                    return;
                }

                level.setTile(x, y, z, Tile.dirt.id);
            } else if (level.getRawBrightness(x, y + 1, z) >= 9) {
                int xt = x + random.nextInt(3) - 1;
                int yt = y + random.nextInt(5) - 3;
                int zt = z + random.nextInt(3) - 1;
                int tile = level.getTile(xt, yt + 1, zt);
                if (level.getTile(xt, yt, zt) == Tile.dirt.id && level.getRawBrightness(xt, yt + 1, zt) >= 4 && Tile.lightBlock[tile] <= 2) {
                    level.setTile(xt, yt, zt, Tile.grass.id);
                }
            }
        }
    }

    public int getResource(int data, Random random) {
        return Tile.dirt.getResource(0, random);
    }
}
