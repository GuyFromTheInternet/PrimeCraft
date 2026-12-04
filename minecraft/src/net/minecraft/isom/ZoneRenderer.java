package net.minecraft.isom;

import java.awt.image.BufferedImage;
import java.util.ArrayList;
import java.util.Arrays;
import java.util.HashMap;
import java.util.List;
import java.util.Map;
import net.minecraft.client.renderer.texture.AtlasSprite;
import net.minecraft.client.renderer.texture.TextureAtlas;
import net.minecraft.world.level.Level;
import net.minecraft.world.level.chunk.LevelChunk;
import net.minecraft.world.level.material.Material;
import net.minecraft.world.level.tile.Tile;

public class ZoneRenderer {
    private float[] texCols;
    private int[] pixels = new int[5120];
    private int[] zBuf = new int[5120];
    private int[] waterBuf = new int[5120];
    private int[] waterBr = new int[5120];
    private int[] yBuf = new int[34];
    private int[] textures = new int[768];

    /**
     * The preview draws every block face in one colour: the average opaque colour of the face's texture. This
     * standalone viewer has no game textures, so it stitches the block textures (CPU side only) itself.
     */
    public ZoneRenderer() {
        TextureAtlas atlas = new TextureAtlas(TextureAtlas.BLOCKS);
        atlas.addRegistrar(Tile::registerAllIcons);
        BufferedImage img = atlas.stitch(ZoneRenderer.class::getResourceAsStream, 16384);
        Map<String, Integer> colourIndex = new HashMap<>();
        List<Float> colours = new ArrayList<>();

        for (int i = 0; i < 256; i++) {
            if (Tile.tiles[i] != null) {
                for (int face = 0; face < 3; face++) {
                    String name = Tile.tiles[i].getTexture(face + 1).getName();
                    Integer index = colourIndex.get(name);
                    if (index == null) {
                        index = colourIndex.size();
                        colourIndex.put(name, index);
                        int col = averageColour(img, (AtlasSprite)atlas.getIcon(name));
                        colours.add((float)(col >> 16 & 0xFF));
                        colours.add((float)(col >> 8 & 0xFF));
                        colours.add((float)(col & 0xFF));
                    }

                    this.textures[i * 3 + face] = index;
                }
            }
        }

        this.texCols = new float[colours.size()];

        for (int i = 0; i < this.texCols.length; i++) {
            this.texCols[i] = colours.get(i);
        }
    }

    /** The average colour of the mostly opaque pixels of {@code sprite}. */
    private static int averageColour(BufferedImage atlas, AtlasSprite sprite) {
        int w = sprite.getWidth();
        int h = sprite.getHeight();
        int[] cols = atlas.getRGB(sprite.getX(), sprite.getY(), w, h, null, 0, w);
        long r = 0L;
        long g = 0L;
        long b = 0L;
        int count = 0;

        for (int col : cols) {
            if ((col >> 24 & 0xFF) > 128) {
                r += col >> 16 & 0xFF;
                g += col >> 8 & 0xFF;
                b += col & 0xFF;
                count++;
            }
        }

        if (count == 0) {
            return 0;
        }

        return (int)(r / count) << 16 | (int)(g / count) << 8 | (int)(b / count);
    }

    public void render(Zone zone) {
        Level level = zone.level;
        if (level == null) {
            zone.noContent = true;
            zone.rendered = true;
        } else {
            int x0 = zone.x * 16;
            int z0 = zone.y * 16;
            int x1 = x0 + 16;
            int z1 = z0 + 16;
            LevelChunk chunk = level.getChunk(zone.x, zone.y);
            if (chunk.isEmpty()) {
                zone.noContent = true;
                zone.rendered = true;
            } else {
                zone.noContent = false;
                Arrays.fill(this.zBuf, 0);
                Arrays.fill(this.waterBuf, 0);
                Arrays.fill(this.yBuf, 160);

                for (int z = z1 - 1; z >= z0; z--) {
                    for (int x = x1 - 1; x >= x0; x--) {
                        int xx = x - x0;
                        int zz = z - z0;
                        int xp = xx + zz;
                        boolean solid = true;

                        for (int y = 0; y < 128; y++) {
                            int yp = zz - xx - y + 160 - 16;
                            if (yp < this.yBuf[xp] || yp < this.yBuf[xp + 1]) {
                                Tile t = Tile.tiles[level.getTile(x, y, z)];
                                if (t == null) {
                                    solid = false;
                                } else if (t.material == Material.water) {
                                    int ta = level.getTile(x, y + 1, z);
                                    if (ta == 0 || Tile.tiles[ta].material != Material.water) {
                                        float hh = y / 127.0F * 0.6F + 0.4F;
                                        float br = level.getBrightness(x, y + 1, z) * hh;
                                        if (yp >= 0 && yp < 160) {
                                            int p = xp + yp * 32;
                                            if (xp >= 0 && xp <= 32 && this.waterBuf[p] <= y) {
                                                this.waterBuf[p] = y;
                                                this.waterBr[p] = (int)(br * 127.0F);
                                            }

                                            if (xp >= -1 && xp <= 31 && this.waterBuf[p + 1] <= y) {
                                                this.waterBuf[p + 1] = y;
                                                this.waterBr[p + 1] = (int)(br * 127.0F);
                                            }

                                            solid = false;
                                        }
                                    }
                                } else {
                                    if (solid) {
                                        if (yp < this.yBuf[xp]) {
                                            this.yBuf[xp] = yp;
                                        }

                                        if (yp < this.yBuf[xp + 1]) {
                                            this.yBuf[xp + 1] = yp;
                                        }
                                    }

                                    float hh = y / 127.0F * 0.6F + 0.4F;
                                    if (yp >= 0 && yp < 160) {
                                        int p = xp + yp * 32;
                                        int upTex = this.textures[t.id * 3 + 0];
                                        float upBr = (level.getBrightness(x, y + 1, z) * 0.8F + 0.2F) * hh;
                                        int tex = upTex;
                                        if (xp >= 0) {
                                            float br = upBr;
                                            if (this.zBuf[p] <= y) {
                                                this.zBuf[p] = y;
                                                this.pixels[p] = 0xFF000000
                                                    | (int)(this.texCols[tex * 3 + 0] * br) << 16
                                                    | (int)(this.texCols[tex * 3 + 1] * br) << 8
                                                    | (int)(this.texCols[tex * 3 + 2] * br);
                                            }
                                        }

                                        if (xp < 31) {
                                            float br = upBr * 0.9F;
                                            if (this.zBuf[p + 1] <= y) {
                                                this.zBuf[p + 1] = y;
                                                this.pixels[p + 1] = 0xFF000000
                                                    | (int)(this.texCols[tex * 3 + 0] * br) << 16
                                                    | (int)(this.texCols[tex * 3 + 1] * br) << 8
                                                    | (int)(this.texCols[tex * 3 + 2] * br);
                                            }
                                        }
                                    }

                                    if (yp >= -1 && yp < 159) {
                                        int p = xp + (yp + 1) * 32;
                                        int lTex = this.textures[t.id * 3 + 1];
                                        float lBr = level.getBrightness(x - 1, y, z) * 0.8F + 0.2F;
                                        int rTex = this.textures[t.id * 3 + 2];
                                        float rBr = level.getBrightness(x, y, z + 1) * 0.8F + 0.2F;
                                        if (xp >= 0) {
                                            float br = lBr * hh * 0.6F;
                                            if (this.zBuf[p] <= y - 1) {
                                                this.zBuf[p] = y - 1;
                                                this.pixels[p] = 0xFF000000
                                                    | (int)(this.texCols[lTex * 3 + 0] * br) << 16
                                                    | (int)(this.texCols[lTex * 3 + 1] * br) << 8
                                                    | (int)(this.texCols[lTex * 3 + 2] * br);
                                            }
                                        }

                                        if (xp < 31) {
                                            float br = rBr * 0.9F * hh * 0.4F;
                                            if (this.zBuf[p + 1] <= y - 1) {
                                                this.zBuf[p + 1] = y - 1;
                                                this.pixels[p + 1] = 0xFF000000
                                                    | (int)(this.texCols[rTex * 3 + 0] * br) << 16
                                                    | (int)(this.texCols[rTex * 3 + 1] * br) << 8
                                                    | (int)(this.texCols[rTex * 3 + 2] * br);
                                            }
                                        }
                                    }
                                }
                            }
                        }
                    }
                }

                this.postProcess();
                if (zone.image == null) {
                    zone.image = new BufferedImage(32, 160, 2);
                }

                zone.image.setRGB(0, 0, 32, 160, this.pixels, 0, 32);
                zone.rendered = true;
            }
        }
    }

    private void postProcess() {
        for (int x = 0; x < 32; x++) {
            for (int y = 0; y < 160; y++) {
                int p = x + y * 32;
                if (this.zBuf[p] == 0) {
                    this.pixels[p] = 0;
                }

                if (this.waterBuf[p] > this.zBuf[p]) {
                    int a = this.pixels[p] >> 24 & 0xFF;
                    this.pixels[p] = ((this.pixels[p] & 16711422) >> 1) + this.waterBr[p];
                    if (a < 128) {
                        this.pixels[p] = Integer.MIN_VALUE + this.waterBr[p] * 2;
                    } else {
                        this.pixels[p] = this.pixels[p] | 0xFF000000;
                    }
                }
            }
        }
    }
}
